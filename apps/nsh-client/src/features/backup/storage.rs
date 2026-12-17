//! Storage actions are serialized with backups and restores. A cloud copy is
//! never inferred from a timestamp: authenticate it before dropping bytes.
use super::{
    vault::Vault,
    workflow::{self, Failure},
};
use crate::{
    features::{
        assistant::persistence,
        capture,
        health::{favorites, meal_labels::meal_title, meals},
    },
    infrastructure::{
        database as db,
        photos::{self, Asset, Library},
    },
};
use nsh_core::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    fs,
};

#[derive(Clone, PartialEq)]
pub(super) struct Item {
    pub asset: Asset,
    pub records: Vec<String>,
    pub chat: bool,
    pub favorite: bool,
    pub draft: bool,
}

impl Item {
    pub fn can_compact(&self) -> bool {
        self.asset.archive.is_none()
            && !self.chat
            && !self.draft
            && (!self.records.is_empty() || self.favorite)
    }
    pub fn can_archive(&self) -> bool {
        self.asset.archive.is_none()
            && !self.draft
            && (self.chat || !self.records.is_empty() || self.favorite)
    }
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Usage {
    pub images: u64,
    pub database: u64,
    pub safety: u64,
    pub items: Vec<Item>,
    pub cache: u64,
}

pub(super) async fn scan() -> Result<Usage, Failure> {
    let dir = photos::folder();
    let safety = db::safety_dir();
    let drafts = capture::workflow::photo_names();
    let favorites = favorites::photo_names();
    let meals = meals::snapshot();
    let chat = db::read(persistence::photo_names)
        .await
        .map_err(|_| Failure::Storage)?;
    let cache = photos::cache_size();
    blocking(move || {
        let mut usage = Usage {
            cache,
            ..Default::default()
        };
        if let Some(dir) = dir {
            usage.database = db::disk_size(dir.parent().unwrap())?;
            if safety.try_exists()? {
                for file in fs::read_dir(safety)? {
                    let file = file?;
                    if file.path().extension().is_some_and(|e| e == "nwbk") {
                        usage.safety += file.metadata()?.len()
                    }
                }
            }
            let mut records = HashMap::<_, Vec<String>>::new();
            for meal in meals.iter() {
                if let Some(name) = &meal.photo {
                    records.entry(name).or_default().push(format!(
                        "{} · {}",
                        meal.day,
                        meal_title(meal)
                    ));
                }
            }
            for asset in photos::inventory(&dir)? {
                usage.images += asset.bytes;
                let linked = |set: &HashSet<String>| asset.names.iter().any(|n| set.contains(n));
                usage.items.push(Item {
                    chat: linked(&chat),
                    favorite: linked(&favorites),
                    draft: linked(&drafts),
                    records: asset
                        .names
                        .iter()
                        .filter_map(|n| records.get(n))
                        .flatten()
                        .cloned()
                        .collect(),
                    asset,
                })
            }
        }
        Ok::<_, std::io::Error>(usage)
    })
    .await
    .map_err(|_| Failure::Storage)?
    .map_err(|_| Failure::Storage)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Compact,
    Archive,
    Download,
}

pub(super) async fn estimate(
    assets: Vec<Asset>,
    action: Action,
) -> Result<(Vec<Asset>, u64), Failure> {
    let library = Library::current().ok_or(Failure::Storage)?;
    blocking(move || {
        let mut savings = 0;
        let mut eligible = Vec::new();
        for asset in assets {
            let data = library.read(&asset).map_err(|_| Failure::PhotoRead)?;
            if let Some(bytes) = photos::reduced(&data, action == Action::Archive) {
                savings += asset.bytes.saturating_sub(bytes.len() as u64);
                eligible.push(asset);
            }
        }
        Ok((eligible, savings))
    })
    .await
    .map_err(|_| Failure::Storage)?
}

pub(super) async fn change(assets: Vec<Asset>, action: Action) -> Result<(), Failure> {
    if action == Action::Archive {
        workflow::backup_now(true).await?;
        if workflow::missing_photos() > 0 {
            return Err(Failure::PhotoRead);
        }
    }
    let library = Library::current().ok_or(Failure::Storage)?;
    let config = workflow::archive_config().zip(workflow::kept_passphrase());
    let names = assets
        .iter()
        .flat_map(|a| a.names.iter().cloned())
        .collect::<Vec<_>>();
    let previous = workflow::claim().ok_or(Failure::Busy)?;
    let result = blocking(move || {
        let vault = if action == Action::Compact {
            None
        } else {
            let ((folder, salt), key) = config.ok_or(Failure::NotConfigured)?;
            Some(Vault::new(folder.connect()?, &key, salt)?)
        };
        for asset in &assets {
            let before = library
                .read(asset)
                .map_err(|_| Failure::ChangedSinceCheck)?;
            let mut archive = None;
            let after = match (&vault, &asset.archive, action) {
                (Some(vault), Some(id), Action::Download) => vault.fetch(id)?,
                (Some(vault), None, Action::Archive) => {
                    let id = vault.id(&before);
                    if vault.fetch(&id)? != before {
                        return Err(Failure::NotABackup);
                    }
                    archive = Some(id);
                    photos::reduced(&before, true).ok_or(Failure::ChangedSinceCheck)?
                }
                (None, None, Action::Compact) => {
                    photos::reduced(&before, false).ok_or(Failure::ChangedSinceCheck)?
                }
                _ => return Err(Failure::ChangedSinceCheck),
            };
            library
                .replace(asset, &before, &after, archive.as_deref())
                .map_err(|_| Failure::Storage)?;
        }
        library.reclaim().map_err(|_| Failure::Storage)
    })
    .await
    .map_err(|_| Failure::Storage);
    workflow::release(previous);
    photos::invalidate_names(&names);
    result?
}

pub(crate) async fn download(name: String) -> Result<(), Failure> {
    let library = Library::current().ok_or(Failure::Storage)?;
    let asset = blocking(move || {
        photos::inventory(&library.dir)?
            .into_iter()
            .find(|a| a.names.contains(&name))
            .ok_or(std::io::ErrorKind::NotFound.into())
    })
    .await
    .map_err(|_| Failure::Storage)?
    .map_err(|_: std::io::Error| Failure::PhotoRead)?;
    change(vec![asset], Action::Download).await
}
