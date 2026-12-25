//! Deterministic analysis, evidence versions and report scope.
use super::*;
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
    Protein,
    Weight,
    Steps,
    Sleep,
    Paired,
}
impl Dimension {
    pub const ALL: [Self; 12] = [
        Self::Category,
        Self::Merchant,
        Self::Weekday,
        Self::Day,
        Self::Account,
        Self::Repeat,
        Self::Nutrition,
        Self::Protein,
        Self::Weight,
        Self::Steps,
        Self::Sleep,
        Self::Paired,
    ];
    /// Localize only at presentation. The key also selects evidence and must
    /// not depend on the language in which the snapshot was first rendered.
    pub fn group_label(self, key: &str) -> String {
        match (self, key) {
            (_, "") => copy("Unspecified", "未填写"),
            (Self::Category, key) => Account::parse(key)
                .map(|a| crate::features::records::record_labels::category_label(&a))
                .unwrap_or_else(|_| key.to_owned()),
            (Self::Weekday, "weekend") => copy("Weekend", "周末"),
            (Self::Weekday, "weekday") => copy("Weekdays", "工作日"),
            _ => key.to_owned(),
        }
    }
    pub fn title(self) -> String {
        match self {
            Self::Category => copy("Spending by category", "分类支出"),
            Self::Merchant => copy("Spending by merchant", "商家支出"),
            Self::Weekday => copy("Weekday vs weekend", "工作日与周末"),
            Self::Day => copy("Daily spending", "每日支出"),
            Self::Account => copy("Spending by account", "账户支出"),
            Self::Repeat => copy("Repeat merchants", "多次消费的商家"),
            Self::Nutrition => copy("Daily intake", "日均摄入"),
            Self::Protein => copy("Daily protein", "日均蛋白质"),
            Self::Weight => copy("Average weight", "平均体重"),
            Self::Steps => copy("Daily steps", "日均步数"),
            Self::Sleep => copy("Average sleep", "平均睡眠"),
            Self::Paired => copy("Intake on days with sleep data", "有睡眠记录日的摄入"),
        }
    }
    /// One group per calendar day, suitable for a dated trend.
    pub fn daily(self) -> bool {
        matches!(
            self,
            Self::Day | Self::Nutrition | Self::Protein | Self::Weight | Self::Steps | Self::Sleep
        )
    }

    pub fn health(self) -> bool {
        matches!(
            self,
            Self::Nutrition
                | Self::Sleep
                | Self::Paired
                | Self::Steps
                | Self::Protein
                | Self::Weight
        )
    }
}
/// The same scope travels through a report, a follow-up and a saved routine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spending {
    pub filter: String,
    pub exclude: String,
    pub omit_largest: bool,
    pub category: Option<Account>,
    pub merchant: Option<String>,
}

impl Spending {
    pub fn from_args(args: &Value) -> Result<Self, String> {
        let string = |key: &str| -> Result<String, String> {
            match args.get(key) {
                Some(Value::String(s)) => Ok(s.trim().into()),
                None => Ok(String::new()),
                _ => Err("invalid_tool_arguments".into()),
            }
        };
        Ok(Self {
            filter: string("filter")?,
            exclude: string("exclude")?,
            omit_largest: match args.get("omit_largest") {
                Some(Value::Bool(b)) => *b,
                None => false,
                _ => return Err("invalid_tool_arguments".into()),
            },
            category: None,
            merchant: None,
        })
    }
    pub(super) fn valid(&self, currency: Currency) -> bool {
        self.filter.len() <= 300
            && self.exclude.len() <= 300
            && self
                .merchant
                .as_ref()
                .is_none_or(|s| !s.is_empty() && s.trim() == s && s.len() <= 1024)
            && self
                .category
                .as_ref()
                .is_none_or(|a| a.kind() == AccountKind::Expenses && a.currency() == currency)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub current: Span,
    pub previous: Span,
    pub currency: Currency,
    pub group: Dimension,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduce_percent: Option<u8>,
    #[serde(flatten)]
    pub spending: Spending,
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
            Dimension::Steps => {
                format!("{} {}", self.value / self.count as i64, copy("steps", "步"))
            }
            Dimension::Weight => {
                format!(
                    "{:.1} kg",
                    ((self.value as f64 / self.count as f64).round() / 10.)
                )
            }
            Dimension::Protein => {
                format!(
                    "{:.1} g",
                    ((self.value as f64 / self.count as f64).round() / 10.)
                )
            }
            Dimension::Sleep => format!("{} min", self.value / self.count as i64 / 60),
            Dimension::Nutrition | Dimension::Paired => format!(
                "{} kcal",
                (self.value as f64 / self.count as f64).round() as i64
            ),
            _ => crate::i18n::money_format::format(self.value, request.currency),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    #[serde(rename = "name")]
    pub key: String,
    pub now: Total,
    pub before: Total,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Block {
    Comparison,
    Trend,
    Groups,
    Nutrients,
    Drivers,
    Scenario,
}

impl Block {
    pub const ALL: [Self; 6] = [
        Self::Comparison,
        Self::Trend,
        Self::Groups,
        Self::Nutrients,
        Self::Drivers,
        Self::Scenario,
    ];

    pub fn valid(blocks: &[Self]) -> bool {
        blocks.len() <= Self::ALL.len()
            && blocks
                .iter()
                .enumerate()
                .all(|(i, b)| !blocks[..i].contains(b))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nutrition: Option<Nutrition>,
    pub request: Request,
    pub now: Total,
    pub before: Total,
    pub groups: Vec<Group>,
    pub group_count: usize,
    /// Fingerprint of the exact matched identities and their source values.
    #[serde(default)]
    pub revision: Option<[u8; 32]>,
    #[serde(default)]
    pub leader: Option<Focus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Focus {
    Category(Account),
    Merchant(String),
}

impl Focus {
    pub fn label(&self) -> String {
        match self {
            Self::Category(account) => {
                crate::features::records::record_labels::category_label(account)
            }
            Self::Merchant(name) => name.clone(),
        }
    }
    pub(super) fn apply(&self, spending: &mut Spending) {
        match self {
            Self::Category(account) => spending.category = Some(account.clone()),
            Self::Merchant(name) => spending.merchant = Some(name.clone()),
        }
    }
}

#[derive(Clone)]
pub struct Evidence {
    pub day: Day,
    pub id: Option<String>,
    pub label: String,
    pub named: bool,
    pub value: i64,
    pub key: String,
    pub category: Option<Account>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Exhibit {
    Actions(Vec<crate::app::actions::Shortcut>),
    Portfolio(Box<Portfolio>),
    Skill(skills::Skill),
    SkillChange(Box<skills::Change>),
    View(views::Board),
    Report(Report),
    HealthOverview(Report),
    Edit(Edit),
    Reminder(Box<ReminderCard>),
    Goals(goals::Card),
}
impl Evidence {
    fn daily(day: Day, value: i64, key: String) -> Self {
        Self {
            day,
            value,
            key,
            id: None,
            category: None,
            named: false,
            label: day.to_string(),
        }
    }
}
impl Report {
    pub(super) fn valid(&self) -> bool {
        Block::valid(&self.blocks)
            && self.request.valid()
            && self.groups.len() <= 20
            && self.group_count >= self.groups.len()
            && self.groups.iter().all(|g| g.key.len() <= 1024)
    }
}
impl Exhibit {
    pub fn valid(&self) -> bool {
        match self {
            Self::Portfolio(p) => p.valid(),
            Self::Report(r) | Self::HealthOverview(r) => r.valid(),
            Self::SkillChange(c) => c.valid(),
            Self::View(v) => v.valid(),
            Self::Skill(skill) => skill.valid(),
            Self::Actions(items) => crate::app::actions::valid(items),
            Self::Edit(edit) => edit.valid(),
            Self::Reminder(card) => card.valid(),
            Self::Goals(card) => card.valid(),
        }
    }
}

/// Commit the source identities *and* values to a fixed-size revision.
/// Two edits with offsetting amounts must still invalidate a historical report.
#[derive(Default)]
struct SourceRevision(sha2::Sha256);
impl SourceRevision {
    fn add(&mut self, source: impl Serialize) -> Result<(), String> {
        use sha2::Digest;
        let bytes = serde_json::to_vec(&source).map_err(|_| "analysis_source")?;
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
        Ok(())
    }
    fn bind(&mut self, group: Dimension, rows: &[Evidence]) -> Result<(), String> {
        self.add(rows.len())?;
        if group.health() {
            let observations = wearable::snapshot();
            let device = matches!(
                group,
                Dimension::Sleep | Dimension::Paired | Dimension::Steps
            );
            if device && !rows.is_empty() {
                self.add(wearable::selected_source())?;
            }
            for row in rows {
                self.add(row.day)?;
                if device {
                    self.add(observations.get(&row.day))?;
                }
                if matches!(
                    group,
                    Dimension::Paired | Dimension::Nutrition | Dimension::Protein
                ) {
                    self.add(meals::on(row.day))?;
                }
                if group == Dimension::Weight {
                    let w =
                        crate::features::health::weights::on(row.day).ok_or("analysis_source")?;
                    self.add((w.kg, w.logged_at_ms, w.occurrence))?;
                }
            }
        } else {
            let ids = rows
                .iter()
                .filter_map(|r| r.id.as_deref())
                .collect::<std::collections::HashSet<_>>();
            let snapshot = finance::transactions_snapshot();
            let mut matched = snapshot
                .iter()
                .filter(|t| ids.contains(t.id.as_str()))
                .collect::<Vec<_>>();
            matched.sort_unstable_by_key(|t| &t.id);
            for entry in matched {
                self.add(entry)?;
            }
        }
        Ok(())
    }
    fn finish(self) -> [u8; 32] {
        use sha2::Digest;
        self.0.finalize().into()
    }
}

pub(super) fn periods(args: &Value) -> Result<Spans, String> {
    Spans::parse(args, clock::today(), crate::i18n::s().week_start())
}
impl Request {
    pub(super) fn valid(&self) -> bool {
        [self.current, self.previous].iter().all(|s| {
            s.from <= s.to && s.to.days_since(s.from) < crate::features::metrics::MAX_REPORT_DAYS
        }) && self.previous.to < self.current.from
            && self
                .reduce_percent
                .is_none_or(|pct| !self.group.health() && (1..=100).contains(&pct))
            && self.spending.valid(self.currency)
            && (!self.group.health() || self.spending == Spending::default())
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
            reduce_percent: args
                .get("reduce_percent")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|_| "invalid_tool_arguments")?,
            currency: Currency::parse(args["currency"].as_str().unwrap_or("CNY"))
                .ok_or("invalid_currency")?,
            spending: Spending::from_args(args)?,
        };
        if !request.valid() {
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
                    let (value, key) = if self.group == Dimension::Steps {
                        (i64::from(observations.get(&day)?.steps?), day.to_string())
                    } else if self.group == Dimension::Weight {
                        (
                            (crate::features::health::weights::on(day)?.kg * 10.0).round() as i64,
                            day.to_string(),
                        )
                    } else if self.group == Dimension::Sleep {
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
                        (
                            if self.group == Dimension::Protein {
                                (meal.total.protein * 10.0).round() as i64
                            } else {
                                meal.total.kcal.round() as i64
                            },
                            key,
                        )
                    };
                    Some(Evidence::daily(day, value, key))
                })
                .collect();
        }
        self.money_rows(&finance::transactions_snapshot(), span)
    }

    fn money_rows(&self, entries: &[Transaction], span: Span) -> Vec<Evidence> {
        let mut rows = Vec::new();
        let scope = navi_finance::review::scope::ExpenseScope {
            dates: span.from.0..=span.to.0,
            currency: self.currency,
            filter: &self.spending.filter,
            exclude: &self.spending.exclude,
            omit_largest: self.spending.omit_largest,
            merchant: self.spending.merchant.as_deref(),
            category: self.spending.category.as_ref(),
        };
        for entry in scope.select(entries, |a| {
            crate::features::records::record_labels::category_label_for(
                a,
                navi_health::recognition::Lang::En,
            )
        }) {
            let t = entry.transaction;
            let day = Day(t.at.date());
            let merchant = t.payee.trim();
            let mut parts = BTreeMap::new();
            for (account, value) in entry.parts {
                let key = match self.group {
                    Dimension::Category => account.to_string(),
                    Dimension::Weekday => {
                        if day.0.weekday().to_monday_one_offset() > 5 {
                            "weekend".into()
                        } else {
                            "weekday".into()
                        }
                    }
                    Dimension::Day => day.to_string(),
                    Dimension::Account => entry.accounts.clone(),
                    _ => merchant.to_owned(),
                };
                let category = (self.group == Dimension::Category
                    || self.spending.category.is_some())
                .then(|| account.clone());
                let amount = parts.entry((key, category)).or_insert(0i128);
                *amount += i128::from(value);
            }
            for ((key, category), value) in parts {
                let value = navi_finance::money::saturate(value);
                rows.push(Evidence {
                    day,
                    id: Some(t.id.clone()),
                    category,
                    named: !merchant.is_empty(),
                    label: if merchant.is_empty() {
                        self.group.group_label(&key)
                    } else {
                        merchant.into()
                    },
                    value,
                    key,
                });
            }
        }

        rows
    }

    pub fn calculate(&self) -> Result<Report, String> {
        if !self.valid() {
            return Err("invalid_date".into());
        }
        self.summarize(&self.evidence())
    }
    pub(super) fn evidence(&self) -> [Vec<Evidence>; 2] {
        [self.rows(self.current), self.rows(self.previous)]
    }
    pub(super) fn summarize(&self, rows: &[Vec<Evidence>; 2]) -> Result<Report, String> {
        let nutrition = (self.group == Dimension::Nutrition)
            .then(|| Nutrition::capture(self.current))
            .flatten();
        self.summarize_rows(rows, nutrition)
    }

    // Reuse the two domain summaries already returned to the model. Bind
    // evidence to the original meals, just like any other local report.
    pub(super) fn intake_report(
        spans: Spans,
        now: navi_health::review::Intake,
        prior: navi_health::review::Intake,
    ) -> Result<Report, String> {
        let request = Request {
            group: Dimension::Nutrition,
            current: spans.current,
            previous: spans.previous,
            currency: Currency::CNY,
            reduce_percent: None,
            spending: Spending::default(),
        };
        let rows = |period: Span, intake: navi_health::review::Intake| {
            intake
                .kcal
                .into_iter()
                .enumerate()
                .rev()
                .filter_map(|(i, kcal)| {
                    let day = period.from.plus_days(i as i32);
                    Some(Evidence::daily(day, kcal?.round() as i64, day.to_string()))
                })
                .collect()
        };
        let nutrition = now
            .logged_average
            .map(|n| Nutrition::average(spans.current, n));
        request.summarize_rows(
            &[rows(spans.current, now), rows(spans.previous, prior)],
            nutrition,
        )
    }

    fn summarize_rows(
        &self,
        rows: &[Vec<Evidence>; 2],
        nutrition: Option<Nutrition>,
    ) -> Result<Report, String> {
        let mut groups = BTreeMap::<String, (Total, Total)>::new();
        let mut by_category = BTreeMap::<Account, i128>::new();
        let mut version = SourceRevision::default();
        let mut sum = |rows: &[Evidence], prior| -> Result<Total, String> {
            let mut sum = Total::default();
            let mut ids = std::collections::HashSet::new();
            version.bind(self.group, rows)?;
            for row in rows {
                if !prior && let Some(category) = &row.category {
                    *by_category.entry(category.clone()).or_default() += i128::from(row.value);
                }
                let pair = groups.entry(row.key.clone()).or_default();
                let total = if prior { &mut pair.1 } else { &mut pair.0 };
                total.add(row.value)?;
                sum.add(row.value)?;
                if let Some(id) = &row.id
                    && !ids.insert(id)
                {
                    sum.count -= 1;
                }
            }
            Ok(sum)
        };
        let now = sum(&rows[0], false)?;
        let before = sum(&rows[1], true)?;
        let mut groups = groups
            .into_iter()
            .filter(|(key, (a, b))| {
                self.group != Dimension::Repeat || (!key.is_empty() && a.count.max(b.count) >= 2)
            })
            .map(|(key, (now, before))| Group { key, now, before })
            .collect::<Vec<_>>();
        if self.group.daily() {
            groups.retain(|g| g.now.count != 0);
            groups.sort_by(|a, b| b.key.cmp(&a.key));
        } else {
            groups.sort_by_key(|g| {
                std::cmp::Reverse((i128::from(g.now.value) - i128::from(g.before.value)).abs())
            });
        }
        // Compute the winner over the entire population, before the display
        // cap. Ties break on the stable account key or exact payee name.
        let leader = match self.group {
            Dimension::Category => by_category
                .into_iter()
                .filter(|(_, v)| *v > 0)
                .max_by_key(|(_, v)| *v)
                .map(|(account, _)| Focus::Category(account)),
            Dimension::Merchant => groups
                .iter()
                .filter(|g| g.now.value > 0 && !g.key.is_empty())
                .max_by_key(|g| (g.now.value, &g.key))
                .map(|g| Focus::Merchant(g.key.clone())),
            _ => None,
        };
        let group_count = groups.len();
        groups.truncate(20);
        Ok(Report {
            blocks: Vec::new(),
            nutrition,
            request: self.clone(),
            now,
            before,
            groups,
            group_count,
            leader,
            revision: Some(version.finish()),
        })
    }
}
