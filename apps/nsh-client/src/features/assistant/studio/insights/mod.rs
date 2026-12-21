//! Foreground-only insights. The worker receives immutable domain snapshots,
//! never an assistant transcript, model profile or network client.
use super::*;
use crate::features::health::weights;
use navi_finance::{currency::FxRate, holdings::Book};
use navi_health::{meal::DaySummary, weight::records::Weight};

mod health;
mod spending;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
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

impl Options {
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
        let mut visible = items
            .iter()
            .filter(|item| {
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

struct Snapshot {
    today: Day,
    zh: bool,
    entries: Arc<Vec<Transaction>>,
    book: Arc<Book>,
    rates: Arc<Vec<FxRate>>,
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
            book: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
            meals: meals::summaries_snapshot(),
            // If links cannot be read, omit that comparison; never infer from payees.
            dining: crate::features::dining::report::Snapshot::capture(
                today.plus_days(-35),
                today.plus_days(-1),
            )
            .ok(),
            wearable: wearable::snapshot(),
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

fn money(v: i128) -> String {
    crate::i18n::money_format::format_wide(v, Currency::CNY)
}
fn delta(v: i128) -> String {
    format!("{}{}", if v > 0 { "+" } else { "" }, money(v))
}

/// Keep the observable inputs narrow: changing a model or typing a message
/// must not start another valuation. Ignore a superseded worker's output.
pub fn watch() -> Signal<Arc<Overview>> {
    watch_when(|| true)
}

pub(crate) fn watch_when(enabled: impl Fn() -> bool + 'static) -> Signal<Arc<Overview>> {
    let result = signal(Arc::new(Overview::default()));
    let generation = signal(0_u64);
    let goals = computed(|| {
        (
            finance::monthly_budget(),
            settings::goal().map(|v| v.round() as i64),
            settings::goal_kg().map(|v| (v * 10.).round() as i64),
        )
    });
    let disabled = computed(|| settings::insight_options().disabled);
    effect(move || {
        let version = generation.get_untracked() + 1;
        generation.set(version);
        result.set(Arc::new(Overview::default()));
        if !enabled() || disabled.get() {
            return;
        }
        let snapshot = Snapshot::capture(
            clock::today(),
            crate::i18n::s().lang == navi_health::recognition::Lang::Zh,
            goals.get(),
        );
        spawn(async move {
            if let Ok(overview) = blocking(move || snapshot.analyze()).await
                && generation.get_untracked() == version
            {
                result.set(Arc::new(overview));
            }
        });
    });
    result
}
