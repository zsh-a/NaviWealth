//! A statement proposal edits local review choices, never the file, receipt
//! queue or posted journal. Final posting stays in the native review.
use super::*;
use navi_finance::{
    import::{
        Candidate, Rules, Status,
        store::{self, Correction, Draft},
    },
    statement::Kind,
};
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub provider: Option<String>,
    pub name: String,
    pub account: Option<Account>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum State {
    Rule {
        draft: Option<i64>,
        mapping: Mapping,
    },
    Row {
        source: i64,
        index: usize,
        id: String,
        payee: String,
        day: Day,
        amount: i64,
        currency: String,
        kind: Kind,
        category: Account,
        edit: Option<Correction>,
        selected: Option<bool>,
    },
}
fn mapping(r: &Rules, provider: Option<&str>, name: &str) -> Option<Account> {
    match provider {
        Some(key) => r.methods.get(key)?.get(name),
        None => r.payees.get(name),
    }
    .cloned()
}
fn line(draft: &Draft, row: &Candidate, index: usize) -> State {
    State::Row {
        source: draft.source_key(),
        index,
        id: row.id.clone(),
        payee: row.row.payee.clone().unwrap_or_else(|| row.method.clone()),
        day: Day(row.row.at.date()),
        amount: row.row.amount,
        currency: row.row.currency.clone(),
        kind: row.row.kind,
        category: row.category.clone(),
        edit: draft.corrections.get(&index).cloned(),
        selected: draft.selected.get(&index).copied(),
    }
}
fn draft() -> Result<Option<std::sync::Arc<Draft>>, String> {
    let d = statement_import::current();
    if d.as_ref().is_some_and(|d| d.receipt_batch) {
        return Err("use_native_receipt_review".into());
    }
    Ok(d)
}

pub(crate) fn inspect(args: &Value) -> Result<Value, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Query {
        kind: String,
        #[serde(default)]
        offset: usize,
    }
    let Query { kind, offset } =
        serde_json::from_value(args.clone()).map_err(|_| "invalid_query")?;
    let current = draft()?;
    let rows = match kind.as_str() {
        "rules" => {
            let rules = match &current {
                Some(d) => d.rules.clone(),
                None => finance::mapping_rules().map_err(|_| "assistant_storage")?,
            };
            let mut values = Vec::new();
            for (provider, methods) in rules.methods {
                for (name, account) in methods {
                    values.push(json!({"provider":provider,"name":name,"account":account}));
                }
            }
            for (name, account) in rules.payees {
                values.push(json!({"name":name,"account":account}));
            }
            values
        }
        "rows" => {
            let d = current.as_ref().ok_or("no_statement")?;
            d.review().iter().enumerate().skip(offset).take(31).map(|(index,c)|json!({
                "row":index+1,"day":c.row.at.date(),"provider":d.parsed.provider.key(),"method":c.method,
                "payee":c.row.payee,"currency":c.row.currency,"amount":money::format(c.row.amount),"category":c.category,
                "status":format!("{:?}",c.status),"selected":d.is_selected(index,c)
            })).collect()
        }
        _ => return Err("invalid_query".into()),
    };
    let mut items = rows
        .into_iter()
        .skip(if kind == "rows" { 0 } else { offset })
        .take(31)
        .collect::<Vec<_>>();
    let more = items.len() > 30;
    items.truncate(30);
    Ok(
        json!({"scope":current.map(|d|d.source_key().to_string()).unwrap_or_else(||"saved".into()),"items":items,"next_offset":more.then(||offset+30)}),
    )
}

pub(super) fn snapshot(patch: &Patch) -> Result<State, String> {
    let current = draft()?;
    let source = current.as_ref().map(|d| d.source_key());
    let expected = source
        .map(|s| s.to_string())
        .unwrap_or_else(|| "saved".into());
    match patch {
        Patch::Mapping {
            scope,
            name,
            provider,
            ..
        } if scope == &expected => {
            if name.trim().is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
                return Err("invalid_mapping".into());
            }
            let rules = match &current {
                Some(d) => d.rules.clone(),
                None => finance::mapping_rules().map_err(|_| "assistant_storage")?,
            };
            let account = mapping(&rules, provider.as_deref(), name);
            if let Some(p) = provider
                && account.is_none()
                && !current.as_ref().is_some_and(|d| {
                    d.parsed.provider.key() == p
                        && statement_import::rows().iter().any(|c| c.method == *name)
                })
                && !matches!(
                    p.as_str(),
                    "wechat" | "alipay" | "jd" | "cmb-credit" | "ccb" | "bank-sms" | "generic"
                )
            {
                return Err("unknown_provider".into());
            }
            Ok(State::Rule {
                draft: source,
                mapping: Mapping {
                    name: name.clone(),
                    provider: provider.clone(),
                    account,
                },
            })
        }
        Patch::ImportRow { scope, row, .. } if scope == &expected && *row > 0 => {
            let d = current.ok_or("no_statement")?;
            let rows = statement_import::rows();
            let candidate = rows.get(*row - 1).ok_or("unknown_row")?;
            if !matches!(candidate.row.kind, Kind::Income | Kind::Expense)
                || matches!(candidate.status, Status::Duplicate | Status::Conflict)
            {
                return Err("use_native_import_review".into());
            }
            Ok(line(&d, candidate, *row - 1))
        }
        _ => Err("read_import_again".into()),
    }
}
impl State {
    pub fn in_draft(&self) -> bool {
        !matches!(self, Self::Rule { draft: None, .. })
    }

    pub fn key(&self) -> String {
        match self {
            Self::Rule { mapping: m, .. } => format!("mapping:{:?}:{}", m.provider, m.name),
            Self::Row { index, .. } => format!("statement:{index}"),
        }
    }
    pub fn label(&self) -> String {
        match self {
            Self::Rule { draft, mapping: m } => format!(
                "{} · {} · {} → {}",
                if draft.is_some() {
                    copy("Statement draft", "账单草稿")
                } else {
                    copy("Saved rule", "已保存规则")
                },
                m.provider
                    .clone()
                    .unwrap_or_else(|| copy("Merchant", "商家")),
                m.name,
                m.account
                    .as_ref()
                    .map_or_else(|| copy("Not mapped", "未映射"), ToString::to_string)
            ),
            Self::Row {
                index,
                payee,
                day,
                amount,
                currency,
                category,
                selected,
                ..
            } => format!(
                "#{} · {day} · {payee} · {currency} {}\n{category} · {}",
                index + 1,
                money::format(*amount),
                match selected {
                    Some(true) => copy("Include", "勾选"),
                    Some(false) => copy("Exclude", "跳过"),
                    None => copy("Automatic selection", "自动选择"),
                }
            ),
        }
    }
    pub fn next(&self, p: &Patch) -> Result<Self, String> {
        let mut next = self.clone();
        match (p, &mut next) {
            (
                Patch::Mapping {
                    account, remove, ..
                },
                Self::Rule { mapping, .. },
            ) => {
                if *remove == account.is_some()
                    || account.as_ref().is_some_and(|a| {
                        if mapping.provider.is_some() {
                            !a.is_cash()
                        } else {
                            !matches!(a.kind(), AccountKind::Income | AccountKind::Expenses)
                        }
                    })
                {
                    return Err("invalid_mapping".into());
                }
                mapping.account = account.clone();
            }
            (
                Patch::ImportRow {
                    category: new,
                    selected: choice,
                    ..
                },
                Self::Row {
                    kind,
                    category,
                    currency,
                    edit,
                    selected,
                    ..
                },
            ) => {
                if let Some(c) = new {
                    if c.kind()
                        != if *kind == Kind::Income {
                            AccountKind::Income
                        } else {
                            AccountKind::Expenses
                        }
                        || c.currency().code() != currency
                    {
                        return Err("invalid_category".into());
                    }
                    *category = c.clone();
                    *edit = Some(Correction {
                        kind: *kind,
                        category: c.clone(),
                        other: None,
                    });
                }
                if choice.is_some() {
                    *selected = *choice;
                }
            }
            _ => return Err("invalid_mapping".into()),
        }
        Ok(next)
    }
}

pub(super) fn apply(
    tx: &rusqlite::Transaction<'_>,
    updates: &[(Snapshot, Snapshot)],
) -> Result<(), String> {
    let stale = || {
        copy(
            "Statement or rules changed. Review again.",
            "账单或映射规则已变化，请重新核对。",
        )
    };
    let old = store::active(tx).map_err(|_| stale())?;
    if old.as_ref().is_some_and(|d| d.receipt_batch) {
        return Err(stale());
    }
    let mut next = old.clone();
    let mut rules = match &old {
        Some(d) => d.rules.clone(),
        None => repository::rules(tx).map_err(|_| stale())?,
    };
    let rows = old.as_ref().map(Draft::review).unwrap_or_default();
    let archived = repository::archived_accounts(tx).map_err(|_| stale())?;
    let mut accounts = repository::accounts(tx).map_err(|_| stale())?;
    accounts.retain(|a| !archived.contains(a));
    let mut checked = Vec::new();
    for (a, b) in updates {
        let (Snapshot::Import(a), Snapshot::Import(b)) = (a, b) else {
            continue;
        };
        match (a.as_ref(), b.as_ref()) {
            (State::Rule { draft, mapping: m }, State::Rule { mapping: new, .. }) => {
                if *draft != old.as_ref().map(Draft::source_key)
                    || mapping(&rules, m.provider.as_deref(), &m.name) != m.account
                    || new.account.as_ref().is_some_and(|a| !accounts.contains(a))
                {
                    return Err(stale());
                }
                match (&m.provider, &new.account) {
                    (Some(p), Some(account)) => {
                        rules
                            .methods
                            .entry(p.clone())
                            .or_default()
                            .insert(m.name.clone(), account.clone());
                    }
                    (Some(p), None) => {
                        rules.forget_method(p, &m.name);
                    }
                    (None, Some(account)) => rules.remember_payee(&m.name, account.clone()),
                    (None, None) => {
                        rules.payees.remove(&m.name);
                    }
                }
            }
            (State::Row { index, .. }, State::Row { edit, selected, .. }) => {
                let d = old.as_ref().ok_or_else(stale)?;
                if line(d, rows.get(*index).ok_or_else(stale)?, *index) != **a
                    || edit
                        .as_ref()
                        .is_some_and(|v| !accounts.contains(&v.category))
                {
                    return Err(stale());
                }
                let target = next.as_mut().ok_or_else(stale)?;
                if let Some(c) = edit {
                    target.corrections.insert(*index, c.clone());
                } else {
                    target.corrections.remove(index);
                }
                if let Some(v) = selected {
                    target.selected.insert(*index, *v);
                    if *v {
                        checked.push(*index);
                    }
                } else {
                    target.selected.remove(index);
                }
            }
            _ => return Err(stale()),
        }
    }
    if let (Some(old), Some(mut next)) = (old, next) {
        next.rules = rules;
        next.prune_pending_purposes();
        let reviewed = next.review();
        if checked.iter().any(|i| reviewed[*i].status != Status::New) {
            return Err(copy(
                "Review duplicate or incomplete rows in Import.",
                "请在导入页核对重复或信息不全的行。",
            ));
        }
        store::save_edit(tx, &old, &next).map_err(|_| stale())?;
    } else {
        repository::save_rules_in_transaction(tx, &rules).map_err(|_| stale())?;
    }
    Ok(())
}
