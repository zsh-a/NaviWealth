//! Work is serialized with the existing backup/restore lease. Finish an object
//! before honoring Stop. Failed objects keep their original link and can retry.
use super::*;
use crate::features::backup::vault::Vault;
use crate::infrastructure::photos::{Asset, Library};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Compact,
    Archive,
    Download,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Phase {
    Reading,
    Analyzing,
    Confirm,
    Backup,
    Work(Action),
}

#[derive(Clone, PartialEq)]
pub(super) struct Progress {
    pub phase: Phase,
    pub done: usize,
    pub total: usize,
    pub stopped: bool,
}
#[derive(Default, Clone, PartialEq)]
pub(super) struct Report {
    pub completed: usize,
    pub released: u64,
    pub failure: Option<Failure>,
    pub pending: Vec<String>,
    pub action: Option<Action>,
    pub interrupted: bool,
}

pub(super) fn progress() -> Signal<Option<Progress>> {
    global()
}
pub(super) fn report() -> Signal<Report> {
    global()
}
pub(super) fn busy() -> bool {
    progress().with(Option::is_some) || workflow::status() == Status::Running
}
pub(super) fn begin(phase: Phase, total: usize) {
    progress().set(Some(Progress {
        phase,
        total,
        done: 0,
        stopped: false,
    }));
}
fn stopped() -> bool {
    progress().with_untracked(|p| p.as_ref().is_none_or(|p| p.stopped))
}
fn advance() {
    progress().update(|p| {
        if let Some(p) = p {
            p.done += 1
        }
    });
}
pub(super) fn stop() {
    progress().update(|p| {
        if let Some(p) = p {
            p.stopped = true
        }
    });
}

pub(super) fn load() {
    if progress().with_untracked(Option::is_some) {
        return;
    }
    report().set(Report::default());
    begin(Phase::Reading, 0);
    tasks::spawn_app(async {
        let result = async {
            let data = Arc::new(index::scan().await?);
            usage().set(Some(data.clone()));
            analyze(data).await
        }
        .await;
        if let Err(error) = result {
            report().update(|r| r.failure = Some(error));
        }
        progress().set(None);
    });
}

async fn analyze(mut data: Arc<Usage>) -> Result<(), Failure> {
    let unseen: Vec<_> = data
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.savings.is_none() && item.candidate())
        .map(|(i, item)| (i, item.asset.clone()))
        .collect();
    if unseen.is_empty() {
        return Ok(());
    }
    begin(Phase::Analyzing, unseen.len());
    let library = Library::current().ok_or(Failure::Storage)?;
    let mut unreadable = false;
    for (i, asset) in unseen {
        if stopped() {
            report().update(|r| r.interrupted = true);
            break;
        }
        let reader = library.clone();
        let value = blocking(move || {
            let bytes = reader.read(&asset).ok()?;
            photos::savings(&bytes).ok()
        })
        .await
        .map_err(|_| Failure::Storage)?;
        let item = &mut Arc::make_mut(&mut data).items[i];
        Arc::make_mut(item).savings = value;
        unreadable |= value.is_none();
        advance();
    }
    usage().set(Some(data.clone()));
    // The index is disposable: its failure must not invalidate a completed change.
    if !matches!(
        blocking(move || index::save_estimates(&library.dir, &data)).await,
        Ok(Ok(()))
    ) {
        log::warn!("storage: estimate cache unavailable");
    }
    if unreadable {
        report().update(|r| r.failure = Some(Failure::PhotoRead));
    }
    Ok(())
}

pub(super) async fn batch_job(items: Vec<Arc<Item>>, action: Action) {
    let Some(mut data) = usage().get_untracked() else {
        return;
    };
    let mut outcome = Report {
        action: Some(action),
        ..Default::default()
    };
    report().set(Report::default());
    let assets: Vec<_> = items.iter().map(|item| item.asset.clone()).collect();
    let before = data.images;
    let result = async {
        // A new draft or chat reference can protect a previously eligible
        // photo. Recheck owners if anything was committed since the scan.
        if action != Action::Download && data.revision != workflow::revision()? {
            let current = index::scan().await?;
            let by_id: std::collections::HashMap<_, _> =
                current.items.iter().map(|i| (i.id(), i)).collect();
            if items.iter().any(|old| {
                by_id.get(old.id()).is_none_or(|new| {
                    new.asset != old.asset || new.links != old.links || new.day != old.day
                })
            }) {
                return Err(Failure::ChangedSinceCheck);
            }
        }
        change(&assets, action, &mut outcome).await
    }
    .await;
    match result {
        Ok(changed) => {
            Arc::make_mut(&mut data).update(changed);
            outcome.released = before.saturating_sub(data.images);
            usage().set(Some(data.clone()));
        }
        Err(error) => {
            outcome.failure = Some(error);
            outcome.pending = items.iter().map(|i| i.id().to_owned()).collect();
            if outcome.completed > 0
                && let Ok(actual) = index::scan().await
            {
                outcome.released = before.saturating_sub(actual.images);
                usage().set(Some(Arc::new(actual)));
            }
        }
    }
    let complete = outcome.failure.is_none() && !outcome.interrupted;
    report().set(outcome);
    if complete && let Err(error) = analyze(data).await {
        report().update(|r| r.failure = Some(error));
    }
}

async fn change(
    assets: &[Asset],
    action: Action,
    outcome: &mut Report,
) -> Result<Vec<Asset>, Failure> {
    if action == Action::Archive {
        begin(Phase::Backup, assets.len());
        workflow::backup_now(true).await?;
        if workflow::missing_photos() > 0 {
            return Err(Failure::PhotoRead);
        }
        if stopped() {
            outcome.interrupted = true;
            outcome.pending = assets.iter().map(|a| a.names[0].clone()).collect();
            return Ok(vec![]);
        }
    }
    begin(Phase::Work(action), assets.len());
    let library = Library::current().ok_or(Failure::Storage)?;
    let previous = workflow::claim().ok_or(Failure::Busy)?;
    let work = async {
        let vault = if action == Action::Compact {
            None
        } else {
            let ((folder, salt), key) = workflow::archive_config()
                .zip(workflow::kept_passphrase())
                .ok_or(Failure::NotConfigured)?;
            let vault = blocking(move || Vault::new(folder.connect()?, &key, salt))
                .await
                .map_err(|_| Failure::Storage)??;
            Some(Arc::new(vault))
        };
        let mut touched = Vec::new();
        for (i, asset) in assets.iter().enumerate() {
            if stopped() {
                outcome.interrupted = true;
                outcome
                    .pending
                    .extend(assets[i..].iter().map(|a| a.names[0].clone()));
                break;
            }
            let reader = library.clone();
            let target = asset.clone();
            let remote = vault.clone();
            let result = blocking(move || replace(&reader, &target, remote.as_deref(), action))
                .await
                .map_err(|_| Failure::Storage)?;
            match result {
                Ok(()) => {
                    touched.extend(asset.names.iter().cloned());
                    outcome.completed += 1;
                }
                Err(error) => {
                    outcome.pending.push(asset.names[0].clone());
                    outcome.failure.get_or_insert(error);
                    if matches!(
                        error,
                        Failure::Storage
                            | Failure::Network
                            | Failure::Unauthorized
                            | Failure::Server(_)
                    ) {
                        outcome
                            .pending
                            .extend(assets[i + 1..].iter().map(|a| a.names[0].clone()));
                        break;
                    }
                }
            }
            advance()
        }
        photos::invalidate_names(&touched);
        if touched.is_empty() {
            return Ok(vec![]);
        }
        blocking(move || {
            library.reclaim()?;
            library.changed(touched)
        })
        .await
        .map_err(|_| Failure::Storage)?
        .map_err(|_| Failure::Storage)
    }
    .await;
    workflow::release(previous);
    work
}

fn replace(
    library: &Library,
    asset: &Asset,
    vault: Option<&Vault>,
    action: Action,
) -> Result<(), Failure> {
    let before = library
        .read(asset)
        .map_err(|_| Failure::ChangedSinceCheck)?;
    let mut archive = None;
    let after = match (vault, &asset.archive, action) {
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
        .map_err(|_| Failure::Storage)
}

pub(crate) async fn download(name: String) -> Result<(), Failure> {
    if untracked(busy) {
        return Err(Failure::Busy);
    }
    let library = Library::current().ok_or(Failure::Storage)?;
    let asset = index::inventory(library.dir)
        .await?
        .iter()
        .find(|asset| asset.names.contains(&name))
        .cloned()
        .ok_or(Failure::PhotoRead)?;
    // Inventory yields to the UI. A batch may now own the progress signal.
    if untracked(busy) {
        return Err(Failure::Busy);
    }
    let mut result = Report::default();
    let changed = change(&[asset], Action::Download, &mut result).await;
    progress().set(None);
    let changed = changed?;
    if let Some(error) = result.failure {
        return Err(error);
    }
    usage().update(|current| {
        if let Some(data) = current {
            Arc::make_mut(data).update(changed);
        }
    });
    Ok(())
}
