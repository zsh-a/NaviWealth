//! Saved-record patches describe intent, never replacement database rows.
//! Derive the after-image from the exact before-image for review, commit and undo.
use super::*;
use crate::features::{
    health::meal_labels::{meal_title, slot_name},
    records::record_labels::category_label,
};
use jiff::civil::Time;
use navi_finance::journal::Posting;
use navi_health::{
    meal::{Meal, MealSlot, Occurrence},
    weight::records::Weight,
};

fn corrected(
    day: &Option<String>,
    time: &Option<String>,
    current: Day,
) -> Result<(Day, Option<Time>), String> {
    let day = day
        .as_deref()
        .map(|s| s.parse::<Day>().map_err(|_| "invalid_day"))
        .transpose()?
        .unwrap_or(current);
    let time = time
        .as_deref()
        .map(|s| crate::features::capture::model::parse_time(s).ok_or("invalid_time"))
        .transpose()?;
    Ok((day, time))
}

fn when(day: Day, time: Option<Time>) -> String {
    time.map_or_else(
        || day.to_string(),
        |t| format!("{day} {:02}:{:02}", t.hour(), t.minute()),
    )
}

fn meal_date(m: &Meal) -> String {
    when(
        m.day,
        m.occurrence.time(|| clock::zoned(m.logged_at_ms).time()),
    )
}
fn weight_label(w: &Weight) -> String {
    format!(
        "{} · {:.1} kg",
        when(
            w.day,
            w.occurrence.time(|| clock::zoned(w.logged_at_ms).time())
        ),
        w.kg
    )
}
fn transaction_date(t: &Transaction) -> String {
    when(Day(t.at.date()), (!t.time_unknown).then(|| t.at.time()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Portion {
    pub index: usize,
    pub name: String,
    pub grams: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub category: Account,
    pub amount: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Patch {
    LogTracker(trackers::Log),
    RemoveRecord {
        target: removals::Target,
    },
    Mapping {
        scope: String,
        name: String,
        provider: Option<String>,
        account: Option<Account>,
        #[serde(default)]
        remove: bool,
    },
    ImportRow {
        scope: String,
        row: usize,
        category: Option<Account>,
        selected: Option<bool>,
    },
    Asset {
        intent: Box<assets::Intent>,
    },
    LogFavorite {
        id: String,
        day: Day,
        slot: MealSlot,
    },
    Archive {
        account: Account,
        archived: bool,
    },
    Purpose {
        account: Account,
        purpose: AccountPurpose,
    },
    SaveFavorite {
        meal_id: String,
        title: Option<String>,
    },
    RenameFavorite {
        id: String,
        title: String,
    },
    RemoveFavorite {
        id: String,
    },
    CreateAccount {
        account: Account,
        purpose: AccountPurpose,
    },
    Transfer {
        from: Account,
        to: Account,
        day: Day,
        amount: String,
    },
    Delete {
        id: String,
    },
    Setting {
        key: Setting,
        value: String,
    },
    Reminder {
        after: Box<Option<reminders::Reminder>>,
    },
    Transaction {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        day: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<Account>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        other_account: Option<Account>,
        payee: Option<String>,
        note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        category: Option<Account>,
        parts: Option<Vec<Part>>,
    },
    Meal {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        day: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<String>,
        title: Option<String>,
        slot: Option<MealSlot>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        portions: Vec<Portion>,
    },
    Weight {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kg: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        day: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<String>,
    },
    Note {
        day: Day,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Snapshot {
    Tracker(Box<navi_extensions::StoredEvent>),
    Tracked(Box<navi_extensions::StoredEvent>),
    Original(Box<removals::Original>),
    Removed,
    Import(Box<imports::State>),
    Asset(Box<assets::State>),
    LogSource {
        favorite: Box<Favorite>,
        meal_id: String,
        food_ids: Vec<u64>,
        at: i64,
    },
    Logged(Box<Favorite>, Box<Meal>),
    Archive(Box<Archive>),
    Purpose(Account, Option<AccountPurpose>),
    FavoriteSource {
        meal: Box<Meal>,
        id: String,
        at: i64,
    },
    Favorite(Box<Favorite>),
    RemovedFavorite(String),
    NewAccount(Account),
    Account(Account, AccountPurpose),
    Absent(String),
    Setting {
        key: Setting,
        value: String,
    },
    Reminder(Box<Option<reminders::Reminder>>),
    Transaction(Transaction),
    Meal(Meal),
    Weight(Weight),
    Note {
        day: Day,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub(super) before: Snapshot,
    pub patch: Patch,
}

fn line(text: &str, max: usize, optional: bool) -> bool {
    (optional || !text.trim().is_empty())
        && text.chars().count() <= max
        && !text.chars().any(char::is_control)
}

fn reminder_label(row: &Option<reminders::Reminder>) -> String {
    let Some(row) = row else {
        return copy("No reminder", "无提醒");
    };
    let state = match row.state {
        reminders::State::On => copy("On", "已启用"),
        reminders::State::Paused => row.resume_on.map_or_else(
            || copy("Paused", "已暂停"),
            |date| format!("{} {date}", copy("Resume on", "恢复日期")),
        ),
        reminders::State::Done => copy("Done", "已完成"),
    };
    format!("{} · {state}\n{}", row.rule.heading(), row.rule.sentence())
}
impl Patch {
    pub(crate) fn is_record(&self) -> bool {
        matches!(
            self,
            Self::Transaction { .. } | Self::Meal { .. } | Self::Weight { .. } | Self::Note { .. }
        )
    }
    pub(super) fn resolve(self) -> Result<Change, String> {
        let before = match &self {
            Self::LogTracker(log) => Snapshot::Tracker(Box::new(log.prepare()?)),
            Self::RemoveRecord { target } => Snapshot::Original(Box::new(target.resolve()?)),
            Self::Mapping { .. } | Self::ImportRow { .. } => {
                Snapshot::Import(Box::new(imports::snapshot(&self)?))
            }
            Self::Asset { .. } => return Err("invalid_action".into()),
            Self::LogFavorite { id, .. } => {
                let favorite = favorites::get(id).ok_or("favorite_missing")?;
                let food_ids = favorite
                    .foods
                    .iter()
                    .map(|_| meals::new_food_id())
                    .collect();
                Snapshot::LogSource {
                    favorite: Box::new(favorite),
                    meal_id: meals::new_meal_id(),
                    food_ids,
                    at: clock::now_ms(),
                }
            }
            Self::Archive { account, .. } => Snapshot::Archive(Box::new(
                crate::infrastructure::database::with(|c| Archive::read(c, account))
                    .ok_or("assistant_storage")??,
            )),
            Self::Purpose { account, .. } => {
                if !finance::accounts_snapshot().contains(account) {
                    return Err("account_missing".into());
                }
                Snapshot::Purpose(account.clone(), finance::account_purpose(account))
            }
            Self::SaveFavorite { meal_id, .. } => {
                if favorites::of_meal(meal_id).is_some() {
                    return Err("already_favorite".into());
                }
                let meal = meals::get(meal_id).ok_or("meal_missing")?;
                Snapshot::FavoriteSource {
                    meal: Box::new(meal),
                    id: format!("f{}", meals::new_meal_id()),
                    at: clock::now_ms(),
                }
            }
            Self::RenameFavorite { id, .. } | Self::RemoveFavorite { id } => {
                if matches!(self, Self::RemoveFavorite { .. })
                    && !attachments::current("favorite", id).is_empty()
                {
                    return Err("use_health_favorites_for_photos".into());
                }
                Snapshot::Favorite(Box::new(favorites::get(id).ok_or("favorite_missing")?))
            }
            Self::CreateAccount { account, .. } => Snapshot::NewAccount(account.clone()),
            Self::Transfer { .. } => Snapshot::Absent(crate::features::assistant::new_id()),
            Self::Setting { key, .. } => Snapshot::Setting {
                key: *key,
                value: key.current(),
            },
            Self::Reminder { .. } => return Err("missing_reminder_snapshot".into()),
            Self::Delete { id } | Self::Transaction { id, .. } => Snapshot::Transaction(
                finance::transactions_snapshot()
                    .iter()
                    .find(|t| t.id == *id)
                    .cloned()
                    .ok_or("record_missing")?,
            ),
            Self::Meal { id, .. } => Snapshot::Meal(meals::get(id).ok_or("record_missing")?),
            Self::Weight { id, .. } => Snapshot::Weight(
                weights::on(id.parse().map_err(|_| "invalid_day")?).ok_or("record_missing")?,
            ),
            Self::Note { day, .. } => Snapshot::Note {
                day: *day,
                text: notes::between(*day, *day).pop().ok_or("record_missing")?.1,
            },
        };
        Ok(Change {
            before,
            patch: self,
        })
    }

    fn update(&self, before: &Snapshot) -> Result<Snapshot, String> {
        let next = match (self, before) {
            (Self::LogTracker(log), Snapshot::Tracker(old)) => {
                Snapshot::Tracked(Box::new(log.reviewed(old)?))
            }
            (Self::RemoveRecord { target }, Snapshot::Original(old)) if *target == old.target() => {
                Snapshot::Removed
            }
            (_, Snapshot::Import(old)) => Snapshot::Import(Box::new(old.next(self)?)),
            (Self::Asset { intent }, Snapshot::Asset(old)) => {
                Snapshot::Asset(Box::new(intent.next(old)?))
            }
            (
                Self::LogFavorite { id, day, slot },
                Snapshot::LogSource {
                    favorite,
                    meal_id,
                    food_ids,
                    at,
                },
            ) if *id == favorite.id
                && favorite.is_valid()
                && !meal_id.is_empty()
                && *at >= 0
                && food_ids.len() == favorite.foods.len() =>
            {
                let mut ids = food_ids.iter().copied();
                let mut meal = favorite.to_meal(meal_id.clone(), *day, *slot, *at, || {
                    ids.next().expect("one ID per food")
                });
                meal.occurrence = Occurrence::Unknown;
                let mut next = favorite.clone();
                next.used_at_ms = *at;
                Snapshot::Logged(next, Box::new(meal))
            }
            (Self::Archive { account, archived }, Snapshot::Archive(old))
                if account == &old.account && account.is_cash() && old.archived != *archived =>
            {
                Snapshot::Archive(Box::new(old.target(*archived)))
            }
            (Self::Purpose { account, purpose }, Snapshot::Purpose(a, _))
                if a == account && a.is_cash() && purpose.kind() == a.kind() =>
            {
                Snapshot::Purpose(a.clone(), Some(*purpose))
            }
            (Self::SaveFavorite { meal_id, title }, Snapshot::FavoriteSource { meal, id, at })
                if meal_id == &meal.id
                    && *at >= 0
                    && title.as_ref().is_none_or(|v| line(v, 80, false)) =>
            {
                let mut favorite = Favorite::from_meal(meal, id.clone(), *at);
                if title.is_some() {
                    favorite.title = title.clone();
                }
                if !favorite.is_valid() {
                    return Err("invalid_favorite".into());
                }
                Snapshot::Favorite(Box::new(favorite))
            }
            (Self::RenameFavorite { id, title }, Snapshot::Favorite(old))
                if id == &old.id && old.is_valid() && line(title, 80, false) =>
            {
                let mut next = old.clone();
                next.title = Some(title.clone());
                Snapshot::Favorite(next)
            }
            (Self::RemoveFavorite { id }, Snapshot::Favorite(old))
                if id == &old.id && old.is_valid() =>
            {
                Snapshot::RemovedFavorite(id.clone())
            }
            (Self::CreateAccount { account, purpose }, Snapshot::NewAccount(name))
                if name == account && account.is_cash() && purpose.kind() == account.kind() =>
            {
                Snapshot::Account(account.clone(), *purpose)
            }
            (
                Self::Transfer {
                    from,
                    to,
                    day,
                    amount,
                },
                Snapshot::Absent(id),
            ) if !id.is_empty() && from.is_cash() && to.is_cash() && from != to => {
                let entry = journal::Entry {
                    id: id.clone(),
                    at: day.0.at(12, 0, 0, 0),
                    payee: String::new(),
                    note: String::new(),
                    source: Source::Manual,
                };
                let mut transfer = journal::transfer(
                    entry,
                    from,
                    to,
                    money::parse(amount, false)
                        .filter(|n| *n > 0)
                        .ok_or("invalid_amount")?,
                )
                .map_err(|_| "invalid_payment")?;
                transfer.time_unknown = true;
                Snapshot::Transaction(transfer)
            }
            (Self::Delete { id }, Snapshot::Transaction(t))
                if *id == t.id
                    && matches!(t.source, Source::Manual)
                    && t.own_postings().next().is_some()
                    && t.postings.iter().all(|p| {
                        p.account.is_cash()
                            || matches!(
                                p.account.kind(),
                                AccountKind::Expenses | AccountKind::Income
                            )
                    }) =>
            {
                Snapshot::Absent(id.clone())
            }
            (Self::Setting { key, value }, Snapshot::Setting { key: k, value: old })
                if key == k && key.canonical(old)? == *old =>
            {
                Snapshot::Setting {
                    key: *key,
                    value: key.canonical(value)?,
                }
            }
            (Self::Reminder { after }, Snapshot::Reminder(old))
                if old
                    .iter()
                    .chain(after.iter())
                    .all(reminders::Reminder::valid)
                    && old
                        .iter()
                        .zip(after.iter())
                        .all(|(a, b)| a.id == b.id && !a.same(b)) =>
            {
                Snapshot::Reminder(after.clone())
            }
            (
                Self::Transaction {
                    id,
                    day,
                    time,
                    amount,
                    account,
                    other_account,
                    payee,
                    note,
                    category,
                    parts,
                },
                Snapshot::Transaction(t),
            ) if id == &t.id
                && t.validate().is_ok()
                && t.own_postings().next().is_some()
                && !matches!(t.source, Source::Investment { .. } | Source::BalanceCheck)
                && !t.postings.iter().any(|p| p.account.is_holding())
                && payee.as_ref().is_none_or(|v| line(v, 200, false))
                && note.as_ref().is_none_or(|v| line(v, 500, true)) =>
            {
                let mut changed =
                    if amount.is_some() || account.is_some() || other_account.is_some() {
                        if parts.is_some() {
                            return Err("invalid_allocation".into());
                        }
                        let value = amount
                            .as_deref()
                            .map(|v| {
                                money::parse(v, false)
                                    .filter(|n| *n > 0)
                                    .ok_or("invalid_amount")
                            })
                            .transpose()?;
                        t.correct_payment(value, account.as_ref(), other_account.as_ref())
                            .map_err(|_| "invalid_payment")?
                    } else {
                        t.clone()
                    };
                if let Some(category) = category {
                    let old = expense(t).ok_or("invalid_category")?;
                    if parts.is_some()
                        || category.kind() != AccountKind::Expenses
                        || category.currency() != old.currency()
                    {
                        return Err("invalid_category".into());
                    }
                    if old != category {
                        changed.category_corrected = true;
                        for posting in &mut changed.postings {
                            if posting.account == *old {
                                posting.account = category.clone();
                            }
                        }
                    }
                }
                if let Some(parts) = parts {
                    if !(1..=10).contains(&parts.len()) {
                        return Err("invalid_allocation".into());
                    }
                    let postings = parts
                        .iter()
                        .map(|part| {
                            Ok(Posting {
                                account: part.category.clone(),
                                amount: money::parse(&part.amount, false)
                                    .ok_or("invalid_allocation")?,
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    let allocated = t
                        .allocate_expense(postings)
                        .map_err(|_| "invalid_allocation")?;
                    if allocated.postings.len() != t.postings.len()
                        || allocated.postings.iter().any(|p| !t.postings.contains(p))
                    {
                        changed = allocated;
                    }
                }
                if let Some(v) = payee {
                    changed.payee = v.trim().to_owned();
                }
                if let Some(v) = note {
                    changed.note = v.trim().to_owned();
                }
                let (day, time) = corrected(day, time, Day(t.at.date()))?;
                changed.at = day.0.to_datetime(time.unwrap_or(t.at.time()));
                if time.is_some() {
                    changed.time_unknown = false;
                }
                if changed.at != t.at && !t.time_unknown {
                    changed.original_at.get_or_insert(t.at);
                }
                Snapshot::Transaction(changed)
            }
            (
                Self::Meal {
                    id,
                    title,
                    slot,
                    portions,
                    day,
                    time,
                },
                Snapshot::Meal(m),
            ) if id == &m.id
                && m.is_valid()
                && title.as_ref().is_none_or(|v| line(v, 200, false)) =>
            {
                let mut changed = m.clone();
                for (i, portion) in portions.iter().enumerate() {
                    let food = portion
                        .index
                        .checked_sub(1)
                        .and_then(|index| changed.foods.get_mut(index))
                        .filter(|food| {
                            food.name == portion.name
                                && !portions[..i].iter().any(|p| p.index == portion.index)
                        })
                        .ok_or("invalid_portion")?;
                    let grams = portion
                        .grams
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| navi_health::nutrition::valid_grams(*v))
                        .ok_or("invalid_portion")?;
                    if food.grams != grams {
                        food.grams = grams;
                        food.confidence = None;
                    }
                }
                if let Some(v) = title {
                    changed.title = Some(v.trim().to_owned());
                }
                if let Some(v) = slot {
                    changed.slot = *v;
                }
                let (day, time) = corrected(day, time, m.day)?;
                changed.day = day;
                if let Some(t) = time {
                    changed.occurrence = Occurrence::At(t);
                }
                Snapshot::Meal(changed)
            }
            (Self::Weight { id, day, time, kg }, Snapshot::Weight(w))
                if id == &w.day.to_string() && navi_health::weight::records::valid_kg(w.kg) =>
            {
                let (day, time) = corrected(day, time, w.day)?;
                let kg = if let Some(value) = kg {
                    use navi_health::weight::records::{rounded, valid_kg};
                    value
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| valid_kg(*v) && rounded(*v) == *v)
                        .ok_or("invalid_weight")?
                } else {
                    w.kg
                };
                Snapshot::Weight(Weight {
                    day,
                    kg,
                    occurrence: time.map(Occurrence::At).unwrap_or(w.occurrence),
                    ..*w
                })
            }
            (
                Self::Note { day, text },
                Snapshot::Note {
                    day: old,
                    text: previous,
                },
            ) if day == old && notes::valid(previous) && notes::valid(text) => Snapshot::Note {
                day: *day,
                text: text.trim().to_owned(),
            },
            _ => return Err("invalid_record_change".into()),
        };
        if &next == before {
            return Err("unchanged_record".into());
        }
        Ok(next)
    }
}

fn purpose_name(p: Option<AccountPurpose>) -> String {
    p.map_or_else(
        || copy("Unclassified", "未分类"),
        |p| crate::features::records::record_labels::purpose_label(p).into(),
    )
}

impl Change {
    // Generated IDs differ even for identical creates. Compare the actual
    // request as well, including any edits made during review.
    pub(super) fn duplicates_create(&self, other: &Self) -> bool {
        match (&self.before, &other.before, &self.patch, &other.patch) {
            (Snapshot::Tracker(x), Snapshot::Tracker(y), a, b) => {
                a == b && x.kind == y.kind && x.day == y.day
            }
            (
                Snapshot::FavoriteSource { meal: x, .. },
                Snapshot::FavoriteSource { meal: y, .. },
                a,
                b,
            ) => x == y && a == b,
            (
                Snapshot::LogSource { favorite: x, .. },
                Snapshot::LogSource { favorite: y, .. },
                a,
                b,
            ) => x == y && a == b,
            (
                Snapshot::Asset(left),
                Snapshot::Asset(right),
                Patch::Asset { intent: a },
                Patch::Asset { intent: b },
            ) => a == b && a.same_creation(left, right),
            (Snapshot::Absent(_), Snapshot::Absent(_), a, b) => a == b,
            (
                Snapshot::Reminder(x),
                Snapshot::Reminder(y),
                Patch::Reminder { after: a },
                Patch::Reminder { after: b },
            ) if x.is_none() && y.is_none() => {
                a.iter().zip(b.iter()).any(|(a, b)| a.rule == b.rule)
            }
            _ => false,
        }
    }

    pub fn original_label(&self) -> String {
        match &self.before {
            Snapshot::Tracker(event) | Snapshot::Tracked(event) => trackers::label(event, false),
            Snapshot::Original(old) => old.label(false),
            Snapshot::Removed => String::new(),
            Snapshot::Import(old) => {
                let mut label = old.label();
                match &self.patch {
                    Patch::Mapping { remove: true, .. } => {
                        label.push_str(&copy(" → Remove rule", " → 移除规则"))
                    }
                    Patch::ImportRow {
                        selected: Some(s), ..
                    } => label.push_str(&if *s {
                        copy(" → Include", " → 勾选")
                    } else {
                        copy(" → Exclude", " → 跳过")
                    }),
                    _ => {}
                }
                label
            }
            Snapshot::Asset(old) => match &self.patch {
                Patch::Asset { intent } => intent.heading(old),
                _ => String::new(),
            },
            Snapshot::LogSource { favorite, .. } => {
                let day = match &self.patch {
                    Patch::LogFavorite { day, .. } => day.to_string(),
                    _ => String::new(),
                };
                let foods = favorite
                    .foods
                    .iter()
                    .map(|f| format!("{} · {} g", f.name, f.grams))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "{} · {day} · {}\n{foods}",
                    copy("Log favorite", "记录常用餐"),
                    favorite.name()
                )
            }
            Snapshot::Logged(..) => String::new(),
            Snapshot::Archive(old) => old.label(!old.archived),
            Snapshot::Purpose(account, purpose) => {
                format!("{account} · {}", purpose_name(*purpose))
            }
            Snapshot::FavoriteSource { meal, .. } => format!(
                "{} · {} · {}",
                copy("Save favorite", "收藏常用餐"),
                meal_date(meal),
                meal_title(meal)
            ),
            Snapshot::Favorite(f) => format!(
                "{} · {}",
                if matches!(self.patch, Patch::RemoveFavorite { .. }) {
                    copy("Remove favorite", "取消收藏")
                } else {
                    copy("Rename favorite", "常用餐改名")
                },
                f.name()
            ),
            Snapshot::RemovedFavorite(_) => String::new(),
            Snapshot::NewAccount(account) => {
                format!("{} · {account}", copy("Create account", "创建账户"))
            }
            Snapshot::Account(..) => String::new(),
            Snapshot::Absent(_) => match &self.patch {
                Patch::Transfer { from, to, day, .. } => format!(
                    "{} · {day}\n{from} → {to}",
                    copy("Record transfer", "记录转账")
                ),
                _ => String::new(),
            },
            Snapshot::Transaction(t) if matches!(self.patch, Patch::Delete { .. }) => {
                delete_label(t)
            }
            Snapshot::Setting { key, value } => format!("{} · {}", key.title(), key.display(value)),
            Snapshot::Reminder(row) => match &self.patch {
                Patch::Reminder { after } if after.is_none() => format!(
                    "{} · {}",
                    copy("Remove reminder", "删除提醒"),
                    reminder_label(row)
                ),
                Patch::Reminder { after } => {
                    format!("{} → {}", reminder_label(row), reminder_label(after))
                }
                _ => String::new(),
            },
            Snapshot::Transaction(t) => {
                let mut label = transaction_label(t);
                if let Patch::Transaction {
                    parts,
                    account,
                    other_account,
                    amount,
                    note,
                    category,
                    ..
                } = &self.patch
                {
                    if account.is_some() || other_account.is_some() || amount.is_some() {
                        label.push_str(&format!("\n{}", payment_label(t)));
                    }
                    if note.is_some() && !t.note.is_empty() {
                        label.push_str(&format!("\n{}", t.note));
                    }
                    if parts.is_some() || category.is_some() {
                        label.push_str(&format!("\n{}", distribution(t)));
                    }
                }
                label
            }
            Snapshot::Meal(m) => {
                let mut label = format!(
                    "{} · {} · {}",
                    meal_date(m),
                    slot_name(crate::i18n::s(), m.slot),
                    meal_title(m)
                );
                if let Patch::Meal { portions, .. } = &self.patch {
                    for p in portions {
                        if let Some(food) = m.foods.get(p.index.saturating_sub(1)) {
                            label.push_str(&format!("\n{} · {} g", food.name, food.grams));
                        }
                    }
                }
                label
            }
            Snapshot::Weight(w) => weight_label(w),
            Snapshot::Note { day, text } => format!("{day} · {text}"),
        }
    }

    pub fn key(&self) -> String {
        match &self.before {
            Snapshot::Tracker(event) | Snapshot::Tracked(event) => format!("event:{}", event.id),
            Snapshot::Original(old) => old.key(),
            Snapshot::Removed => String::new(),
            Snapshot::Import(old) => old.key(),
            Snapshot::Asset(old) => old.key(),
            Snapshot::Archive(old) => format!("archive:{}", old.account),
            Snapshot::Purpose(account, _) => format!("purpose:{account}"),
            Snapshot::FavoriteSource { meal, .. } => format!("meal:{}", meal.id),
            Snapshot::LogSource { favorite: f, .. }
            | Snapshot::Logged(f, _)
            | Snapshot::Favorite(f) => format!("favorite:{}", f.id),
            Snapshot::RemovedFavorite(id) => format!("favorite:{id}"),
            Snapshot::NewAccount(account) | Snapshot::Account(account, _) => {
                format!("account:{account}")
            }
            Snapshot::Absent(id) => format!("transaction:{id}"),
            Snapshot::Setting { key, .. } => format!("setting:{key:?}"),
            Snapshot::Reminder(row) => format!(
                "reminder:{}",
                row.as_ref()
                    .as_ref()
                    .or_else(|| match &self.patch {
                        Patch::Reminder { after } => after.as_ref().as_ref(),
                        _ => None,
                    })
                    .map_or("", |r| r.id.as_str())
            ),
            Snapshot::Transaction(t) => format!("transaction:{}", t.id),
            Snapshot::Meal(m) => format!("meal:{}", m.id),
            Snapshot::Weight(w) => format!("weight:{}", w.day),
            Snapshot::Note { day, .. } => format!("note:{day}"),
        }
    }

    pub(crate) fn pair(&self) -> Result<(Snapshot, Snapshot), String> {
        Ok((self.before.clone(), self.patch.update(&self.before)?))
    }
}

fn delete_label(t: &Transaction) -> String {
    format!(
        "{} · {}\n{}\n{}",
        copy("Delete transaction", "删除交易"),
        transaction_label(t),
        payment_label(t),
        t.note
    )
}
fn transaction_label(entry: &Transaction) -> String {
    let Some(payment) = entry.own_postings().next() else {
        return String::new();
    };
    let title = if entry.payee.trim().is_empty() {
        payment.account.name()
    } else {
        &entry.payee
    };
    let amount = crate::i18n::money_format::format(payment.amount, payment.account.currency());
    format!("{} · {title} · {amount}", transaction_date(entry))
}

fn payment_label(t: &Transaction) -> String {
    t.own_postings()
        .map(|p| format!("{} {}", p.account, money::format(p.amount)))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn distribution(t: &Transaction) -> String {
    t.postings
        .iter()
        .filter(|p| p.account.kind() == AccountKind::Expenses)
        .map(|p| {
            format!(
                "{} {}",
                category_label(&p.account),
                crate::i18n::money_format::format(p.amount, p.account.currency())
            )
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

impl Edit {
    pub fn label(&self, row: &Change) -> String {
        let Ok((mut before, mut after)) = row.pair() else {
            return String::new();
        };
        if matches!(self.receipt, EditState::Undone { .. }) {
            std::mem::swap(&mut before, &mut after);
        }
        match (before, after) {
            (_, Snapshot::Tracked(event)) => trackers::label(&event, true),
            (Snapshot::Tracked(event), _) => format!(
                "{} · {}",
                copy("Removed", "已移除"),
                trackers::label(&event, true)
            ),
            (Snapshot::Original(old), Snapshot::Removed) => old.label(false),
            (Snapshot::Removed, Snapshot::Original(old)) => old.label(true),
            (Snapshot::Import(a), Snapshot::Import(b)) => format!("{} → {}", a.label(), b.label()),
            (Snapshot::Asset(a), Snapshot::Asset(b)) => a.change_label(&b),
            (Snapshot::Archive(old), Snapshot::Archive(next)) => old.label(next.archived),
            (Snapshot::Purpose(a, old), Snapshot::Purpose(_, new)) => {
                format!("{a} · {} → {}", purpose_name(old), purpose_name(new))
            }
            (_, Snapshot::Logged(f, m)) => format!(
                "{} · {} · {}",
                m.day,
                slot_name(crate::i18n::s(), m.slot),
                f.name()
            ),
            (Snapshot::Logged(f, m), _) => format!(
                "{} · {} · {}",
                copy("Meal removed", "已移除饮食记录"),
                m.day,
                f.name()
            ),
            (Snapshot::Favorite(a), Snapshot::Favorite(b)) => {
                format!("{} → {}", a.name(), b.name())
            }
            (_, Snapshot::Favorite(f)) => {
                format!("{} · {}", copy("Saved favorite", "已收藏常用餐"), f.name())
            }
            (Snapshot::Favorite(f), _) => {
                format!("{} · {}", copy("Removed favorite", "已取消收藏"), f.name())
            }
            (Snapshot::NewAccount(_), Snapshot::Account(account, purpose)) => format!(
                "{account} · {}",
                crate::features::records::record_labels::purpose_label(purpose)
            ),
            (Snapshot::Transaction(t), Snapshot::Absent(_)) => delete_label(&t),
            (Snapshot::Absent(_), Snapshot::Transaction(t)) => {
                format!("{}\n{}", transaction_label(&t), payment_label(&t))
            }
            (Snapshot::Setting { key, value: a }, Snapshot::Setting { value: b, .. }) => format!(
                "{} · {} → {}",
                key.title(),
                key.display(&a),
                key.display(&b)
            ),
            (Snapshot::Reminder(a), Snapshot::Reminder(b)) => {
                format!("{} → {}", reminder_label(&a), reminder_label(&b))
            }
            (Snapshot::Transaction(a), Snapshot::Transaction(b)) => {
                let mut lines = vec![transaction_label(&a)];
                if a.at != b.at || a.time_unknown != b.time_unknown {
                    lines.push(format!("→ {}", transaction_date(&b)));
                }
                if a.payee != b.payee {
                    lines.push(format!("{} → {}", blank(&a.payee), blank(&b.payee)));
                }
                if a.note != b.note {
                    lines.push(format!("{} → {}", blank(&a.note), blank(&b.note)));
                }
                if a.own_postings().ne(b.own_postings()) {
                    lines.push(format!("{} → {}", payment_label(&a), payment_label(&b)));
                }
                if distribution(&a) != distribution(&b) {
                    lines.push(format!("{} → {}", distribution(&a), distribution(&b)));
                }
                lines.join("\n")
            }
            (Snapshot::Meal(a), Snapshot::Meal(b)) => {
                let s = crate::i18n::s();
                let mut label = format!(
                    "{} · {} · {}\n→ {} · {} · {}",
                    meal_date(&a),
                    slot_name(s, a.slot),
                    meal_title(&a),
                    meal_date(&b),
                    slot_name(s, b.slot),
                    meal_title(&b)
                );
                for (old, new) in a.foods.iter().zip(&b.foods) {
                    if old.grams != new.grams {
                        label.push_str(&format!(
                            "\n{} · {} g → {} g",
                            old.name, old.grams, new.grams
                        ));
                    }
                }
                label
            }
            (Snapshot::Weight(a), Snapshot::Weight(b)) => {
                format!("{}\n→ {}", weight_label(&a), weight_label(&b))
            }
            (Snapshot::Note { day, text: a }, Snapshot::Note { text: b, .. }) => {
                format!("{day} · {a}\n→ {b}")
            }
            _ => String::new(),
        }
    }
}

fn blank(text: &str) -> &str {
    if text.is_empty() { "—" } else { text }
}
