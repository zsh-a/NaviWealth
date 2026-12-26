//! Foreground-only insights. The worker receives immutable domain snapshots,
//! never an assistant transcript, model profile or network client.
use super::*;
use crate::{extension_host::capabilities::integrations::health_source, features::health::weights};
use navi_finance::{currency::FxRate, holdings::Book};
use navi_health::{meal::DaySummary, weight::records::Weight};

mod health;
mod personal;
mod spending;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    MissingMeal,
    Goal,
    Valuation,
    Shortfall,
    ChargeChange,
    Budget,
    Large,
    Category,
    Frequent,
    Regular,
    Balance,
    Worth,
    Energy,
    Protein,
    Weight,
    Sleep,
    Steps,
    Gap,
    Delivery,
    ActivitySleep,
    Weekend,
}
impl Kind {
    pub fn title(self) -> String {
        match self {
            Self::MissingMeal => copy("Meal check-in", "餐食补记"),
            Self::Goal => copy("My goals", "个人目标"),
            Self::Valuation => copy("Missing valuations", "估值缺口"),
            Self::Shortfall => copy("Cash shortfall", "账户资金缺口"),
            Self::ChargeChange => copy("Recurring price change", "周期扣费变化"),
            Self::Budget => copy("Budget pace", "预算进度"),
            Self::Large => copy("Large purchase", "大额支出"),
            Self::Category => copy("Spending by category", "分类支出变化"),
            Self::Frequent => copy("Repeat visits", "高频消费"),
            Self::Regular => copy("Regular payments", "周期性支出"),
            Self::Balance => copy("Account balance", "账户余额变化"),
            Self::Worth => copy("Net worth", "净资产变化"),
            Self::Energy => copy("Energy intake", "热量摄入"),
            Self::Protein => copy("Protein intake", "蛋白质摄入"),
            Self::Weight => copy("Weight trend", "体重趋势"),
            Self::Sleep => copy("Sleep duration", "睡眠时长"),
            Self::Steps => copy("Activity", "活动量"),
            Self::Gap => copy("Logging gaps", "记录中断"),
            Self::Delivery => copy("Delivery and intake", "外卖与饮食"),
            Self::ActivitySleep => copy("Activity and sleep", "活动与睡眠"),
            Self::Weekend => copy("Weekends and weekdays", "周末与工作日"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub disabled: bool,
    pub dismissed: Option<Day>,
    pub rules: BTreeMap<Kind, Preference>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    quiet: BTreeMap<String, Quiet>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preference {
    pub preferred: bool,
    pub hidden: bool,
    pub paused_until: Option<Day>,
    pub rating: Option<Rating>,
    pub follow_up: Option<Day>,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rating {
    Helpful,
    Less,
    Inaccurate,
    Exception,
    Handled,
}

impl Preference {
    pub fn due(&self, day: Day) -> bool {
        self.follow_up
            .is_some_and(|date| (0..7).contains(&day.days_since(date)))
    }
}

#[derive(Clone, Copy)]
pub enum Feedback {
    Rate(Rating),
    FollowUp,
    Prefer,
    Pause,
    Hide,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Quiet {
    Through(Day),
    Until(i64),
}

impl Quiet {
    fn active(self, day: Day, now: i64) -> bool {
        match self {
            Self::Through(end) => end >= day,
            Self::Until(at) => at > now,
        }
    }
}

impl Options {
    pub fn defer(&mut self, item: &Finding, today: Day, now: i64, ignore: bool) {
        self.quiet.retain(|_, q| q.active(today, now));
        let limit = if ignore {
            Quiet::Through(item.until(today).max(today))
        } else {
            Quiet::Until(now.saturating_add(2 * 60 * 60 * 1000))
        };
        self.quiet.insert(item.key(), limit);
    }

    pub fn respond(&mut self, kind: Kind, choice: Feedback, today: Day) {
        let rule = self.rules.entry(kind).or_default();
        match choice {
            Feedback::FollowUp => {
                rule.follow_up = Some(today.plus_days(7));
            }
            Feedback::Rate(rating) => {
                rule.rating = Some(rating);
                rule.follow_up = None;
                let days = match rating {
                    Rating::Exception | Rating::Inaccurate => 7,
                    Rating::Handled => 3,
                    _ => 0,
                };
                if days > 0 {
                    rule.paused_until = Some(today.plus_days(days - 1));
                }
            }
            Feedback::Prefer => rule.preferred = !rule.preferred,
            Feedback::Pause => rule.paused_until = Some(today.plus_days(6)),
            Feedback::Hide => rule.hidden = true,
            Feedback::Reset => {
                self.rules.remove(&kind);
            }
        }
    }
    pub fn ranked<'a>(&self, items: &'a [Finding], today: Day, home: bool) -> Vec<&'a Finding> {
        if self.disabled || (home && self.dismissed == Some(today)) {
            return Vec::new();
        }
        let now = if self.quiet.is_empty() {
            0
        } else {
            clock::foreground_ms();
            clock::now_ms()
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut visible = items
            .iter()
            .filter(|item| {
                let key = item.key();
                if self.quiet.get(&key).is_some_and(|q| q.active(today, now)) || !seen.insert(key) {
                    return false;
                }
                let rule = self.rules.get(&item.kind);
                !rule.is_some_and(|r| r.hidden || r.paused_until.is_some_and(|d| d >= today))
                    && (!home
                        || (rule.is_none_or(|r| r.follow_up.is_none_or(|d| d <= today))
                            && (item.notice || rule.is_some_and(|r| r.preferred || r.due(today)))))
            })
            .collect::<Vec<_>>();
        // Stable order within a tier: only owner feedback can promote a topic.
        visible.sort_by_key(|f| {
            let rule = self.rules.get(&f.kind);
            let rating = rule.and_then(|r| r.rating);
            (
                match f.kind {
                    Kind::MissingMeal => 0,
                    Kind::Goal | Kind::Shortfall | Kind::Valuation => 1,
                    _ if rule.is_some_and(|r| r.due(today) || r.preferred) => 1,
                    _ if f.notice => 2,
                    _ => 3,
                },
                !rule.is_some_and(|r| r.due(today)),
                !rule.is_some_and(|r| r.preferred),
                rating != Some(Rating::Helpful),
                matches!(rating, Some(Rating::Less | Rating::Inaccurate)),
            )
        });
        visible
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    MissingMeal {
        day: Day,
        meal: navi_extensions::TodayMeal,
    },
    Goal {
        id: String,
        revision: u32,
        from: Day,
        through: Day,
    },
    Report(Request),
    Account(String),
    Assets,
    Days,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    /// Descriptive comparisons stay in Insights unless explicitly followed.
    notice: bool,
    pub title: String,
    pub detail: String,
    pub basis: String,
    pub evidence: Vec<(Day, String)>,
    pub target: Target,
}
impl Finding {
    /// Identity never includes amounts: a correction within the same goal
    /// period must not re-notify someone who already handled it.
    pub fn key(&self) -> String {
        match &self.target {
            Target::MissingMeal { day, meal } => format!("meal:{day}:{meal:?}"),
            Target::Goal {
                id, revision, from, ..
            } => format!("goal:{id}:{revision}:{from}"),
            Target::Account(id) => format!("{:?}:{id}", self.kind),
            Target::Report(r) => format!(
                "{:?}:{}",
                self.kind,
                r.spending.merchant.as_deref().unwrap_or("")
            ),
            _ => format!("{:?}", self.kind),
        }
    }
    fn until(&self, today: Day) -> Day {
        match self.target {
            Target::Goal { through, .. } => through,
            Target::MissingMeal { day, .. } => day,
            _ if self.kind == Kind::Budget => Day(today.0.last_of_month()),
            _ => today.plus_days(6),
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Overview {
    pub findings: Vec<Finding>,
    pub profile: Vec<(Kind, String)>,
}
#[derive(Clone, Default)]
struct Daily {
    kcal: Option<i64>,
    protein: Option<i64>,
    weight: Option<i64>,
    sleep: Option<i64>,
    steps: Option<i64>,
    spending: i128,
    logged: bool,
}

// Quote and FX publications belong to asset analysis. Keeping them out
// of the daily record input also avoids a fresh dining query on each tick.
struct AssetSnapshot {
    today: Day,
    zh: bool,
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
}

impl AssetSnapshot {
    fn capture(today: Day, zh: bool) -> Self {
        Self {
            today,
            zh,
            entries: finance::transactions_snapshot(),
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
        }
    }
    fn words<'a>(&self, en: &'a str, zh: &'a str) -> &'a str {
        if self.zh { zh } else { en }
    }
    fn analyze(self) -> Overview {
        let mut output = Overview::default();
        self.cash_and_valuation(&mut output);
        self.closings(&mut output);
        output
    }
}

struct Snapshot {
    today: Day,
    zh: bool,
    entries: Arc<Vec<Transaction>>,
    meals: Arc<BTreeMap<Day, DaySummary>>,
    dining: Option<crate::features::dining::report::Snapshot>,
    wearable: wearable::Days,
    weights: Arc<Vec<Weight>>,
    budget: Option<i64>,
    kcal_goal: Option<i64>,
    kg_goal: Option<i64>,
}

impl Snapshot {
    fn capture(today: Day, zh: bool, goals: (Option<i64>, Option<i64>, Option<i64>)) -> Self {
        Self {
            today,
            zh,
            entries: finance::transactions_snapshot(),
            meals: meals::summaries_snapshot(),
            // If links cannot be read, omit that comparison; never infer from payees.
            dining: crate::features::dining::report::Snapshot::capture(
                today.plus_days(-35),
                today.plus_days(-1),
            )
            .ok(),
            wearable: health_source()
                .as_deref()
                .map(wearable::snapshot_for)
                .unwrap_or_default(),
            weights: weights::snapshot(),
            budget: goals.0,
            kcal_goal: goals.1,
            kg_goal: goals.2,
        }
    }

    fn words<'a>(&self, en: &'a str, zh: &'a str) -> &'a str {
        if self.zh { zh } else { en }
    }
    fn report(&self, group: Dimension, end: Day, length: i32, spending: Spending) -> Target {
        Target::Report(Request {
            reduce_percent: None,
            current: Span {
                from: end.plus_days(1 - length),
                to: end,
            },
            previous: Span {
                from: end.plus_days(1 - 2 * length),
                to: end.plus_days(-length),
            },
            group,
            currency: Currency::CNY,
            spending,
        })
    }

    fn analyze(self) -> Overview {
        let mut output = Overview::default();
        // Finished days only for health: an unfinished day is not a shortfall.
        let mut daily = BTreeMap::new();
        for offset in 1..=35 {
            let day = self.today.plus_days(-offset);
            let mut sample = Daily::default();
            if let Some(m) = self.meals.get(&day).filter(|s| s.coverage.three_meals()) {
                sample.kcal = Some(m.total.kcal.round() as i64);
                sample.protein = Some((m.total.protein * 10.).round() as i64);
            }
            if let Some(w) = self.wearable.get(&day) {
                sample.sleep = w.sleep_seconds.map(i64::from);
                sample.steps = w.steps.map(i64::from);
            }
            if let Ok(i) = self.weights.binary_search_by_key(&day, |w| w.day) {
                sample.weight = Some((self.weights[i].kg * 10.).round() as i64);
            }
            daily.insert(day, sample);
        }
        self.spending(&mut output, &mut daily);
        self.health(&mut output, &daily);
        output
    }
}

// Snapshots are formatted on a worker: use their language and day, not
// reactive device settings from the UI thread.
fn date_label(day: Day, today: Day, zh: bool) -> String {
    use navi_health::recognition::Lang;
    crate::i18n::strings(if zh { Lang::Zh } else { Lang::En })
        .axis_date(day, day.0.year() != today.0.year())
}

fn money(v: i128) -> String {
    crate::i18n::money_format::format_wide(v, Currency::CNY)
}
fn delta(v: i128) -> String {
    format!("{}{}", if v > 0 { "+" } else { "" }, money(v))
}

// The resource cancels superseded work. Its last result remains in memory
// during a reload, but cannot be displayed after an input or grant changes.
fn observe<T: Send + 'static>(
    active: Memo<bool>,
    capture: impl Fn(Day, bool) -> T + 'static,
    analyze: fn(T) -> Overview,
) -> Memo<Overview> {
    let result = nsh_core::element::resource(
        move || {
            active.get().then(|| {
                capture(
                    clock::today(),
                    crate::i18n::s().lang == navi_health::recognition::Lang::Zh,
                )
            })
        },
        move |snapshot, _| async move { blocking(move || analyze(snapshot)).await },
    );
    computed(move || {
        if active.get() && result.state() == nsh_core::element::ResourceState::Ready {
            result.get().unwrap_or_default()
        } else {
            Overview::default()
        }
    })
}

/// Keep the observable inputs narrow: changing a model or typing a message
/// must not start another valuation. Ignore a superseded worker's output.
pub fn watch() -> Memo<Arc<Overview>> {
    watch_when(|| true)
}

pub(crate) fn watch_when(enabled: impl Fn() -> bool + 'static) -> Memo<Arc<Overview>> {
    let active = computed(move || enabled() && !settings::insight_options().disabled);
    let goals = computed(move || {
        if active.get() {
            crate::features::goals::all().unwrap_or_default()
        } else {
            vec![]
        }
    });
    let native = computed(move || personal::native(&goals.get(), clock::today()));
    let meal = computed(move || {
        if active.get() {
            personal::missing(clock::today())
        } else {
            None
        }
    });
    let targets = computed(move || personal::deviations(&goals.get(), clock::today()));
    let records = observe(
        active,
        move |day, zh| Snapshot::capture(day, zh, native.get()),
        Snapshot::analyze,
    );
    let assets = observe(active, AssetSnapshot::capture, AssetSnapshot::analyze);
    computed(move || {
        Arc::new(personal::merged(
            records.get(),
            assets.get(),
            meal.get(),
            targets.get(),
        ))
    })
}

/// Called only by an authorized foreground conversation. Re-evaluate on
/// demand, independent of whether Today or Review is currently mounted.
pub(crate) async fn read(args: &Value) -> Result<Value, String> {
    #[derive(Deserialize)]
    #[serde(default, deny_unknown_fields)]
    #[derive(Default)]
    struct Filter {
        kind: Option<Kind>,
        offset: usize,
    }
    let filter: Filter =
        serde_json::from_value(args.clone()).map_err(|_| "invalid_tool_arguments")?;
    if settings::insight_options().disabled {
        return Ok(json!({"disabled":true}));
    }
    let today = clock::today();
    let goals = crate::features::goals::all()?;
    let zh = crate::i18n::s().lang == navi_health::recognition::Lang::Zh;
    let snapshot = Snapshot::capture(today, zh, personal::native(&goals, today));
    let assets = AssetSnapshot::capture(today, zh);
    let source = health_source();
    let (trends, assets) = blocking(move || (snapshot.analyze(), assets.analyze()))
        .await
        .map_err(|_| "analysis_unavailable")?;
    let options = settings::insight_options();
    if options.disabled
        || source != health_source()
        || goals != crate::features::goals::all()?
        || today != clock::today()
    {
        return Err("analysis_unavailable".into());
    }
    let overview = personal::merged(
        trends,
        assets,
        personal::missing(today),
        personal::deviations(&goals, today),
    );
    let mut rows = options
        .ranked(&overview.findings, today, false)
        .into_iter()
        .filter(|item| filter.kind.is_none_or(|kind| item.kind == kind))
        .skip(filter.offset)
        .take(9)
        .map(|item| {
            let next = match &item.target {
                Target::Goal { id, .. } => json!({"tool":"read_goals","id":id}),
                Target::MissingMeal { day, .. } => {
                    json!({"tool":"find_actions","related":{"kind":"meal","day":day}})
                }
                Target::Assets => json!({"page":"assets"}),
                Target::Account(account) => json!({"account":account}),
                Target::Report(r) => json!({
                    "tool":"analyze_records", "group":r.group,
                    "from":r.current.from, "to":r.current.to,
                    "compare_from":r.previous.from, "compare_to":r.previous.to
                }),
                Target::Days => json!({"tool":"read_records","kind":"timeline"}),
            };
            json!({
                "kind":item.kind, "title":item.title, "detail":item.detail, "basis":item.basis,
                "evidence":item.evidence.iter().take(7).collect::<Vec<_>>(), "next":next,
                "signal":if item.notice {"actionable"} else {"descriptive"}
            })
        })
        .collect::<Vec<_>>();
    let more = rows.len() > 8;
    rows.truncate(8);
    Ok(json!({"as_of":today,"insights":rows,"next_offset":more.then(||filter.offset+8)}))
}
