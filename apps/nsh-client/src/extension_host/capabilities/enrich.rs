//! An optional reader sees only the owner-requested parsed row. Its result
//! stays a suggestion until the owner applies it to the exact current draft.
use navi_extensions::{
    EnrichmentInput, EnrichmentOutput, EnrichmentSuggestion, ImportKind, ImportRow, Permission,
};
use navi_finance::{
    account::Account,
    import::{self, Candidate, Rules, Status, store::Correction},
    statement::Kind,
};
use nsh_core::prelude::*;

use crate::{
    extension_host::{
        audit, bridge::native_pages, dependencies_available, get, installed, revision,
    },
    features::import::statement_import as data,
    i18n::catalog::copy,
};

#[derive(Clone, Debug, PartialEq)]
struct Target {
    generation: u64,
    index: usize,
    row: Candidate,
}
#[derive(Clone, Debug, PartialEq)]
pub struct EnrichmentCard {
    pub name: String,
    pub payee: Option<String>,
    pub category: Option<Account>,
    pub reason: String,
    owner: String,
    version: String,
    epoch: (u64, u64),
    target: Target,
    suggestion: EnrichmentSuggestion,
}

fn eligible(id: &str, version: &str) -> bool {
    get(id).is_some_and(|ext| {
        ext.enabled
            && ext.manifest().version == version
            && ext.manifest().statement_enricher
            && ext.granted.contains(&Permission::EnrichStatement)
            && dependencies_available(id)
    })
}
pub fn enrich_available() -> bool {
    installed()
        .iter()
        .any(|ext| eligible(&ext.manifest().id, &ext.manifest().version))
}
fn target(index: usize) -> Option<Target> {
    let row = data::rows().get(index)?.clone();
    (!matches!(row.status, Status::Duplicate | Status::Conflict)).then(|| Target {
        generation: data::generation(),
        index,
        row,
    })
}
fn current(target: &Target) -> bool {
    data::generation() == target.generation && data::rows().get(target.index) == Some(&target.row)
}
fn input(target: &Target) -> Option<EnrichmentInput> {
    let c = &target.row.row;
    let amount = match c.kind {
        Kind::Expense | Kind::TransferOut => -c.amount.checked_abs()?,
        Kind::Income | Kind::Refund | Kind::TransferIn => c.amount.checked_abs()?,
        Kind::NeedsDirection => c.amount,
    };
    let kind = match c.kind {
        Kind::Expense => ImportKind::Expense,
        Kind::Income => ImportKind::Income,
        Kind::Refund => ImportKind::Refund,
        Kind::TransferIn => ImportKind::TransferIn,
        Kind::TransferOut => ImportKind::TransferOut,
        Kind::NeedsDirection => ImportKind::NeedsDirection,
    };
    Some(EnrichmentInput {
        row: ImportRow {
            line: c.line?,
            date: if c.has_time {
                format!(
                    "{}T{:02}:{:02}:{:02}",
                    c.at.date(),
                    c.at.hour(),
                    c.at.minute(),
                    c.at.second()
                )
            } else {
                c.at.date().to_string()
            },
            kind,
            amount_minor: amount.to_string(),
            currency: c.currency.clone(),
            description: None,
            provider_type: None,
            payee: c.payee.clone(),
            item: c.item.clone(),
            payment_method: c.payment_method.clone(),
            reference: c.reference.clone(),
            category_hint: c.category_hint.clone(),
        },
    })
}
fn proposed_fields(
    target: &Target,
    suggestion: &EnrichmentSuggestion,
) -> (Option<String>, Option<Account>) {
    let row = &target.row;
    let payee = suggestion
        .payee
        .as_ref()
        .filter(|payee| {
            row.row.payee.as_ref() != Some(*payee)
                && !payee.trim().is_empty()
                && payee.len() <= 1024
                && !payee.chars().any(char::is_control)
        })
        .cloned();
    // Keep this lookup local. The reader sees neither the owner's rules nor
    // their matched category. Preview the exact change before applying it.
    if let Some(name) = &payee
        && matches!(row.row.kind, Kind::Expense | Kind::Income)
        && let Some(draft) = data::current()
        && !draft.corrections.contains_key(&target.index)
    {
        let mut proposed = row.row.clone();
        proposed.payee = Some(name.clone());
        if let Some(category) = import::remembered_category(&draft.rules, &proposed) {
            return (payee, (category != row.category).then_some(category));
        }
    }
    let category = suggestion.category_hint.as_ref().and_then(|hint| {
        let valid = match row.row.kind {
            Kind::Income => matches!(hint.as_str(), "salary" | "other"),
            Kind::Expense | Kind::Refund => matches!(
                hint.as_str(),
                "dining"
                    | "coffee"
                    | "groceries"
                    | "housing"
                    | "utilities"
                    | "shopping"
                    | "entertainment"
                    | "transport"
                    | "other"
            ),
            _ => false,
        };
        if !valid {
            return None;
        }
        let mut proposed = row.row.clone();
        proposed.category_hint = Some(hint.clone());
        let category = import::category_of(&Rules::default(), &proposed);
        (category != row.category).then_some(category)
    });
    (payee, category)
}

/// No automatic scan: one owner action, one parsed row and at most three
/// suggestions per granted reader. A changed draft or reader discards replies.
pub async fn enrich_row(index: usize) -> Result<Vec<EnrichmentCard>, String> {
    let target = untracked(|| target(index)).ok_or_else(stale)?;
    let input = input(&target).ok_or_else(|| {
        copy(
            "This row cannot be sent to an enricher.",
            "这条账单行无法提供给补充扩展。",
        )
        .to_owned()
    })?;
    let readers = untracked(installed)
        .into_iter()
        .filter(|ext| untracked(|| eligible(&ext.manifest().id, &ext.manifest().version)))
        .collect::<Vec<_>>();
    if readers.len() > 8 {
        return Err(copy(
            "Too many enrichers are enabled. Turn off unused ones first.",
            "启用的补充扩展过多，请先停用不需要的扩展。",
        )
        .into());
    }
    let mut cards = Vec::new();
    let mut settled = 0usize;
    let requested = readers.len();
    for ext in readers {
        let manifest = ext.manifest();
        let (id, name, version) = (
            manifest.id.clone(),
            manifest.name.clone(),
            manifest.version.clone(),
        );
        if !untracked(|| eligible(&id, &version)) {
            continue;
        }
        let epoch = revision(&id);
        let output = async {
            input.check()?;
            let result = native_pages::call_handler(
                &ext,
                "enrichStatement",
                serde_json::to_value(&input).map_err(|e| e.to_string())?,
            )
            .await?;
            let output: EnrichmentOutput =
                serde_json::from_value(result).map_err(|e| e.to_string())?;
            output.check()?;
            Ok::<_, String>(output)
        }
        .await;
        if !untracked(|| current(&target)) {
            return Err(stale());
        }
        if revision(&id) != epoch || !untracked(|| eligible(&id, &version)) {
            continue;
        }
        if let Ok(output) = output {
            audit(&id, "statement-enriched");
            settled += 1;
            for suggestion in output.suggestions {
                let (payee, category) = proposed_fields(&target, &suggestion);
                if payee.is_none() && category.is_none() {
                    continue;
                }
                cards.push(EnrichmentCard {
                    name: name.clone(),
                    payee,
                    category,
                    reason: suggestion.reason.clone(),
                    owner: id.clone(),
                    version: version.clone(),
                    epoch,
                    target: target.clone(),
                    suggestion,
                });
            }
        } else {
            audit(&id, "statement-enrichment-failed");
        }
    }
    if settled == 0 && requested > 0 {
        return Err(copy(
            "The enabled extension could not suggest fields for this row.",
            "已启用的扩展未能为此账单行提供建议。",
        )
        .into());
    }
    Ok(cards)
}

fn stale() -> String {
    copy(
        "This row or extension changed. Request suggestions again.",
        "账单行或扩展已变更，请重新请求建议。",
    )
    .into()
}
pub fn apply_enrichment(card: &EnrichmentCard) -> Result<(), String> {
    if revision(&card.owner) != card.epoch
        || !untracked(|| eligible(&card.owner, &card.version) && current(&card.target))
    {
        return Err(stale());
    }
    let (payee, category) = proposed_fields(&card.target, &card.suggestion);
    if payee != card.payee || category != card.category || payee.is_none() && category.is_none() {
        return Err(stale());
    }
    let index = card.target.index;
    let kind = card.target.row.row.kind;
    data::update(|draft| {
        if let Some(payee) = payee {
            draft.payee_overrides.insert(index, payee);
        }
        if let Some(category) = category {
            draft.corrections.insert(
                index,
                Correction {
                    kind,
                    category,
                    other: None,
                },
            );
        }
    })?;
    audit(&card.owner, "statement-enrichment-applied");
    Ok(())
}
