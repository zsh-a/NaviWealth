//! Small, serializable workspaces share the conversation's transaction and
//! backup. Only the owner can advance a saved plan or commit a change set.
use super::*;
use crate::{
    app::Tab,
    features::{
        finance::ledger as finance,
        health::{meals, wearable},
        metrics::{Span, Spans},
    },
};
use navi_extensions::{Query, ReviewPeriod};
use navi_finance::{
    account::{Account, AccountKind},
    currency::Currency,
    journal::Transaction,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod assets;
mod portfolio;
pub(crate) use assets::asset_draft;
pub(super) use assets::selected_assets;
pub use portfolio::{Nutrition, Portfolio, local_portfolio};
pub(super) fn overview(
    id: &str,
    spans: Spans,
    intake: Option<[navi_health::review::Intake; 2]>,
) -> Result<(), String> {
    let Some([now, prior]) = intake else {
        return portfolio::portfolio(
            id,
            spans.current,
            Currency::CNY,
            spans.current.from.plus_days(-1),
        );
    };
    if now.logged_days > 0 {
        let report = Request::intake_report(spans, now, prior)?;
        append_overview(running(id)?, Exhibit::HealthOverview(report))?;
    }
    Ok(())
}
mod changes;
pub use changes::{
    Edit, EditState, MAX_EDITS, Patch, apply, can_undo_edit, duplicate, propose_changes,
    propose_expense_batch, undo_edit,
};
pub(crate) mod goals;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardReceipt {
    Pending,
    Dismissed,
    Completed,
    Undone,
}

mod reminders;
pub use reminders::{ReminderCard, adjust_reminder, decide_reminder, propose_reminder};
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
                    money,
                    ..
                },
            ) => {
                // A filtered ledger must never become a broader agent selection.
                if money.is_some() {
                    return None;
                }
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
            ("asset-overview", Query::PortfolioHistory { currency, from, to }) => {
                let mut l = Self::object("assets", copy("Net worth", "净资产"), String::new());
                l.current = Some(Span {
                    from: from.parse().ok()?,
                    to: to.parse().ok()?,
                });
                l.currency = Some(serde_json::from_value(json!(currency)).ok()?);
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
    /// Records opens on the longest window a package may read.
    fn whole_history(&self) -> bool {
        self.source == "records"
            && self.current.is_some_and(|s| {
                s.from
                    .plus_days(crate::features::metrics::MAX_REPORT_DAYS - 1)
                    <= s.to
            })
    }
    fn unfiltered(&self) -> bool {
        serde_json::from_str::<Value>(&self.selection).is_ok_and(|v| {
            v["search"].as_str().is_none_or(str::is_empty)
                && v["weights_only"] != true
                && v["kinds"].as_array().is_none_or(|kinds| kinds.len() != 1)
        })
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
        // The forecast uses today's ledger, but the owner picked a future close.
        let displayed = match self.asset_question() {
            Some(navi_extensions::AssetQuestion::Forecast { day, .. }) => {
                day.parse().ok().map(|day| Span { from: day, to: day })
            }
            _ => self.current,
        };
        if let Some(s) = displayed.filter(|_| !self.whole_history()) {
            let text = crate::i18n::s();
            let years = s.from.0.year() != s.to.0.year()
                || s.to.0.year() != crate::infrastructure::clock::today().0.year();
            out.push_str(&format!(" · {}", text.axis_date(s.from, years)));
            if s.from != s.to {
                out.push_str(&format!(" – {}", text.axis_date(s.to, years)));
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
            if let Some(category) = self.spending().category {
                out.push_str(&format!(
                    " · {}",
                    crate::features::records::record_labels::category_label(&category)
                ));
            }
            if let Some(name) = v["merchant"].as_str() {
                out.push_str(&format!(" · {name}"));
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
fn page_lens(tab: Tab) -> Option<Lens> {
    let v = global::<Views>().get_untracked();
    match tab {
        Tab::Today => None,
        Tab::Review => v.review,
        // The unfiltered timeline is not a choice the owner made.
        Tab::Records => v.records.filter(|l| !(l.whole_history() && l.unfiltered())),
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
pub struct DraftContext {
    pub named: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_task: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outbox: Vec<queue::Queued>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<Lens>,
    pub lens: Option<Lens>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<skills::Run>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Workspace {
    pub pause_memory: bool,
    pub plan: Option<Plan>,
    pub routines: Vec<Plan>,
    pub skills: Vec<skills::Saved>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub today_view: Option<views::Layout>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saved_views: Vec<views::Layout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub today_skill: Option<String>,
}

impl DraftContext {
    pub fn check(&self) -> Result<(), String> {
        if self
            .resume_task
            .as_ref()
            .is_some_and(|v| !store::valid_id(v))
            || self.references.len() > 4
            || self.references.iter().any(|l| !l.valid())
            || self.outbox.len() > 5
            || self.outbox.iter().enumerate().any(|(i, q)| {
                !store::valid_id(&q.id)
                    || q.text.trim().is_empty()
                    || q.text.chars().count() > 8000
                    || self.outbox[..i].iter().any(|other| other.id == q.id)
            })
            || self.lens.as_ref().is_some_and(|l| !l.valid())
            || self.skill.as_ref().is_some_and(|s| !s.valid())
        {
            return Err("invalid_draft_context".into());
        }
        Ok(())
    }
}

impl Workspace {
    pub fn check(&self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        let mut skills = std::collections::HashSet::new();
        if self.today_view.as_ref().is_some_and(|v| !v.valid())
            || self.saved_views.len() > views::MAX_SAVED
            || self.saved_views.iter().enumerate().any(|(i, v)| {
                !v.valid()
                    || self.saved_views[..i]
                        .iter()
                        .any(|prior| prior.title == v.title)
            })
            || self
                .today_skill
                .as_ref()
                .is_some_and(|id| !self.skills.iter().any(|s| &s.id == id))
            || self.skills.iter().any(|s| {
                !s.valid()
                    || !ids.insert(&s.id)
                    || !skills.insert((&s.current.title, &s.current.prompt))
            })
            || self.routines.iter().chain(&self.plan).any(|p| !p.valid())
        {
            return Err("invalid_workspace".into());
        }
        Ok(())
    }
}
pub fn draft() -> DraftContext {
    with_current(|s| s.map(|s| s.context.clone()).unwrap_or_default())
}

pub fn edit_draft(edit: impl FnOnce(&mut DraftContext)) -> Result<(), String> {
    if busy() {
        return Err(copy("Stop the current run first", "请先停止当前任务"));
    }
    conversation::edit_context(edit)
}

pub fn workspace() -> Rc<Workspace> {
    reads().workspace.get()
}

// A run may finish while the owner is browsing a different topic.
pub(in crate::features::assistant) fn run_workspace(
    segment: &str,
) -> Result<(String, Workspace), String> {
    local(|c| {
        let thread = store::thread_for_session(c, segment)?.ok_or("thread_missing")?;
        let workspace = store::workspace(c, &thread)?;
        Ok((thread, workspace))
    })
}

fn publish_workspace(thread: &str, workspace: Workspace) {
    state().update(|s| {
        if s.selected_thread.as_deref() == Some(thread) {
            s.workspace = Rc::new(workspace);
        }
    });
}

pub fn configure(edit: impl FnOnce(&mut Workspace)) -> Result<(), String> {
    if busy() {
        return Err(copy("Stop the current run first", "请先停止当前任务"));
    }
    ensure_current()?;
    let thread = selected_thread().ok_or("thread_missing")?;
    let mut workspace = workspace().as_ref().clone();
    edit(&mut workspace);
    local(|c| store::save_workspace(c, &thread, &workspace))?;
    publish_workspace(&thread, workspace);
    Ok(())
}

pub fn attach(lens: Lens, text: String) -> Result<(), String> {
    if busy() {
        return Err(copy("Please wait for this task", "请等待任务结束"));
    }
    prefill_question(text)?;
    edit_draft(|w| w.lens = Some(lens))
}
pub fn attach_page(tab: Tab) -> Result<(), String> {
    if !busy()
        && !is_archived_segment()
        && with_current(|s| {
            s.is_none_or(|s| {
                s.composer.trim().is_empty()
                    && s.attachments.is_empty()
                    && s.context.references.is_empty()
                    && s.composer_day.is_none()
                    && s.editing_capture.is_none()
                    && s.editing_extension.is_none()
                    && s.context.lens.as_ref().is_none_or(|l| {
                        matches!(l.source.as_str(), "today" | "assets" | "records" | "review")
                    })
            })
        })
    {
        let lens = page_lens(tab);
        if draft().lens != lens {
            edit_draft(|w| w.lens = lens)?;
        }
    }
    Ok(())
}

mod analysis;
mod explain;
pub use explain::Explanation;
mod planning;
pub(crate) use planning::routine_sources;
pub(crate) mod skills;
pub(crate) mod views;
pub use analysis::{Block, Dimension, Exhibit, Report, Request, Spending, Total};
use analysis::{Focus, periods};
pub use planning::{Link, Plan, When, advance, other_routines, propose_plan, skip};

fn running(session_id: &str) -> Result<Session, String> {
    state()
        .with_untracked(|s| s.sessions.iter().find(|v| v.id == session_id).cloned())
        .ok_or("session_missing".into())
}
impl Session {
    // Local reports between a failed turn and its retry belong to neither
    // the new tool results nor the new reply's fact references.
    fn attempt_messages(&self) -> impl Iterator<Item = &Message> {
        self.messages
            .iter()
            .rev()
            .take_while(|m| m.role != Role::User && m.history_start.is_none())
    }
}

fn append_overview(mut session: Session, exhibit: Exhibit) -> Result<(), String> {
    let live = session.status == Status::Running;
    let grounded = live && matches!(exhibit, Exhibit::Report(_) | Exhibit::View(_));
    let existing = session
        .attempt_messages()
        .find(|m| live && m.exhibit.as_deref() == Some(&exhibit))
        .map(|m| m.id.clone());
    // Reusing an earlier card still makes it the source of the next answer.
    let source = if let Some(key) = existing {
        select_report(&mut session, &exhibit);
        key
    } else {
        append(&mut session, exhibit)?;
        session.messages.last().unwrap().id.clone()
    };
    publish(session);
    if grounded {
        state().update(|s| {
            if let Some(active) = &mut s.active {
                active.fact_source = Some(source);
            }
        });
    }
    Ok(())
}

fn select_report(s: &mut Session, exhibit: &Exhibit) {
    if let Exhibit::Report(report) = exhibit
        && s.composer.trim().is_empty()
        && s.attachments.is_empty()
        && s.context.references.is_empty()
        && s.composer_day.is_none()
    {
        s.context.lens = Some(report.request.lens());
    }
}

pub(super) fn prepare_actions(session: &str, args: &Value) -> Result<Value, String> {
    use crate::app::actions::{self, Prepared};
    let items = match actions::prepare(args)? {
        Prepared::Review(plan) => return changes::propose(session, plan),
        Prepared::Open(items) => items,
    };
    let mut s = running(session)?;
    append(&mut s, Exhibit::Actions(items))?;
    publish(s);
    Ok(json!({"status":"shortcuts displayed; nothing opened or changed. Owner taps to continue."}))
}

fn append(s: &mut Session, exhibit: Exhibit) -> Result<(), String> {
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        append_in(&tx, s, exhibit)?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })
}

fn append_in(
    tx: &rusqlite::Transaction<'_>,
    s: &mut Session,
    exhibit: Exhibit,
) -> Result<(), String> {
    s.updated_at_ms = clock::now_ms().max(s.updated_at_ms);
    let text = match &exhibit {
        Exhibit::Portfolio(_) => copy("Net worth", "净资产概览"),
        Exhibit::Report(r) | Exhibit::HealthOverview(r) => r.request.group.title(),
        Exhibit::Skill(skill) => skill.title.clone(),
        Exhibit::SkillChange(_) => copy("Review command update", "核对指令修改"),
        Exhibit::View(board) => board.layout.title.clone(),
        Exhibit::Actions(_) => copy("Open in app", "在应用中打开"),
        Exhibit::Edit(_) => copy("Review changes", "核对修改"),
        Exhibit::Reminder(card) => card.label(),
        Exhibit::Goals(card) => card.label(),
    };
    if s.messages.is_empty() && !s.context.named {
        s.title = text.clone();
    }
    select_report(s, &exhibit);
    s.messages.push(Message {
        id: id(),
        role: Role::Tool,
        text,
        exhibit: Some(Box::new(exhibit)),
        created_at_ms: s.updated_at_ms,
        ..Default::default()
    });
    store::save_session(tx, s)?;
    let message = s.messages.last().unwrap();
    register_active_artifact(
        tx,
        &s.id,
        ArtifactKind::Response,
        &message.id,
        &message.text,
        s.updated_at_ms,
    )
}
pub use conversation::{follow_up, start_question, start_skill};
impl Request {
    pub(super) fn lens(&self) -> Lens {
        let r = self;
        let selection = json!({
            "group": r.group, "filter": r.spending.filter, "exclude": r.spending.exclude,
            "omit_largest": r.spending.omit_largest, "category":r.spending.category,"merchant":r.spending.merchant,
        });
        Lens {
            label: r.group.title(),
            source: "report".into(),
            current: Some(r.current),
            previous: Some(r.previous),
            currency: (!r.group.health()).then_some(r.currency),
            selection: selection.to_string(),
        }
    }
}

impl Lens {
    pub fn spending(&self) -> Spending {
        let Ok(fields) = serde_json::from_str::<Value>(&self.selection) else {
            return Spending::default();
        };
        match self.source.as_str() {
            "records" => Spending {
                filter: fields["search"].as_str().unwrap_or_default().into(),
                ..Default::default()
            },
            "report" => serde_json::from_value(fields).unwrap_or_default(),
            _ => Spending::default(),
        }
    }
}

fn refine(args: &Value, lens: Option<&Lens>, group: Dimension) -> Result<Request, String> {
    let mut fields = args.clone();
    let prior = lens.filter(|l| {
        matches!(l.source.as_str(), "report" | "records" | "review") && args["reset"] != true
    });
    if let Some(extra) = args["also_exclude"].as_str() {
        let old = prior.map(Lens::spending).unwrap_or_default();
        fields["exclude"] = json!(
            [args["exclude"].as_str().unwrap_or(&old.exclude), extra]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    let Some(lens) = prior else {
        return Request::parse(&fields, group);
    };
    if !["period", "back", "from", "to"]
        .iter()
        .any(|k| args.get(k).is_some())
    {
        let span = lens.current.ok_or("invalid_date")?;
        fields["from"] = json!(span.from);
        fields["to"] = json!(span.to);
        if args.get("compare_from").is_none()
            && args.get("compare_to").is_none()
            && let Some(prev) = lens.previous
        {
            fields["compare_from"] = json!(prev.from);
            fields["compare_to"] = json!(prev.to);
        }
    }
    let inherited = lens.spending();
    if !group.health() {
        let defaults = json!({"currency":lens.currency.unwrap_or(Currency::CNY),"filter":inherited.filter,"exclude":inherited.exclude,"omit_largest":inherited.omit_largest});
        for k in ["currency", "filter", "exclude", "omit_largest"] {
            if fields.get(k).is_none() {
                fields[k] = defaults[k].clone();
            }
        }
    }
    let mut request = Request::parse(&fields, group)?;
    if !group.health() && Some(request.currency) == lens.currency {
        request.spending.category = inherited.category;
        request.spending.merchant = inherited.merchant;
    }
    Ok(request)
}

pub fn analyze(session: &str, args: &Value, group: Dimension) -> Result<Value, String> {
    let mut s = running(session)?;
    let lens = s
        .context
        .lens
        .as_ref()
        .or_else(|| {
            s.messages
                .iter()
                .rev()
                .find(|m| m.role == Role::User)
                .and_then(|m| m.lens.as_ref())
        })
        .cloned();
    let mut fields = if !group.health()
        && lens
            .as_ref()
            .is_none_or(|l| matches!(l.source.as_str(), "today" | "assets" | "records" | "review"))
    {
        context::spending_defaults(&mut s, args)?
    } else {
        args.clone()
    };
    let blocks: Vec<Block> = fields
        .as_object_mut()
        .and_then(|o| o.remove("blocks"))
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| "invalid_tool_arguments")?
        .unwrap_or_default();
    if !Block::valid(&blocks) {
        return Err("invalid_tool_arguments".into());
    }
    show_report(s, refine(&fields, lens.as_ref(), group)?, blocks)
}

fn show_report(session: Session, request: Request, blocks: Vec<Block>) -> Result<Value, String> {
    if !request.valid() {
        return Err("invalid_date".into());
    }
    let rows = request.evidence();
    let mut report = request.summarize(&rows)?;
    report.blocks = blocks;
    let explanation = Explanation::from_rows(&report, &rows)?;
    let facts = |total: &Total| json!({"count":total.count,"value":total.figure(&request)});
    let result = json!({"display":"Native report and sources displayed. Explain freely in the owner's language. In your answer use {{current}}, {{previous}}, {{change}}, {{leader}}, {{coverage}}, {{drivers}}, {{trend}} or {{scenario}} for figures from the latest report. Use literal digits for dates, list numbers and planning intervals only. Scenarios are hypothetical. Counts are recorded days for health, otherwise transactions. Repeat shows merchants with multiple entries, totals cover all matched entries. Paired compares observed days only, not causality.",
        "analysis":explanation.facts(&request),
        "request":request,"current":facts(&report.now),"previous":facts(&report.before),"groups_total":report.group_count,
        "groups":report.groups.iter().map(|g|json!({"key":g.key,"label":request.group.group_label(&g.key),"current":facts(&g.now),"previous":facts(&g.before)})).collect::<Vec<_>>()});
    append_overview(session, Exhibit::Report(report))?;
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
    show_report(current().ok_or("session_missing")?, request, vec![]).map(drop)
}
pub(crate) mod insights;

/// Numeric structure in prose is not a calculated observation. Keep dates,
/// ordered steps and calendar intervals; report figures still need fact keys.
fn prose_numbers(mut line: &str) -> bool {
    let mut start = true;
    while let Some(i) = line.find(char::is_numeric) {
        let (before, number) = line.split_at(i);
        if let Some(date) = number.get(..10)
            && date.parse::<Day>().is_ok()
            && date.as_bytes()[4] == b'-'
        {
            line = &number[10..];
        } else {
            let rest = number.trim_start_matches(|c: char| c.is_ascii_digit());
            let unit = rest.trim_start();
            let ordinal = start
                && before.trim().is_empty()
                && (rest.starts_with(". ") || rest.starts_with(") ") || rest.starts_with('、'));
            let step = before.trim_end().ends_with('第') && unit.starts_with('步');
            let interval = unit.starts_with(['天', '周', '月', '年'])
                || unit.starts_with("个月")
                || matches!(
                    unit.split(|c: char| !c.is_ascii_alphabetic()).next(),
                    Some("day" | "days" | "week" | "weeks" | "month" | "months" | "year" | "years")
                );
            if rest.len() == number.len() || !(ordinal || step || interval) {
                return false;
            }
            line = rest;
        }
        start = false;
    }
    true
}

/// Only resolve against the result selected by the latest successful query.
pub fn narrative(session: &Session, source: Option<&str>, text: String) -> String {
    let Some(source) = source else { return text };
    let Some(item) = session
        .attempt_messages()
        .find(|m| m.id == source)
        .and_then(|m| m.exhibit.as_deref())
    else {
        return String::new();
    };
    let mut facts = BTreeMap::new();
    let mut answer = String::new();
    for line in text.lines() {
        if !prose_numbers(line) {
            continue;
        }
        let mut parts = line.split("{{");
        let mut rendered = parts.next().unwrap_or_default().to_owned();
        let valid = parts.all(|token| {
            let Some((key, rest)) = token.split_once("}}") else {
                return false;
            };
            let Some(fact) = facts.entry(key).or_insert_with(|| match item {
                Exhibit::Report(r) => r.fact(key),
                Exhibit::View(v) => v.fact(key),
                _ => None,
            }) else {
                return false;
            };
            rendered.push_str(fact);
            rendered.push_str(rest);
            true
        });
        if valid && answer.len() + rendered.len() < 64 * 1024 {
            answer.push_str(&rendered);
            answer.push('\n');
        }
    }
    answer.trim().to_owned()
}

impl Report {
    fn fact(&self, key: &str) -> Option<String> {
        let r = &self.request;
        let health = r.group.health();
        let current = self.now.figure(r);
        let previous = self.before.figure(r);
        match key {
            "current" => Some(current),
            "previous" => Some(previous),
            "drivers" | "trend" | "scenario" => self.explanation()?.highlight(r, key),
            "coverage" => Some(format!(
                "{} {} · {} {} {}",
                copy("Current", "本期"),
                self.now.count,
                copy("Previous", "上期"),
                self.before.count,
                if health {
                    copy("days logged", "个记录日")
                } else {
                    copy("records", "笔记录")
                }
            )),
            "change" if self.now.count > 0 && self.before.count > 0 => {
                Some(format!("{} · {} → {}", r.group.title(), previous, current))
            }
            "leader" if !health && self.group_count == self.groups.len() => {
                let g = self
                    .groups
                    .iter()
                    .filter(|g| g.now.count > 0 && g.now.value > 0)
                    .max_by_key(|g| g.now.value)?;
                Some(format!(
                    "{} · {} · {}",
                    copy("Highest spending", "本期支出最高"),
                    r.group.group_label(&g.key),
                    g.now.figure(r)
                ))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod lens_tests {
    use super::*;

    fn records(from: &str, kinds: Value) -> Lens {
        let mut lens = Lens::object(
            "records",
            "Records".into(),
            json!({"kinds": kinds, "search": null, "weights_only": false}).to_string(),
        );
        lens.current = Some(Span {
            from: from.parse().unwrap(),
            to: "2026-12-05".parse().unwrap(),
        });
        lens
    }

    #[test]
    fn only_a_chosen_records_view_counts_as_context() {
        let all = records("2016-11-28", json!([]));
        assert!(all.whole_history() && all.unfiltered());
        assert_eq!(all.title(), "Records");

        let meals = records("2016-11-28", json!(["meal"]));
        assert!(meals.whole_history() && !meals.unfiltered());

        let month = records("2026-11-06", json!([]));
        assert!(!month.whole_history() && month.unfiltered());
    }
}
