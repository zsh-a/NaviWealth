//! Portfolio intents carry decimal strings. The host supplies security/trade IDs,
//! freezes the actual observations, and replays the book inside the receipt transaction.
mod review;
mod storage;
pub(super) use storage::{apply, publish};

use super::*;
use crate::{features::finance::catalog as listings, infrastructure::database};
use navi_finance::{
    catalog::{self, SecurityBinding},
    currency::{self, Currency, FxRate},
    holdings::{self, Kind, Quote, Security, Trade, format_units, parse_units},
    research,
};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub side: Side,
    pub day: Day,
    pub time: String,
    pub cash: Option<Account>,
    pub quantity: Option<String>,
    pub price: Option<String>,
    pub amount: Option<String>,
    pub fee: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Opening,
    Buy,
    Sell,
    Dividend,
}
impl Side {
    fn kind(self) -> Kind {
        match self {
            Self::Opening => Kind::Opening,
            Self::Buy => Kind::Buy,
            Self::Sell => Kind::Sell,
            Self::Dividend => Kind::Dividend,
        }
    }
}
fn order_spec() -> Value {
    json!({"side":["opening","buy","sell","dividend"],"day":"YYYY-MM-DD","time":"HH:MM","cash":"full settlement account except opening","quantity":"decimal shares except dividend","price":"decimal per unit except dividend","amount":"dividend only, decimal money","fee":"optional decimal money"})
}

// Keep the accepted wire names and their discovery entries together.
macro_rules! portfolio_actions {
    ($($name:literal => $case:ident { $($field:ident: $ty:ty),* }, $label:literal, $spec:expr;)+) => {
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(tag = "name", content = "args", deny_unknown_fields)]
        pub enum Intent {
            $(#[serde(rename = $name)] $case { $($field: $ty),* },)+
        }

        pub(super) fn definitions() -> impl Iterator<Item = Value> {
            [$(json!({"name": $name, "label": $label, "args": $spec, "mode": "review"})),+].into_iter()
        }
    }
}

portfolio_actions! {
    "holding.add" => Create { name: String, currency: Currency, alias: Option<String> },
        "Create holding / 新建持仓",
        json!({"name":"unique name","currency":["CNY","HKD","USD"],"alias":"optional local name e.g. fund; use $fund in later security fields"});
    "holding.rename" => Rename { security: String, name: String },
        "Rename holding / 持仓改名",
        json!({"security":"id","name":"new name"});
    "holding.link" => Bind { security: String, market: String, symbol: String },
        "Bind listing / 绑定行情",
        json!({"security":"id","market":["cn_a","hk_stock","us_stock"],"symbol":"exact supported listing symbol"});
    "holding.unlink" => Unbind { security: String },
        "Unbind listing / 解除行情绑定",
        json!({"security":"id"});
    "journal.add" => WriteNote { security: String, day: Day, text: String },
        "Add investment note / 添加投资笔记",
        json!({"security":"id","day":"YYYY-MM-DD","text":"owner note"});
    "journal.update" => EditNote { security: String, id: String, text: String },
        "Edit investment note / 修改投资笔记",
        json!({"security":"id","id":"investment_notes.id","text":"replacement"});
    "journal.delete" => DeleteNote { security: String, id: String },
        "Remove investment note / 删除投资笔记",
        json!({"security":"id","id":"investment_notes.id"});
    "watch.set" => Watch { security: String, follow: bool },
        "Follow or unfollow / 添加或移除自选",
        json!({"security":"id","follow":"boolean"});
    "trade.add" => Add { security: String, order: Order },
        "Record buy, sell, opening or dividend / 记录买入卖出、期初持仓、分红",
        json!({"security":"id","order":order_spec()});
    "trade.update" => Update { id: String, order: Order },
        "Correct investment trade and fee / 修改投资交易和手续费",
        json!({"id":"trade id","order":order_spec()});
    "trade.delete" => Delete { id: String },
        "Delete investment trade / 删除投资交易",
        json!({"id":"trade id, no attachments"});
    "quote.set" => Mark { security: String, day: Day, price: String },
        "Manual price / 手动价格",
        json!({"security":"id","day":"YYYY-MM-DD","price":"decimal, up to 6 places"});
    "quote.remove" => Retract { security: String, day: Day },
        "Withdraw manual price / 撤回手动价格",
        json!({"security":"id","day":"YYYY-MM-DD"});
    "fx.set" => Rate { currency: Currency, day: Day, rate: String },
        "Manual FX / 手动汇率",
        json!({"currency":["USD","HKD"],"day":"YYYY-MM-DD","rate":"CNY per foreign unit, up to 6 places"});
    "account.check" => Check { account: Account, day: Day, actual: String },
        "Reconcile account balance / 校准余额",
        json!({"account":"full account","day":"YYYY-MM-DD","actual":"signed decimal balance; debt negative"});
    "account.set_opening" => Opening { account: Account, day: Day, actual: String },
        "Set opening balance / 设置期初余额",
        json!({"account":"full account","day":"before first posting","actual":"signed decimal; debt negative"});
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum State {
    Journal {
        security: Security,
        id: String,
        day: Day,
        price: Option<i64>,
        text: Option<String>,
    },
    Security {
        id: String,
        value: Option<Security>,
    },
    Trade {
        security: Security,
        id: String,
        value: Option<Trade>,
    },
    Price {
        security: Security,
        day: Day,
        value: Option<i64>,
    },
    Rate {
        currency: Currency,
        day: Day,
        value: Option<FxRate>,
    },
    Listing {
        security: Security,
        binding: Option<SecurityBinding>,
        marks: Vec<navi_finance::market::MarketQuote>,
    },
    Watch {
        security: Security,
        follow: bool,
    },
    Balance {
        account: Account,
        day: Day,
        book: i64,
        actual: Option<i64>,
        opening: bool,
        id: String,
    },
}
fn id() -> String {
    crate::features::assistant::new_id()
}
fn missing() -> String {
    copy(
        "The asset or observation changed. Review again.",
        "资产或报价已变化，请重新核对。",
    )
}
fn db<T>(f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
    database::with(f).ok_or("assistant_storage")?
}
fn listing(c: &rusqlite::Connection, s: &Security) -> Result<State, String> {
    Ok(State::Listing {
        security: s.clone(),
        binding: catalog::bindings(c)
            .map_err(|_| missing())?
            .into_iter()
            .find(|b| b.security == s.id),
        marks: navi_finance::market::load(c)
            .map_err(|_| missing())?
            .into_iter()
            .filter(|q| q.security == s.id)
            .collect(),
    })
}
fn units(text: &str) -> Result<i64, String> {
    parse_units(text).ok_or_else(|| "invalid_units".into())
}
impl Order {
    fn trade(&self, security: &Security, id: &str) -> Result<Trade, String> {
        let kind = self.side.kind();
        if (kind == Kind::Dividend) != self.amount.is_some()
            || (kind != Kind::Dividend) != self.quantity.is_some()
            || (kind != Kind::Dividend) != self.price.is_some()
            || (kind != Kind::Opening) != self.cash.is_some()
            || self
                .cash
                .as_ref()
                .is_some_and(|a| !a.is_cash() || a.currency() != security.currency())
        {
            return Err("invalid_trade".into());
        }
        let trade = Trade {
            id: id.into(),
            security: security.id.clone(),
            kind,
            at: self
                .day
                .0
                .to_datetime(self.time.parse().map_err(|_| "invalid_time")?),
            cash: self.cash.clone(),
            quantity: units(self.quantity.as_deref().unwrap_or("0"))?,
            price: units(self.price.as_deref().unwrap_or("0"))?,
            amount: money::parse(self.amount.as_deref().unwrap_or("0"), false)
                .ok_or("invalid_amount")?,
            fee: money::parse(self.fee.as_deref().unwrap_or("0"), false).ok_or("invalid_amount")?,
        };
        trade
            .kind
            .settlement(trade.quantity, trade.price, trade.amount, trade.fee)
            .map_err(|_| "invalid_trade")?;
        Ok(trade)
    }
}
#[derive(Default)]
pub(super) struct Context {
    aliases: BTreeMap<String, Security>,
}
impl Context {
    pub fn resolve(&mut self, item: &Value) -> Result<Change, String> {
        let mut intent: Intent =
            serde_json::from_value(item.clone()).map_err(|_| "invalid_action")?;
        if let Intent::Add { order, .. } | Intent::Update { order, .. } = &mut intent
            && order.side != Side::Opening
        {
            order.fee.get_or_insert_with(|| "0.00".into());
        }
        let book = finance::holdings_snapshot();
        let security = |key: &str| -> Result<Security, String> {
            if let Some(alias) = key.strip_prefix('$') {
                self.aliases.get(alias)
            } else {
                book.securities.iter().find(|s| s.id == key)
            }
            .cloned()
            .ok_or_else(|| "unknown_security".into())
        };
        let before = match &intent {
            Intent::Create {
                name,
                currency,
                alias,
            } => {
                let id = id();
                let sec = Security::new_in(&id, name, *currency).map_err(|_| "invalid_security")?;
                if book.find_by_name(name).is_some()
                    || self
                        .aliases
                        .values()
                        .any(|s| Security::name_key(&s.name) == Security::name_key(name))
                {
                    return Err("duplicate_security".into());
                }
                if let Some(key) = alias
                    && (key.is_empty()
                        || key.len() > 32
                        || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        || self.aliases.insert(key.clone(), sec).is_some())
                {
                    return Err("invalid_alias".into());
                }
                State::Security { id, value: None }
            }
            Intent::Rename { security: key, .. } => {
                let sec = security(key)?;
                State::Security {
                    id: sec.id.clone(),
                    value: Some(sec),
                }
            }
            Intent::Bind { security: key, .. } | Intent::Unbind { security: key } => {
                db(|c| listing(c, &security(key)?))?
            }
            Intent::WriteNote {
                security: key, day, ..
            } => {
                let sec = security(key)?;
                let price = book
                    .quotes
                    .iter()
                    .rev()
                    .find(|q| q.security == sec.id && q.day == day.0)
                    .map(|q| q.price);
                State::Journal {
                    security: sec,
                    id: id(),
                    day: *day,
                    price,
                    text: None,
                }
            }
            Intent::EditNote {
                security: key, id, ..
            }
            | Intent::DeleteNote { security: key, id } => {
                let sec = security(key)?;
                let note = db(|c| research::notes(c, &sec.id).map_err(|_| missing()))?
                    .into_iter()
                    .find(|n| n.id == *id)
                    .ok_or("unknown_note")?;
                State::Journal {
                    security: sec,
                    id: id.clone(),
                    day: note.day.parse().map_err(|_| "invalid_day")?,
                    price: note.price,
                    text: Some(note.body),
                }
            }
            Intent::Watch { security: key, .. } => {
                let sec = security(key)?;
                State::Watch {
                    follow: listings::watched().contains(&sec.id),
                    security: sec,
                }
            }
            Intent::Add { security: key, .. } => State::Trade {
                security: security(key)?,
                id: id(),
                value: None,
            },
            Intent::Update { id, .. } | Intent::Delete { id } => {
                let trade = book
                    .trades
                    .iter()
                    .find(|t| t.id == *id)
                    .ok_or("unknown_trade")?;
                if trade.kind.changes_shares() {
                    return Err("edit_share_adjustment_in_holding".into());
                }
                if matches!(intent, Intent::Delete { .. })
                    && !attachments::current("transaction", &format!("trade:{id}")).is_empty()
                {
                    return Err("trade_has_photos".into());
                }
                State::Trade {
                    security: security(&trade.security)?,
                    id: id.clone(),
                    value: Some(trade.clone()),
                }
            }
            Intent::Mark {
                security: key, day, ..
            }
            | Intent::Retract { security: key, day } => {
                let sec = security(key)?;
                let value = finance::manual_quotes_for(&sec.id)
                    .iter()
                    .find(|q| q.day == day.0)
                    .map(|q| q.price);
                State::Price {
                    security: sec,
                    day: *day,
                    value,
                }
            }
            Intent::Rate { currency, day, .. } => State::Rate {
                currency: *currency,
                day: *day,
                value: finance::rates_snapshot()
                    .iter()
                    .find(|r| r.currency == *currency && r.day == day.0)
                    .cloned(),
            },
            Intent::Opening { account, day, .. } | Intent::Check { account, day, .. } => {
                let book = journal::balance_on_checked(
                    finance::transactions_snapshot().iter(),
                    account,
                    day.0,
                )
                .map_err(|_| "invalid_balance")?;
                State::Balance {
                    account: account.clone(),
                    day: *day,
                    book,
                    opening: matches!(intent, Intent::Opening { .. }),
                    actual: None,
                    id: id(),
                }
            }
        };
        let after = intent.next(&before)?;
        if after == before {
            return Err("unchanged_record".into());
        }
        if after.day().is_some_and(|day| day > clock::today()) {
            return Err("future_date".into());
        }
        Ok(Change {
            before: Snapshot::Asset(Box::new(before)),
            patch: Patch::Asset {
                intent: Box::new(intent),
            },
        })
    }
}

impl Intent {
    // Generated ids are local to a preview. Deduplicate a retry only when
    // its user-visible source is still the one captured on that preview.
    pub(super) fn same_creation(&self, left: &State, right: &State) -> bool {
        match (self, left, right) {
            (
                Self::Create { .. },
                State::Security { value: None, .. },
                State::Security { value: None, .. },
            ) => true,
            (
                Self::Opening { .. } | Self::Check { .. },
                State::Balance { book: a, .. },
                State::Balance { book: b, .. },
            ) => a == b,
            (
                Self::Add { security, .. },
                State::Trade { security: a, .. },
                State::Trade { security: b, .. },
            ) => security.starts_with('$') || a == b,
            (
                Self::WriteNote { security, .. },
                State::Journal {
                    security: a,
                    price: x,
                    ..
                },
                State::Journal {
                    security: b,
                    price: y,
                    ..
                },
            ) => x == y && (security.starts_with('$') || a == b),
            (
                Self::Bind { security, .. }
                | Self::Mark { security, .. }
                | Self::Watch { security, .. },
                _,
                _,
            ) => security.starts_with('$'),
            _ => false,
        }
    }

    pub fn next(&self, before: &State) -> Result<State, String> {
        let mut next = before.clone();
        match (self, &mut next) {
            (
                Self::WriteNote { text: body, .. } | Self::EditNote { text: body, .. },
                State::Journal { text, .. },
            ) if text.is_none() == matches!(self, Self::WriteNote { .. }) => {
                let body = body.trim();
                if body.is_empty() || body.chars().count() > 2000 || body.contains('\0') {
                    return Err("invalid_note".into());
                }
                *text = Some(body.to_owned());
            }
            (Self::DeleteNote { id, .. }, State::Journal { id: old, text, .. }) if id == old => {
                *text = None
            }
            (Self::Create { name, currency, .. }, State::Security { id, value })
                if value.is_none() =>
            {
                *value =
                    Some(Security::new_in(id, name, *currency).map_err(|_| "invalid_security")?)
            }
            (Self::Rename { name, .. }, State::Security { id, value: Some(s) }) => {
                *s = Security::new_in(id, name, s.currency()).map_err(|_| "invalid_security")?
            }
            (
                Self::Bind { market, symbol, .. },
                State::Listing {
                    security,
                    binding,
                    marks,
                },
            ) => {
                let new = SecurityBinding {
                    security: security.id.clone(),
                    market: market.clone(),
                    symbol: symbol.clone(),
                    currency: security.currency().code().into(),
                };
                new.validate().map_err(|_| "invalid_listing")?;
                if binding.as_ref() == Some(&new) {
                    return Err("unchanged_record".into());
                }
                *binding = Some(new);
                marks.clear();
            }
            (Self::Unbind { .. }, State::Listing { binding, marks, .. }) => {
                *binding = None;
                marks.clear();
            }
            (Self::Watch { follow, .. }, State::Watch { follow: next, .. }) => *next = *follow,
            (
                Self::Add { order, .. },
                State::Trade {
                    security,
                    id,
                    value,
                },
            ) if value.is_none() => *value = Some(order.trade(security, id)?),
            (
                Self::Update { id, order },
                State::Trade {
                    security,
                    id: old,
                    value: Some(t),
                },
            ) if id == old => *t = order.trade(security, id)?,
            (Self::Delete { id }, State::Trade { id: old, value, .. }) if id == old => {
                *value = None
            }
            (Self::Mark { price, .. }, State::Price { value, .. }) => *value = Some(units(price)?),
            (Self::Retract { .. }, State::Price { value, .. }) => *value = None,
            (
                Self::Rate { rate, .. },
                State::Rate {
                    currency,
                    day,
                    value,
                },
            ) if *currency != Currency::CNY => {
                let rate = units(rate)?;
                if rate <= 0 {
                    return Err("invalid_rate".into());
                }
                *value = Some(FxRate {
                    currency: *currency,
                    day: day.0,
                    rate,
                    source: "manual".into(),
                });
            }
            (
                Self::Check { actual: amount, .. } | Self::Opening { actual: amount, .. },
                State::Balance {
                    account, actual, ..
                },
            ) if account.is_cash() => {
                *actual = Some(money::parse(amount, true).ok_or("invalid_amount")?);
            }
            _ => return Err("invalid_action".into()),
        }
        Ok(next)
    }
}

impl State {
    fn day(&self) -> Option<Day> {
        match self {
            Self::Trade { value: Some(t), .. } => Some(Day(t.at.date())),
            Self::Journal { day, .. }
            | Self::Balance { day, .. }
            | Self::Price { day, .. }
            | Self::Rate { day, .. } => Some(*day),
            _ => None,
        }
    }
    pub fn needs(&self) -> Option<&Security> {
        match self {
            Self::Journal { security, .. }
            | Self::Trade { security, .. }
            | Self::Price { security, .. }
            | Self::Listing { security, .. }
            | Self::Watch { security, .. } => Some(security),
            _ => None,
        }
    }
    pub fn uses(&self, a: &Account) -> bool {
        match self {
            Self::Trade { value: Some(t), .. } => t.cash.as_ref() == Some(a),
            Self::Balance { account, .. } => account == a,
            _ => false,
        }
    }
    pub fn irreversible(&self) -> bool {
        matches!(
            self,
            Self::Security { value: None, .. }
                | Self::Balance { .. }
                | Self::Rate { .. }
                | Self::Listing { .. }
                | Self::Watch { follow: true, .. }
        )
    }
    pub fn key(&self) -> String {
        match self {
            Self::Journal { id, .. } => format!("journal:{id}"),
            Self::Security { id, .. } => format!("security:{id}"),
            Self::Trade { id, .. } => format!("trade:{id}"),
            Self::Price { security, day, .. } => format!("price:{}:{day}", security.id),
            Self::Rate { currency, day, .. } => format!("fx:{currency}:{day}"),
            Self::Balance { account, .. } => format!("balance:{account}"),
            Self::Listing { security, .. } => format!("binding:{}", security.id),
            Self::Watch { security, .. } => format!("watch:{}", security.id),
        }
    }
}

/// Only a host-generated identity can bind a later row to a new holding.
/// Editing the proposed name must not redirect the order to an existing one.
pub(super) fn refresh_references(rows: &mut [Change]) -> Result<(), String> {
    let mut created = BTreeMap::new();
    for row in rows {
        if let Snapshot::Asset(state) = &mut row.before {
            match state.as_mut() {
                State::Security { value: None, .. } => {
                    if let (_, Snapshot::Asset(next)) = row.pair()?
                        && let State::Security {
                            value: Some(sec), ..
                        } = *next
                    {
                        created.insert(sec.id.clone(), sec);
                    }
                }
                State::Journal { security, .. }
                | State::Trade { security, .. }
                | State::Price { security, .. }
                | State::Listing { security, .. }
                | State::Watch { security, .. } => {
                    if let Some(updated) = created.get(&security.id) {
                        security.clone_from(updated);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}
