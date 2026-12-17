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
    progress().with(|p| p.as_ref().is_some_and(|p| p.phase != Phase::Analyzing)) || workflow::busy()
}
pub(super) fn begin(phase: Phase, total: usize) {
    // Replacing a phase invalidates any estimate still on a worker.
    global::<Queue>().update(|q| q.generation += 1);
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

#[derive(Default, Clone, PartialEq)]
struct Queue {
    generation: u64,
    visible: std::collections::VecDeque<String>,
    selected: Vec<String>,
}

pub(super) fn visible(id: &str) {
    global::<Queue>().update(|q| {
        q.visible.push_front(id.into());
        q.visible.truncate(36);
    });
}
pub(super) fn prioritize(items: impl Iterator<Item = String>) {
    global::<Queue>().update(|q| q.selected = items.collect());
}

pub(super) fn load() {
    if progress().with_untracked(|p| p.as_ref().is_some_and(|p| p.phase != Phase::Analyzing)) {
        return;
    }
    report().set(Report::default());
    begin(Phase::Reading, 0);
    tasks::spawn_app(async {
        match index::scan().await {
            Ok(data) => {
                publish(Some(Arc::new(data)));
                resume();
            }
            Err(error) => {
                report().update(|r| r.failure = Some(error));
                progress().set(None);
            }
        }
    });
}

// Selection and preview stay live. A confirmed operation preempts estimates;
// its owner resumes the remaining work using the updated inventory.
pub(super) fn resume() {
    let Some(data) = usage().get_untracked() else {
        progress().set(None);
        return;
    };
    let archive = cfg!(unix) && untracked(workflow::configured);
    let pending: std::collections::BTreeMap<_, _> = data
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.needed(archive).contains(&true))
        .map(|(i, item)| (item.id().to_owned(), i))
        .collect();
    if pending.is_empty() {
        progress().set(None);
        return;
    }
    begin(Phase::Analyzing, pending.len());
    let generation = global::<Queue>().with_untracked(|q| q.generation);
    tasks::spawn_app(async move {
        let current = || global::<Queue>().with_untracked(|q| q.generation == generation);
        let result = analyze(data, pending, archive, current).await;
        if current() {
            if let Err(error) = result {
                report().update(|r| r.failure = Some(error));
            }
            progress().set(None);
        }
    });
}

async fn analyze(
    mut data: Arc<Usage>,
    mut pending: std::collections::BTreeMap<String, usize>,
    archive: bool,
    current: impl Fn() -> bool,
) -> Result<(), Failure> {
    let library = Library::current().ok_or(Failure::Storage)?;
    let total = pending.len();
    let mut unreadable = false;
    while current() && !pending.is_empty() && !stopped() {
        let mut selected = None;
        global::<Queue>().update(|q| {
            while let Some(id) = q.selected.pop() {
                if let Some(i) = pending.remove(&id) {
                    selected = Some(i);
                    break;
                }
            }
        });
        let i = selected
            .or_else(|| {
                global::<Queue>()
                    .with_untracked(|q| q.visible.iter().find_map(|id| pending.remove(id)))
            })
            .unwrap_or_else(|| pending.pop_first().unwrap().1);
        let asset = data.items[i].asset.clone();
        let needed = data.items[i].needed(archive);
        let reader = library.clone();
        let value = blocking(move || {
            let bytes = reader.read(&asset).ok()?;
            photos::savings(&bytes, needed).ok()
        })
        .await
        .map_err(|_| Failure::Storage)?;
        if !current() {
            return Ok(());
        }
        if let Some(value) = value {
            let item = Arc::make_mut(&mut Arc::make_mut(&mut data).items[i]);
            for (old, new) in item.savings.iter_mut().zip(value) {
                *old = old.or(new);
            }
        } else {
            unreadable = true;
        }
        advance();
        let done = total - pending.len();
        let checkpoint = done.is_multiple_of(32) || pending.is_empty() || stopped();
        if checkpoint
            || done.is_multiple_of(8)
            || selected.is_some() && global::<Queue>().with_untracked(|q| q.selected.is_empty())
        {
            usage().set(Some(data.clone()));
        }
        if checkpoint {
            let dir = library.dir.clone();
            let snapshot = data.clone();
            if !matches!(
                blocking(move || index::save_estimates(&dir, &snapshot)).await,
                Ok(Ok(()))
            ) {
                log::warn!("storage: estimate cache unavailable");
            }
        }
    }
    if current() {
        if stopped() {
            report().update(|r| r.interrupted = true);
        }
        if unreadable {
            report().update(|r| r.failure = Some(Failure::PhotoRead));
        }
    }
    Ok(())
}

pub(super) async fn batch_job(items: Vec<Arc<Item>>, action: Action) {
    let Some(mut data) = usage().get_untracked() else {
        progress().set(None);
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
            publish(Some(data));
        }
        Err(error) => {
            outcome.failure = Some(error);
            outcome.pending = items.iter().map(|i| i.id().to_owned()).collect();
            if outcome.completed > 0
                && let Ok(actual) = index::scan().await
            {
                outcome.released = before.saturating_sub(actual.images);
                publish(Some(Arc::new(actual)));
            }
        }
    }
    let complete = outcome.failure.is_none() && !outcome.interrupted;
    report().set(outcome);
    if complete {
        resume();
    } else {
        progress().set(None);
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
    let task = match action {
        Action::Compact => workflow::Task::Compact,
        Action::Archive => workflow::Task::Archive,
        Action::Download => workflow::Task::Download,
    };
    workflow::run(task, async {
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
    })
    .await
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
    let result = changed.and_then(|changed| {
        if let Some(error) = result.failure {
            return Err(error);
        }
        if let Some(mut data) = usage().get_untracked() {
            Arc::make_mut(&mut data).update(changed);
            publish(Some(data));
        }
        Ok(())
    });
    resume();
    result
}
