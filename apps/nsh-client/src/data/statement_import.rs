//! SQLite-backed import drafts; signals change only after successful writes.
use super::{db, finance};
use navi_finance::{
    import::{
        Status, Summary,
        store::{self, Draft, Receipt},
    },
    repository,
    statement::Provider,
};
use nsh_core::prelude::*;
use std::rc::Rc;
/// The available statement readers. Native detection remains the automatic
/// route (including Android shares); extensions run only after explicit choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reader {
    Automatic,
    Alipay,
    Wechat,
    Cmb,
    #[cfg(feature = "extensions")]
    Extension {
        id: String,
        name: String,
        version: String,
        suffixes: Vec<String>,
    },
}

impl Reader {
    pub fn suffixes(&self) -> Vec<String> {
        let native = match self {
            Self::Automatic => &["csv", "xlsx", "txt"][..],
            Self::Alipay => &["csv"],
            Self::Wechat => &["xlsx", "csv"],
            Self::Cmb => &["txt"],
            #[cfg(feature = "extensions")]
            Self::Extension { suffixes, .. } => return suffixes.clone(),
        };
        native.iter().map(|suffix| (*suffix).to_owned()).collect()
    }

    /// Apply the reader's actual parser limit before the native picker reads bytes.
    pub fn max_file_bytes(&self) -> usize {
        match self {
            #[cfg(feature = "extensions")]
            Self::Extension { .. } => navi_extensions::importer::MAX_IMPORT_FILE_BYTES + 3,
            _ => navi_finance::statement::MAX_FILE_BYTES,
        }
    }

    fn expected_provider(&self) -> Option<Provider> {
        match self {
            Self::Automatic => None,
            Self::Alipay => Some(Provider::Alipay),
            Self::Wechat => Some(Provider::WechatPay),
            Self::Cmb => Some(Provider::CmbCreditCard),
            #[cfg(feature = "extensions")]
            Self::Extension { .. } => None,
        }
    }
}

pub fn readers() -> Vec<Reader> {
    let native = vec![
        Reader::Automatic,
        Reader::Alipay,
        Reader::Wechat,
        Reader::Cmb,
    ];
    #[cfg(feature = "extensions")]
    {
        native
            .into_iter()
            .chain(
                super::extensions::importers()
                    .into_iter()
                    .filter_map(|ext| {
                        let manifest = ext.manifest();
                        Some(Reader::Extension {
                            id: manifest.id.clone(),
                            name: manifest.name.clone(),
                            version: manifest.version.clone(),
                            suffixes: manifest.importer.as_ref()?.extensions.clone(),
                        })
                    }),
            )
            .collect()
    }
    #[cfg(not(feature = "extensions"))]
    {
        native
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OpenFailure {
    #[error("resume or discard the current import first")]
    Busy,
    #[error("unreadable statement file")]
    Unreadable,
    #[error("statement is not from the selected reader")]
    ReaderMismatch,
    #[cfg(feature = "extensions")]
    #[error("the selected extension importer could not read the file")]
    ExtensionFailed,
    #[error("cannot store statement draft")]
    Storage,
}

#[derive(Clone, Default, PartialEq)]
struct State {
    draft: Option<Rc<Draft>>,
    report: Option<Rc<navi_finance::statement::Report>>,
    rows: Rc<Vec<navi_finance::import::Candidate>>,
    selected: Summary,
}
impl State {
    fn new(draft: Option<Draft>) -> Self {
        let report = draft.as_ref().map(Draft::report);
        let rows = draft
            .as_ref()
            .zip(report.as_ref())
            .map(|(d, r)| d.review_report(r))
            .unwrap_or_default();
        Self::from_parts(draft.map(Rc::new), report.map(Rc::new), Rc::new(rows))
    }

    fn from_parts(
        draft: Option<Rc<Draft>>,
        report: Option<Rc<navi_finance::statement::Report>>,
        rows: Rc<Vec<navi_finance::import::Candidate>>,
    ) -> Self {
        let selected = draft.as_ref().map_or_else(Summary::default, |draft| {
            Summary::from_entries(
                rows.iter()
                    .enumerate()
                    .filter(|(i, c)| draft.is_selected(*i, c))
                    .filter_map(|(_, c)| c.transaction.as_ref()),
            )
        });
        Self {
            draft,
            report,
            rows,
            selected,
        }
    }
}
fn state() -> Signal<State> {
    global::<State>()
}
#[cfg(feature = "extensions")]
#[derive(Clone, Default, PartialEq)]
struct Generation(u64);

#[cfg(feature = "extensions")]
pub(crate) fn generation() -> u64 {
    global::<Generation>().with(|g| g.0)
}

fn publish_state(next: State) {
    #[cfg(feature = "extensions")]
    global::<Generation>().update(|g| g.0 += 1);
    state().set(next);
}
pub fn has_draft() -> bool {
    state().with(|s| s.draft.is_some())
}
pub fn current() -> Option<Rc<Draft>> {
    state().with(|s| s.draft.clone())
}
pub fn report() -> Option<Rc<navi_finance::statement::Report>> {
    state().with(|s| s.report.clone())
}
pub fn rows() -> Rc<Vec<navi_finance::import::Candidate>> {
    state().with(|s| s.rows.clone())
}
pub fn selected_summary() -> Summary {
    state().with(|s| s.selected.clone())
}
pub fn selected_count() -> usize {
    state().with(|s| s.selected.count)
}
pub fn load() -> Result<(), String> {
    let draft = db::with(store::active)
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    publish_state(State::new(draft));
    Ok(())
}

pub(crate) async fn load_async() -> Result<(), String> {
    let (draft, report, rows) = db::read(|c| {
        let draft = store::active(c).map_err(|e| e.to_string())?;
        let report = draft.as_ref().map(Draft::report);
        let rows = draft
            .as_ref()
            .zip(report.as_ref())
            .map(|(draft, report)| draft.review_report(report))
            .unwrap_or_default();
        Ok((draft, report, rows))
    })
    .await?;
    publish_state(State::from_parts(
        draft.map(Rc::new),
        report.map(Rc::new),
        Rc::new(rows),
    ));
    Ok(())
}

pub(super) fn publish_review(draft: Draft) {
    publish_state(State::new(Some(draft)));
}
pub async fn open_file(name: String, bytes: Vec<u8>) -> Result<(), OpenFailure> {
    // A shared file never runs an extension, even if its suffix matches.
    open_reader(Reader::Automatic, name, bytes).await
}

pub async fn open_reader(reader: Reader, name: String, bytes: Vec<u8>) -> Result<(), OpenFailure> {
    if untracked(has_draft) {
        return Err(OpenFailure::Busy);
    }
    if bytes.len() > reader.max_file_bytes() {
        return Err(OpenFailure::Unreadable);
    }
    let (rules, journal) = db::with(|c| -> Result<_, repository::Error> {
        Ok((repository::rules(c)?, repository::transactions(c)?))
    })
    .ok_or(OpenFailure::Storage)?
    .map_err(|_| OpenFailure::Storage)?;
    let mut prepared = match reader {
        #[cfg(feature = "extensions")]
        Reader::Extension {
            id,
            name: parser_name,
            version,
            suffixes,
        } => {
            use navi_extensions::{ImportFile, ImporterSpec};
            // A bounded UTF-8 text file, without its filesystem path. The
            // selected version and grant are checked again by the host.
            let text = String::from_utf8(
                bytes
                    .strip_prefix(b"\xef\xbb\xbf")
                    .unwrap_or(&bytes)
                    .to_vec(),
            )
            .map_err(|_| OpenFailure::Unreadable)?;
            let file = ImportFile {
                name: name.clone(),
                text,
            };
            file.check(&ImporterSpec {
                extensions: suffixes,
            })
            .map_err(|_| OpenFailure::Unreadable)?;
            let output = super::extensions::parse_statement(&id, &version, file)
                .await
                .map_err(|_| OpenFailure::ExtensionFailed)?;
            let report = external_report(&id, parser_name, version, output)?;
            store::read_parsed(&name, report, rules, journal)
                .map_err(|_| OpenFailure::ExtensionFailed)?
        }
        native => {
            let expected = native.expected_provider();
            let (send, receive) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let result = store::read_file(&name, &bytes, rules, journal)
                    .map_err(|_| OpenFailure::Unreadable)
                    .and_then(|prepared| {
                        if expected.is_some_and(|expected| expected != prepared.report.provider) {
                            return Err(OpenFailure::ReaderMismatch);
                        }
                        Ok(prepared)
                    });
                let _ = send.send(result);
            });
            receive.await.map_err(|_| OpenFailure::Unreadable)??
        }
    };
    db::with(|c| store::keep_prepared(c, &mut prepared))
        .ok_or(OpenFailure::Storage)?
        .map_err(|_| {
            if untracked(has_draft) {
                OpenFailure::Busy
            } else {
                OpenFailure::Storage
            }
        })?;
    publish_state(State::from_parts(
        Some(Rc::new(prepared.draft)),
        Some(Rc::new(prepared.report)),
        Rc::new(prepared.rows),
    ));
    Ok(())
}

#[cfg(feature = "extensions")]
fn external_report(
    id: &str,
    name: String,
    version: String,
    output: navi_extensions::ImportReport,
) -> Result<navi_finance::statement::Report, OpenFailure> {
    use navi_extensions::{ImportIssueCode, ImportKind};
    use navi_finance::statement;
    let parser = statement::ExtensionProvider::new(id, name, version)
        .map_err(|_| OpenFailure::ExtensionFailed)?;
    let mut rows = Vec::with_capacity(output.rows.len());
    for row in output.rows {
        let (at, has_time) = row.at().map_err(|_| OpenFailure::ExtensionFailed)?;
        let amount = row.amount().map_err(|_| OpenFailure::ExtensionFailed)?;
        let description = [&row.payee, &row.item, &row.payment_method]
            .into_iter()
            .filter_map(|part| part.as_deref())
            .collect::<Vec<_>>()
            .join(" · ");
        rows.push(statement::Row {
            line: Some(row.line),
            at,
            has_time,
            amount,
            description: if description.is_empty() {
                "未命名交易".into()
            } else {
                description
            },
            currency: row.currency,
            payee: row.payee,
            item: row.item,
            payment_method: row.payment_method,
            provider_type: None,
            reference: row.reference,
            category_hint: row.category_hint,
            kind: match row.kind {
                ImportKind::Expense => statement::Kind::Expense,
                ImportKind::Income => statement::Kind::Income,
                ImportKind::Refund => statement::Kind::Refund,
                ImportKind::TransferIn => statement::Kind::TransferIn,
                ImportKind::TransferOut => statement::Kind::TransferOut,
                ImportKind::NeedsDirection => statement::Kind::NeedsDirection,
            },
        });
    }
    let issues = output
        .issues
        .into_iter()
        .map(|issue| statement::Issue {
            line: issue.line,
            code: match issue.code {
                ImportIssueCode::InvalidDate => statement::IssueCode::InvalidDate,
                ImportIssueCode::IgnoredStatus => statement::IssueCode::IgnoredStatus,
                ImportIssueCode::UnsupportedDirection => statement::IssueCode::UnsupportedDirection,
                ImportIssueCode::InvalidAmount => statement::IssueCode::InvalidAmount,
                ImportIssueCode::ZeroAmount => statement::IssueCode::ZeroAmount,
                ImportIssueCode::MalformedRow => statement::IssueCode::MalformedRow,
            },
        })
        .collect();
    Ok(statement::Report {
        provider: Provider::Extension(parser),
        rows,
        issues,
        candidates: output.candidate_count,
    })
}

pub fn update(edit: impl FnOnce(&mut Draft)) -> Result<(), String> {
    let previous = untracked(|| state().get());
    let old = previous.draft.as_ref().ok_or("no import draft")?;
    let mut draft = (**old).clone();
    edit(&mut draft);
    draft.prune_pending_purposes();
    let report = previous.report;
    let rows = if old.rules == draft.rules
        && old.corrections == draft.corrections
        && old.payee_overrides == draft.payee_overrides
        && old.journal == draft.journal
    {
        previous.rows
    } else {
        let rows = draft.review_report(report.as_ref().ok_or("missing import report")?);
        // A new duplicate (or changed duplicate evidence) needs another
        // deliberate selection; a stored toggle must not silently override it.
        for (i, (before, after)) in previous.rows.iter().zip(&rows).enumerate() {
            if !matches!(after.status, Status::New | Status::PossibleDuplicate)
                || (after.status == Status::PossibleDuplicate
                    && (before.status != after.status || before.transaction != after.transaction))
            {
                draft.selected.remove(&i);
            }
        }
        Rc::new(rows)
    };
    db::with(|c| store::save(c, &draft))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    publish_state(State::from_parts(Some(Rc::new(draft)), report, rows));
    Ok(())
}
pub fn discard() -> Result<(), String> {
    db::with(store::discard)
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    publish_state(State::new(None));
    Ok(())
}
/// A stale review is retained and refreshed; the owner must confirm again.
pub fn confirm(expected: &Draft) -> Result<Option<Receipt>, String> {
    let draft = untracked(current).ok_or("no import draft")?;
    if !std::ptr::eq(draft.as_ref(), expected) && draft.as_ref() != expected {
        return Ok(None);
    }
    let result = db::with(|c| store::confirm(c, &draft))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    if result.is_none() {
        let mut draft = (*draft).clone();
        db::with(|c| -> Result<(), repository::Error> {
            draft.refresh(c)?;
            store::save(c, &draft)
        })
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
        publish_state(State::new(Some(draft)));
    } else if let Some(receipt) = result.as_ref() {
        batch(|| {
            publish_state(State::new(None));
            finance::reflect_import(receipt.entries(), true);
        });
        #[cfg(feature = "extensions")]
        {
            super::extensions::after_commit(receipt, &draft.journal);
            super::extensions::emissions::imported(receipt);
        }
    }
    Ok(result)
}

/// Remove only the unchanged rows from this receipt. No preferences or
/// account definitions are reverted, even when later records use them.
pub fn undo(receipt: &Receipt) -> Result<(), String> {
    db::with(|c| store::undo(c, receipt))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    #[cfg(feature = "extensions")]
    super::extensions::cancel_undo(receipt);
    finance::reflect_import(receipt.entries(), false);
    Ok(())
}
