//! A logical name can be used by multiple records. All operations and sizes
//! refer to the physical object, never to a row or its position on screen.
use super::*;
use crate::features::{
    assistant::persistence,
    capture,
    health::{favorites, meal_labels::meal_title, meals},
};
use crate::infrastructure::{clock, database as db, photos::Asset};
use navi_health::meal::Day;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Link {
    Meal(String, String),
    Conversation(String, String),
    Investment(String),
    Favorite,
    Record(navi_extensions::RecordRef),
    Draft,
}

#[derive(Clone, PartialEq)]
pub(super) struct Item {
    pub asset: Asset,
    pub day: Option<Day>,
    pub links: Vec<Link>,
    pub savings: [Option<u64>; 2],
}

impl Item {
    pub fn id(&self) -> &str {
        &self.asset.names[0]
    }
    pub fn local(&self) -> bool {
        self.asset.archive.is_none()
    }
    pub fn candidate(&self) -> bool {
        self.local() && !self.links.is_empty() && !self.links.contains(&Link::Draft)
    }
    pub fn compactable(&self) -> bool {
        self.candidate()
            && self
                .links
                .iter()
                .all(|link| matches!(link, Link::Meal(..) | Link::Favorite))
    }
    pub fn needed(&self, archive: bool) -> [bool; 2] {
        [
            self.compactable() && self.savings[0].is_none(),
            archive && self.candidate() && self.savings[1].is_none(),
        ]
    }
    pub fn eligible(&self, action: Action) -> bool {
        match action {
            Action::Compact => self.compactable() && self.savings[0].is_some_and(|n| n > 0),
            Action::Archive => self.candidate() && self.savings[1].is_some_and(|n| n > 0),
            Action::Download => !self.local(),
        }
    }
    pub fn amount(&self, action: Action) -> Option<u64> {
        match action {
            Action::Download => self
                .asset
                .original_bytes()
                .map(|b| b.saturating_sub(self.asset.bytes)),
            Action::Archive => self.savings[1],
            Action::Compact => self.savings[0],
        }
    }
    pub fn old_enough(&self, today: Day, days: i32) -> bool {
        self.day.is_some_and(|day| today.days_since(day) >= days)
    }
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Usage {
    pub images: u64,
    pub database: u64,
    pub safety: u64,
    pub items: Vec<Arc<Item>>,
    pub revision: (u64, i64),
}

impl Usage {
    pub fn total(&self) -> u64 {
        self.images + self.database + self.safety
    }
    pub fn originals(&self) -> impl Iterator<Item = &Arc<Item>> {
        self.items.iter().filter(|i| !i.local())
    }

    // Only the touched names are restatted. Rejoin aliases if two outputs
    // deduplicate, including a newly downloaded original already on disk.
    pub fn update(&mut self, changed: Vec<Asset>) {
        if changed.is_empty() {
            return;
        }
        let mut by_name = HashMap::new();
        let mut targets = HashMap::new();
        for (i, item) in self.items.iter().enumerate() {
            for name in &item.asset.names {
                by_name.insert(name.clone(), i);
            }
            targets.insert(item.asset.key().to_owned(), i);
        }
        let mut removed = HashSet::new();
        for asset in changed {
            let mut sources: HashSet<_> = asset
                .names
                .iter()
                .filter_map(|name| by_name.get(name).copied())
                .collect();
            if let Some(i) = targets.get(asset.key()) {
                sources.insert(*i);
            }
            let mut next = Item {
                asset,
                day: None,
                links: vec![],
                savings: [None; 2],
            };
            for i in sources {
                let old = &self.items[i];
                removed.insert(i);
                if old.asset.key() == next.asset.key() {
                    next.asset.names.extend(old.asset.names.iter().cloned());
                    next.savings = old.savings;
                }
                next.day = next.day.max(old.day);
                for link in &old.links {
                    if !next.links.contains(link) {
                        next.links.push(link.clone());
                    }
                }
            }
            next.asset.names.sort_unstable();
            next.asset.names.dedup();
            self.items.push(Arc::new(next));
        }
        self.items = std::mem::take(&mut self.items)
            .into_iter()
            .enumerate()
            .filter_map(|(i, item)| (!removed.contains(&i)).then_some(item))
            .collect();
        self.images = self.items.iter().map(|i| i.asset.bytes).sum();
    }
}

// A disposable local index, never exported. Changing the encoder policy
// changes the cache name. No thumbnails, record titles or remote keys.
const CACHE: &str = "photo-estimates-v1.json";
type Estimates = BTreeMap<PathBuf, (u64, SystemTime, [Option<u64>; 2])>;

pub(super) fn save_estimates(dir: &Path, usage: &Usage) -> std::io::Result<()> {
    let values: Estimates = usage
        .items
        .iter()
        .filter(|item| item.savings != [None; 2])
        .map(|item| {
            (
                item.asset.key().to_owned(),
                (item.asset.bytes, item.asset.modified(), item.savings),
            )
        })
        .collect();
    let dir = dir.parent().unwrap();
    let temp = dir.join(".estimates.tmp");
    fs::write(&temp, serde_json::to_vec(&values)?)?;
    fs::rename(temp, dir.join(CACHE))
}

pub(super) fn sizes(dir: &Path, safety: &Path) -> std::io::Result<(u64, u64)> {
    let database = db::disk_size(dir.parent().unwrap())?;
    let mut bytes = 0;
    if safety.try_exists()? {
        for file in fs::read_dir(safety)? {
            let file = file?;
            if file.path().extension().is_some_and(|ext| ext == "nwbk") {
                bytes += file.metadata()?.len();
            }
        }
    }
    Ok((database, bytes))
}

// A photo write always replaces a link in the library directory. A warm
// snapshot avoids statting thousands of immutable blobs again when drilling
// down from Backup, reopening the page, or retrying a partial analysis.
#[derive(Clone, Default, PartialEq)]
struct Directory {
    modified: Option<SystemTime>,
    assets: Arc<Vec<Asset>>,
}

pub(super) async fn inventory(dir: PathBuf) -> Result<Arc<Vec<Asset>>, Failure> {
    let snapshot = global::<Directory>();
    let cached = snapshot.get_untracked();
    let (current, changed) = blocking(move || {
        let modified = if dir.try_exists()? {
            Some(fs::metadata(&dir)?.modified()?)
        } else {
            None
        };
        if cached.modified == modified {
            return Ok((cached, false));
        }
        let assets = Arc::new(photos::inventory(&dir)?);
        Ok::<_, std::io::Error>((Directory { modified, assets }, true))
    })
    .await
    .map_err(|_| Failure::Storage)?
    .map_err(|_| Failure::Storage)?;
    if changed {
        snapshot.set(current.clone());
    }
    Ok(current.assets)
}

pub(super) async fn scan() -> Result<Usage, Failure> {
    let Some(dir) = photos::folder() else {
        return Ok(Usage::default());
    };
    let revision = workflow::revision()?;
    let safety = db::safety_dir();
    let assets = inventory(dir.clone()).await?;
    let meals = meals::snapshot();
    let favorites = favorites::all();
    let drafts = capture::workflow::photo_names();
    let zone = clock::zone();
    let (chat, receipts, linked) = db::read(|c| {
        let mut linked = c
            .prepare(
                "SELECT a.storage_key,t.day,r.kind,
            r.record_id
            FROM record_attachments r JOIN attachments a ON a.id=r.attachment_id
            JOIN attachment_targets t USING(kind,record_id)",
            )
            .and_then(|mut s| {
                s.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(|e| e.to_string())?;
        // A note opens on the security it is about.
        let notes = navi_finance::research::note_securities(c).map_err(|e| e.to_string())?;
        for (_, _, kind, id) in &mut linked {
            if kind == "investment"
                && let Some(security) = notes.get(id)
            {
                id.clone_from(security);
            }
        }
        Ok((
            persistence::photo_links(c)?,
            navi_finance::import::receipts::ocr::photo_names(c).map_err(|e| e.to_string())?,
            linked,
        ))
    })
    .await
    .map_err(|_| Failure::Storage)?;
    blocking(move || {
        let (database, safety) = sizes(&dir, &safety)?;
        let date = |ms| {
            Day(jiff::Timestamp::from_millisecond(ms)
                .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
                .to_zoned_datetime(zone.clone())
                .date())
        };
        let mut refs = HashMap::<String, Vec<(Option<Day>, Link)>>::new();
        let meal_titles: HashMap<_, _> = meals
            .iter()
            .map(|m| (m.id.as_str(), meal_title(m)))
            .collect();
        let uses: HashMap<_, _> = favorites
            .iter()
            .map(|v| (v.id.as_str(), date(v.used_at_ms)))
            .collect();
        for (file, day, kind, id) in linked {
            if kind == "favorite" {
                refs.entry(file)
                    .or_default()
                    .push((uses.get(id.as_str()).copied(), Link::Favorite));
                continue;
            }
            let link = match (kind.as_str(), meal_titles.get(id.as_str())) {
                ("investment", _) => Link::Investment(id),
                ("meal", Some(title)) => Link::Meal(id, title.clone()),
                _ => {
                    let Ok(kind) = serde_json::from_value::<navi_extensions::RecordType>(
                        serde_json::Value::String(kind),
                    ) else {
                        continue;
                    };
                    Link::Record(navi_extensions::RecordRef {
                        kind,
                        id,
                        day: day.clone(),
                    })
                }
            };
            refs.entry(file).or_default().push((day.parse().ok(), link));
        }
        for link in chat {
            let entries = refs.entry(link.name).or_default();
            if link.unsent {
                entries.push((None, Link::Draft));
            }
            entries.push((
                Some(date(link.at_ms)),
                Link::Conversation(link.session, link.title),
            ));
        }
        for name in drafts.into_iter().chain(receipts) {
            refs.entry(name).or_default().push((None, Link::Draft));
        }
        let cache: Estimates = fs::read(dir.parent().unwrap().join(CACHE))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        let mut usage = Usage {
            revision,
            database,
            safety,
            ..Default::default()
        };
        for asset in assets.iter() {
            usage.images += asset.bytes;
            let savings = cache.get(asset.key()).and_then(|(len, modified, values)| {
                (*len == asset.bytes && *modified == asset.modified()).then_some(*values)
            });
            let mut day = None;
            let mut links = vec![];
            for name in &asset.names {
                for (at, link) in refs.remove(name).unwrap_or_default() {
                    day = day.max(at);
                    if !links.contains(&link) {
                        links.push(link);
                    }
                }
            }
            usage.items.push(Arc::new(Item {
                asset: asset.clone(),
                day,
                links,
                savings: savings.unwrap_or_default(),
            }));
        }
        Ok::<_, std::io::Error>(usage)
    })
    .await
    .map_err(|_| Failure::Storage)?
    .map_err(|_| Failure::Storage)
}
