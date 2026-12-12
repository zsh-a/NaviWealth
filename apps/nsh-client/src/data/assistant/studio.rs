//! Small, serializable workspaces share the conversation's transaction and
//! backup. Only the owner can advance a saved plan or commit a change set.
use super::*;
use crate::data::{
    assistant_analysis::{Span, Spans},
    finance, meals, wearable,
};
use crate::nav::Tab;
use navi_extensions::{Query, ReviewPeriod};
use navi_finance::{
    account::{Account, AccountKind},
    currency::Currency,
    journal::Transaction,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod changes;
pub use changes::{Edit, apply, duplicate, propose_edit};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    pub label: String,
    pub source: String,
    pub current: Option<Span>,
    pub previous: Option<Span>,
    pub currency: Option<Currency>,
    pub selection: String,
}
#[derive(Clone, Default, PartialEq)]
struct Views {
    records: Option<Lens>,
    assets: Option<Lens>,
    review: Option<Lens>,
}

impl Lens {
    pub fn object(source: &str, label: String, selection: String) -> Self {
        Self {
            label,
            source: source.into(),
            selection,
            current: None,
            previous: None,
            currency: None,
        }
    }
    pub fn valid(&self) -> bool {
        !self.label.trim().is_empty()
            && self.label.len() <= 1024
            && self.selection.len() <= 2048
            && self.source.len() <= 64
            && [self.current, self.previous]
                .iter()
                .flatten()
                .all(|s| s.from <= s.to)
    }
    pub fn from_query(id: &str, q: &Query) -> Option<Self> {
        let mut lens = match (id, q) {
            (
                "records-overview",
                Query::Records {
                    from,
                    to,
                    kinds,
                    search,
                    weights_only,
                    ..
                },
            ) => {
                let mut label = copy("Records", "记录");
                if *weights_only {
                    label.push_str(&copy(" · Weight", " · 体重"));
                } else if let [kind] = kinds.as_slice() {
                    label.push_str(" · ");
                    label.push_str(&match kind {
                        navi_extensions::RecordType::Transaction => copy("Transactions", "收支"),
                        navi_extensions::RecordType::Meal => copy("Meals", "饮食"),
                        navi_extensions::RecordType::Weight => copy("Weight", "体重"),
                        navi_extensions::RecordType::Garmin => copy("Garmin", "佳明"),
                        _ => copy("Events", "事件"),
                    });
                }
                if let Some(search) = search {
                    label.push_str(&format!(" · {search}"));
                }
                let mut l = Self::object(
                    "records",
                    label,
                    json!({"kinds":kinds,"search":search,"weights_only":weights_only}).to_string(),
                );
                l.current = Some(Span {
                    from: from.parse().ok()?,
                    to: to.parse().ok()?,
                });
                l
            }
            ("asset-overview", Query::PortfolioHistory { from, to }) => {
                let mut l = Self::object("assets", copy("Net worth", "净资产"), String::new());
                l.current = Some(Span {
                    from: from.parse().ok()?,
                    to: to.parse().ok()?,
                });
                l.currency = Some(Currency::CNY);
                l
            }
            ("review-overview", Query::ReviewSummary { selection }) => {
                let args = json!({"period":match selection.period{ ReviewPeriod::Week=>"week",ReviewPeriod::Month=>"month"},"back":selection.back});
                let spans = periods(&args).ok()?;
                Self {
                    source: "review".into(),
                    label: copy("Review", "回顾"),
                    current: Some(spans.current),
                    previous: Some(spans.previous),
                    currency: Some(serde_json::from_value(json!(selection.currency)).ok()?),
                    selection: String::new(),
                }
            }
            _ => return None,
        };
        lens.label = lens.label.chars().take(120).collect();
        lens.valid().then_some(lens)
    }
    pub fn remember(self) {
        global::<Views>().update(|v| match self.source.as_str() {
            "records" => v.records = Some(self),
            "assets" => v.assets = Some(self),
            _ => v.review = Some(self),
        });
    }
    pub fn title(&self) -> String {
        let mut out = self.label.clone();
        if let Some(s) = self.current {
            out.push_str(&format!(" · {}", s.from));
            if s.from != s.to {
                out.push_str(&format!(" – {}", s.to));
            }
        }
        if let Some(c) = self.currency {
            out.push_str(&format!(" · {c}"));
        }
        if self.source == "report"
            && let Ok(v) = serde_json::from_str::<Value>(&self.selection)
        {
            if let Some(term) = v["filter"].as_str().filter(|s| !s.is_empty()) {
                out.push_str(&format!(" · {term}"));
            }
            if let Some(term) = v["exclude"].as_str().filter(|s| !s.is_empty()) {
                out.push_str(&format!(" · {} {term}", copy("excluding", "排除")));
            }
            if v["omit_largest"] == true {
                out.push_str(&copy(" · without largest", " · 排除最大一笔"));
            }
        }
        out
    }
}
pub fn reset_views() {
    global::<Views>().set(Views::default());
}
pub fn page_lens() -> Option<Lens> {
    let v = global::<Views>().get_untracked();
    match crate::nav::tab() {
        Tab::Today => {
            let day = clock::today();
            let mut lens = Lens::object("today", copy("Today", "今天"), String::new());
            lens.current = Some(Span { from: day, to: day });
            Some(lens)
        }
        Tab::Review => v.review,
        Tab::Records => v.records,
        Tab::Assets => v.assets.or_else(|| {
            Some(Lens::object(
                "assets",
                copy("Assets", "资产"),
                String::new(),
            ))
        }),
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Workspace {
    pub lens: Option<Lens>,
    pub pause_memory: bool,
    pub plan: Option<Plan>,
    pub routines: Vec<Plan>,
    pub muted_until: Option<Day>,
}
impl Workspace {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn check(&self) -> Result<(), String> {
        if self.lens.as_ref().is_some_and(|l| !l.valid())
            || self.routines.len() > 12
            || self.routines.iter().chain(&self.plan).any(|p| !p.valid())
        {
            return Err("invalid_workspace".into());
        }
        Ok(())
    }
}
pub fn workspace() -> Workspace {
    with_current(|s| s.map(|s| s.workspace.clone()).unwrap_or_default())
}
pub fn configure(f: impl FnOnce(&mut Workspace)) -> Result<(), String> {
    if busy() {
        return Err(copy("Stop the current run first", "请先停止当前任务"));
    }
    conversation::workspace(f)
}
pub fn attach(lens: Lens, text: String) -> Result<(), String> {
    if busy() {
        return Err(copy("Please wait for this task", "请等待任务结束"));
    }
    prefill_question(text)?;
    configure(|w| w.lens = Some(lens))
}
pub fn attach_page() -> Result<(), String> {
    if !busy()
        && !is_archived_segment()
        && with_current(|s| {
            s.is_none_or(|s| {
                s.composer.trim().is_empty()
                    && s.attachments.is_empty()
                    && s.composer_day.is_none()
                    && s.editing_capture.is_none()
                    && s.editing_extension.is_none()
            })
        })
        && let Some(l) = page_lens()
    {
        configure(|w| w.lens = Some(l))?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Category,
    Merchant,
    Weekday,
    Day,
    Account,
    Repeat,
    Nutrition,
    Sleep,
    Paired,
}
impl Dimension {
    pub const ALL: [Self; 9] = [
        Self::Category,
        Self::Merchant,
        Self::Weekday,
        Self::Day,
        Self::Account,
        Self::Repeat,
        Self::Nutrition,
        Self::Sleep,
        Self::Paired,
    ];
    pub fn title(self) -> String {
        match self {
            Self::Category => copy("Spending by category", "分类支出"),
            Self::Merchant => copy("Spending by merchant", "商家支出"),
            Self::Weekday => copy("Weekday vs weekend", "工作日与周末"),
            Self::Day => copy("Daily spending", "每日支出"),
            Self::Account => copy("Spending by account", "账户支出"),
            Self::Repeat => copy("Repeat merchants", "多次消费的商家"),
            Self::Nutrition => copy("Daily intake", "日均摄入"),
            Self::Sleep => copy("Average sleep", "平均睡眠"),
            Self::Paired => copy("Intake on days with sleep data", "有睡眠记录日的摄入"),
        }
    }
    pub fn health(self) -> bool {
        matches!(self, Self::Nutrition | Self::Sleep | Self::Paired)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub title: String,
    pub steps: Vec<Dimension>,
    pub done: usize,
    pub period: String,
    pub currency: Currency,
    pub exclude: String,
    pub anchor: Option<Day>,
}
impl Plan {
    pub fn standard() -> Self {
        Self {
            title: copy("Weekly review", "每周复盘"),
            steps: vec![
                Dimension::Category,
                Dimension::Merchant,
                Dimension::Repeat,
                Dimension::Nutrition,
                Dimension::Sleep,
            ],
            done: 0,
            period: "week".into(),
            currency: Currency::CNY,
            exclude: String::new(),
            anchor: None,
        }
    }
    fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.title.len() <= 240
            && (1..=9).contains(&self.steps.len())
            && self.done <= self.steps.len()
            && matches!(self.period.as_str(), "week" | "month" | "quarter")
            && self.exclude.len() <= 300
    }
    pub fn restart(&self) -> Self {
        Self {
            done: 0,
            anchor: None,
            ..self.clone()
        }
    }
    fn next(&self) -> Result<Request, String> {
        let day = self.anchor.unwrap_or_else(clock::today);
        let args = if self.period == "quarter" {
            json!({"from":day.plus_days(-89),"to":day})
        } else {
            json!({"period":self.period})
        };
        let dates = Spans::parse(&args, day, crate::i18n::s().week_start())?;
        Ok(Request {
            current: dates.current,
            previous: dates.previous,
            currency: self.currency,
            group: *self.steps.get(self.done).ok_or("plan_complete")?,
            exclude: self.exclude.clone(),
            filter: String::new(),
            omit_largest: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub current: Span,
    pub previous: Span,
    pub currency: Currency,
    pub group: Dimension,
    pub filter: String,
    pub exclude: String,
    pub omit_largest: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Total {
    pub count: usize,
    pub value: i64,
}
impl Total {
    fn add(&mut self, amount: i64) -> Result<(), String> {
        self.value = self
            .value
            .checked_add(amount)
            .ok_or("analysis_output_limit")?;
        self.count += 1;
        Ok(())
    }
    pub fn figure(&self, request: &Request) -> String {
        if self.count == 0 {
            return "—".into();
        }
        match request.group {
            Dimension::Sleep => format!("{} min", self.value / self.count as i64 / 60),
            Dimension::Nutrition | Dimension::Paired => format!(
                "{} kcal",
                (self.value as f64 / self.count as f64).round() as i64
            ),
            _ => crate::domain::money_format::format(self.value, request.currency),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub now: Total,
    pub before: Total,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub request: Request,
    pub now: Total,
    pub before: Total,
    pub groups: Vec<Group>,
    pub group_count: usize,
}
#[derive(Clone)]
pub struct Evidence {
    pub day: Day,
    pub id: Option<String>,
    pub label: String,
    pub value: i64,
    pub key: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Exhibit {
    Report(Report),
    Edit(Edit),
}
impl Exhibit {
    pub fn valid(&self) -> bool {
        match self {
            Self::Report(r) => {
                r.request.valid()
                    && r.groups.len() <= 20
                    && r.group_count >= r.groups.len()
                    && r.groups.iter().all(|g| g.name.len() <= 1024)
            }
            Self::Edit(edit) => edit.valid(),
        }
    }
}

fn periods(args: &Value) -> Result<Spans, String> {
    Spans::parse(args, clock::today(), crate::i18n::s().week_start())
}
impl Request {
    fn valid(&self) -> bool {
        [self.current, self.previous]
            .iter()
            .all(|s| s.from <= s.to && s.to.days_since(s.from) < 366)
            && self.previous.to < self.current.from
            && self.filter.len() <= 300
            && self.exclude.len() <= 300
    }
    pub fn parse(args: &Value, group: Dimension) -> Result<Self, String> {
        let mut bounds = serde_json::Map::new();
        for k in ["from", "to", "period", "back"] {
            if let Some(v) = args.get(k) {
                bounds.insert(k.into(), v.clone());
            }
        }
        let spans = periods(&Value::Object(bounds))?;
        let mut previous = spans.previous;
        if args.get("compare_from").is_some() || args.get("compare_to").is_some() {
            previous = Span {
                from: serde_json::from_value(args["compare_from"].clone())
                    .map_err(|_| "invalid_date")?,
                to: serde_json::from_value(args["compare_to"].clone())
                    .map_err(|_| "invalid_date")?,
            };
        }
        let request = Self {
            current: spans.current,
            previous,
            group,
            currency: Currency::parse(args["currency"].as_str().unwrap_or("CNY"))
                .ok_or("invalid_currency")?,
            filter: args["filter"].as_str().unwrap_or_default().trim().into(),
            exclude: args["exclude"].as_str().unwrap_or_default().trim().into(),
            omit_largest: args["omit_largest"].as_bool().unwrap_or(false),
        };
        if !request.valid()
            || (group.health()
                && (!request.filter.is_empty()
                    || !request.exclude.is_empty()
                    || request.omit_largest))
        {
            return Err("invalid_tool_arguments".into());
        }
        Ok(request)
    }
    pub fn rows(&self, span: Span) -> Vec<Evidence> {
        if self.group.health() {
            let observations = wearable::snapshot();
            return (0..=span.to.days_since(span.from))
                .rev()
                .filter_map(|n| {
                    let day = span.from.plus_days(n);
                    let sleep = observations.get(&day).and_then(|d| d.sleep_seconds);
                    let (value, key) = if self.group == Dimension::Sleep {
                        (i64::from(sleep?), day.to_string())
                    } else {
                        let meal = meals::summary(day);
                        if meal.meals == 0 {
                            return None;
                        }
                        let key = if self.group == Dimension::Paired {
                            if sleep? < 7 * 3600 {
                                "< 7 h".into()
                            } else {
                                "≥ 7 h".into()
                            }
                        } else {
                            day.to_string()
                        };
                        (meal.total.kcal.round() as i64, key)
                    };
                    Some(Evidence {
                        day,
                        id: None,
                        label: day.to_string(),
                        value,
                        key,
                    })
                })
                .collect();
        }
        self.money_rows(&finance::transactions_snapshot(), span)
    }

    fn money_rows(&self, entries: &[Transaction], span: Span) -> Vec<Evidence> {
        let mut rows = Vec::new();
        let filter = self.filter.to_lowercase();
        let exclude = self
            .exclude
            .split([',', '，'])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        for t in entries.iter().rev() {
            let day = Day(t.at.date());
            if !(span.from..=span.to).contains(&day) {
                continue;
            }
            let own = t
                .own_postings()
                .map(|p| p.account.name())
                .collect::<Vec<_>>()
                .join(" / ");
            let merchant = t.payee.trim();
            let mut parts = BTreeMap::new();
            for p in &t.postings {
                if p.account.kind() != AccountKind::Expenses
                    || p.account.currency() != self.currency
                {
                    continue;
                }
                let label = format!(
                    "{merchant} {} {} {own} {}",
                    p.account.as_str(),
                    crate::data::record_labels::category_label(&p.account),
                    t.note
                )
                .to_lowercase();
                if !label.contains(&filter) || exclude.iter().any(|e| label.contains(e)) {
                    continue;
                }
                let key = match self.group {
                    Dimension::Category => crate::data::record_labels::category_label(&p.account),
                    Dimension::Weekday => {
                        if day.0.weekday().to_monday_one_offset() > 5 {
                            copy("Weekend", "周末")
                        } else {
                            copy("Weekdays", "工作日")
                        }
                    }
                    Dimension::Day => day.to_string(),
                    Dimension::Account => own.clone(),
                    _ => merchant.to_owned(),
                };
                let amount = parts.entry(key).or_insert(0i128);
                *amount += i128::from(p.amount);
            }
            for (key, value) in parts {
                let value = navi_finance::money::saturate(value);
                rows.push(Evidence {
                    day,
                    id: Some(t.id.clone()),
                    label: if merchant.is_empty() {
                        key.clone()
                    } else {
                        merchant.into()
                    },
                    value,
                    key,
                });
            }
        }
        if self.omit_largest {
            let mut amounts = BTreeMap::new();
            for row in &rows {
                *amounts.entry(row.id.clone()).or_insert(0i128) += i128::from(row.value);
            }
            if let Some((id, _)) = amounts
                .into_iter()
                .filter(|(_, n)| *n > 0)
                .max_by_key(|(_, n)| *n)
            {
                rows.retain(|r| r.id != id);
            }
        }
        rows
    }

    pub fn calculate(&self) -> Result<Report, String> {
        if !self.valid() {
            return Err("invalid_date".into());
        }
        let mut groups = BTreeMap::<String, (Total, Total)>::new();
        let mut sum = |span, prior| -> Result<Total, String> {
            let mut sum = Total::default();
            let mut ids = std::collections::HashSet::new();
            for row in self.rows(span) {
                let pair = groups.entry(row.key).or_default();
                let total = if prior { &mut pair.1 } else { &mut pair.0 };
                total.add(row.value)?;
                sum.add(row.value)?;
                if let Some(id) = row.id
                    && !ids.insert(id)
                {
                    sum.count -= 1;
                }
            }
            Ok(sum)
        };
        let now = sum(self.current, false)?;
        let before = sum(self.previous, true)?;
        let mut groups = groups
            .into_iter()
            .filter(|(key, (a, b))| {
                self.group != Dimension::Repeat || (!key.is_empty() && a.count.max(b.count) >= 2)
            })
            .map(|(name, (now, before))| Group { name, now, before })
            .collect::<Vec<_>>();
        if matches!(
            self.group,
            Dimension::Day | Dimension::Nutrition | Dimension::Sleep
        ) {
            groups.sort_by(|a, b| b.name.cmp(&a.name));
        } else {
            groups.sort_by_key(|g| {
                std::cmp::Reverse((i128::from(g.now.value) - i128::from(g.before.value)).abs())
            });
        }
        if matches!(
            self.group,
            Dimension::Nutrition | Dimension::Sleep | Dimension::Day
        ) {
            groups.retain(|g| g.now.count != 0);
        }
        let group_count = groups.len();
        groups.truncate(20);
        Ok(Report {
            request: self.clone(),
            now,
            before,
            groups,
            group_count,
        })
    }
}

fn running(session_id: &str) -> Result<Session, String> {
    state()
        .with_untracked(|s| s.sessions.iter().find(|v| v.id == session_id).cloned())
        .ok_or("session_missing".into())
}
fn append(s: &mut Session, exhibit: Exhibit) -> Result<(), String> {
    s.updated_at_ms = clock::now_ms().max(s.updated_at_ms);
    let text = match &exhibit {
        Exhibit::Report(r) => r.request.group.title(),
        Exhibit::Edit(_) => copy("Review changes", "核对修改"),
    };
    if s.messages.is_empty() {
        s.title = text.clone();
    }
    if s.status != Status::Running
        && s.composer.trim().is_empty()
        && s.attachments.is_empty()
        && s.composer_day.is_none()
        && let Exhibit::Report(report) = &exhibit
    {
        let r = &report.request;
        let selection = json!({
            "group": r.group, "filter": r.filter, "exclude": r.exclude,
            "omit_largest": r.omit_largest,
        });
        s.workspace.lens = Some(Lens {
            label: r.group.title(),
            source: "report".into(),
            current: Some(r.current),
            previous: Some(r.previous),
            currency: (!r.group.health()).then_some(r.currency),
            selection: selection.to_string(),
        });
    }
    s.messages.push(Message {
        id: id(),
        role: Role::Tool,
        text,
        exhibit: Some(Box::new(exhibit)),
        created_at_ms: s.updated_at_ms,
        ..Default::default()
    });
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        store::save_session(&tx, s)?;
        let message = s.messages.last().unwrap();
        register_active_artifact(
            &tx,
            &s.id,
            ArtifactKind::Response,
            &message.id,
            &message.text,
            s.updated_at_ms,
        )?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })
}
pub fn show_report(session: &str, request: Request) -> Result<Value, String> {
    let report = request.calculate()?;
    let mut s = running(session)?;
    let facts = |total: &Total| json!({"count":total.count,"value":total.figure(&request)});
    let result = json!({"display":"Native report with exact values, comparison and source rows already displayed. Describe the pattern in words, do not repeat numeric figures. Counts are recorded days for health, otherwise transactions. Repeat shows merchants with multiple entries, totals cover all matched entries. Paired compares observed days only, not causality.",
        "request":request,"current":facts(&report.now),"previous":facts(&report.before),"groups_total":report.group_count,
        "groups":report.groups.iter().map(|g|json!({"key":g.name,"current":facts(&g.now),"previous":facts(&g.before)})).collect::<Vec<_>>()});
    if s.status != Status::Running
        || !s
            .messages
            .iter()
            .rev()
            .take_while(|m| m.role != Role::User)
            .any(|m| matches!(m.exhibit.as_deref(),Some(Exhibit::Report(r)) if r==&report))
    {
        append(&mut s, Exhibit::Report(report))?;
        publish(s);
    }
    Ok(result)
}
pub fn local_report(request: Request) -> Result<(), String> {
    ensure_current()?;
    if is_archived_segment() {
        return Err(copy("Return to latest messages", "请先返回最新消息"));
    }
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    show_report(&selected_segment().ok_or("session_missing")?, request).map(drop)
}
pub fn propose_plan(session: &str, args: &Value) -> Result<Value, String> {
    let mut s = running(session)?;
    if s.workspace.plan.is_some() {
        return Err("plan_already_exists".into());
    }
    let plan = Plan {
        title: assistant_tools::string(args, "title", 60)?.into(),
        steps: serde_json::from_value(args["steps"].clone()).map_err(|_| "invalid_steps")?,
        period: assistant_tools::string(args, "period", 12)?.into(),
        currency: serde_json::from_value(args["currency"].clone())
            .map_err(|_| "invalid_currency")?,
        exclude: args["exclude"].as_str().unwrap_or("").into(),
        done: 0,
        anchor: None,
    };
    if !plan.valid() {
        return Err("invalid_plan".into());
    }
    s.workspace.plan = Some(plan);
    local(|c| store::save_session(c, &s))?;
    publish(s);
    Ok(
        json!({"status":"Plan ready in the local analysis menu. Owner controls each step; nothing has run."}),
    )
}
pub fn advance() -> Result<(), String> {
    if busy() {
        return Err(copy("Wait for the current task", "请等待任务结束"));
    }
    let mut s = current().ok_or("session_missing")?;
    if is_archived_segment() {
        return Err(copy("Return to latest messages", "请先返回最新消息"));
    }
    let p = s.workspace.plan.as_mut().ok_or("plan_missing")?;
    p.anchor.get_or_insert_with(clock::today);
    let report = p.next()?.calculate()?;
    p.done += 1;
    append(&mut s, Exhibit::Report(report))?;
    publish(s);
    Ok(())
}
pub fn insight() -> Option<Request> {
    if super::reads()
        .muted_until
        .get()
        .is_some_and(|d| d >= clock::today())
    {
        return None;
    }
    let r = Request::parse(&json!({"period":"week"}), Dimension::Category).ok()?;
    let result = r.calculate().ok()?;
    if result.before.count >= 2
        && result.now.count >= 2
        && result.before.value > 0
        && i128::from(result.now.value) * 4 > i128::from(result.before.value) * 5
    {
        return Some(r);
    }
    let r = Request {
        group: Dimension::Sleep,
        ..r
    };
    let result = r.calculate().ok()?;
    (result.now.count >= 3
        && result.before.count >= 3
        && result.now.value / result.now.count as i64 + 1800
            < result.before.value / result.before.count as i64)
        .then_some(r)
}

pub fn has_report(session: &Session) -> bool {
    session
        .messages
        .iter()
        .rev()
        .take_while(|m| m.role != Role::User)
        .any(|m| matches!(m.exhibit.as_deref(), Some(Exhibit::Report(_))))
}

/// Numeric prose is not evidence. The native report already carries the
/// figures; retain only qualitative sentences in the accompanying commentary.
pub fn narrative(session: &Session, text: String) -> String {
    if !has_report(session) {
        return text;
    }
    text.split_inclusive(['。', '！', '？', '\n'])
        .filter(|s| !s.chars().any(|c| c.is_numeric()))
        .collect::<String>()
        .trim()
        .to_owned()
}
