//! Only fixed-size query definitions cross the model boundary. The native
//! projection records the actual range and keeps gaps in daily series.
use super::*;
use crate::features::{
    goals::{self, Goal, Progress, State},
    metrics::{Metric, Point, Sample, Spec, Windows},
};
use navi_health::review::WeekStart;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Period {
    RollingDays { days: u16 },
    CurrentWeek,
    CurrentMonth,
    LastWeek,
    LastMonth,
    Dates { from: Day, to: Day },
}

impl Period {
    pub const MONTH: Self = Self::RollingDays { days: 30 };
    pub fn valid(self) -> bool {
        match self {
            Self::RollingDays { days } => {
                (1..=crate::features::metrics::MAX_REPORT_DAYS as u16).contains(&days)
            }
            Self::Dates { from, to } => {
                from <= to && to.days_since(from) < crate::features::metrics::MAX_REPORT_DAYS
            }
            _ => true,
        }
    }
    pub fn spans(self, day: Day, week: WeekStart) -> Result<Spans, String> {
        match self {
            Self::RollingDays { days } => Spans::rolling(day, i32::from(days)),
            Self::Dates { from, to } => Spans::interval(Span { from, to }, day),
            Self::CurrentWeek | Self::LastWeek | Self::CurrentMonth | Self::LastMonth => {
                let period = if matches!(self, Self::CurrentWeek | Self::LastWeek) {
                    "week"
                } else {
                    "month"
                };
                let back = usize::from(matches!(self, Self::LastWeek | Self::LastMonth));
                Spans::parse(&json!({"period":period,"back":back}), day, week)
            }
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::RollingDays { days: 1 } => copy("Today", "今天"),
            Self::RollingDays { days } => {
                format!("{} {days} {}", copy("Last", "近"), copy("days", "天"))
            }
            Self::CurrentWeek => copy("This week", "本周"),
            Self::LastWeek => copy("Last week", "上周"),
            Self::CurrentMonth => copy("This month", "本月"),
            Self::LastMonth => copy("Last month", "上月"),
            Self::Dates { from, to } => Span { from, to }.label(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Display {
    #[default]
    Metric,
    Trend,
    Comparison,
    Table,
    Insight,
}

impl Display {
    pub fn valid(self, specs: &[Spec]) -> bool {
        let sequence = matches!(self, Self::Trend | Self::Table);
        (1..=4).contains(&specs.len())
            && (!sequence || specs.len() == 1)
            && specs.iter().enumerate().all(|(i, s)| {
                s.valid() && !specs[..i].contains(s) && (!sequence || s.metric.daily())
            })
    }
    fn compares(self) -> bool {
        matches!(self, Self::Comparison | Self::Insight)
    }
    fn series(self, span: Span) -> Option<Span> {
        matches!(self, Self::Trend | Self::Table).then(|| Span {
            from: span.from.max(span.to.plus_days(-89)),
            to: span.to,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub point: Point,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<Option<Sample>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

impl Observation {
    fn capture(spec: &Spec, style: Display, spans: &Spans, windows: &mut Windows) -> Self {
        let provider = spec.provider();
        if !spec.available() {
            return Self {
                point: Point::unavailable(),
                previous: None,
                values: vec![],
                provider,
            };
        }
        let point = windows.point(spans.current, spec);
        let previous = style
            .compares()
            .then(|| windows.point(spans.previous, spec));
        let values = style
            .series(spans.current)
            .and_then(|span| windows.get(span, spec).series(spec).ok())
            .unwrap_or_default();
        Self {
            point,
            previous,
            values,
            provider,
        }
    }

    pub fn allowed(&self, spec: &Spec) -> bool {
        spec.available() && self.provider == spec.provider()
    }

    fn valid(&self, spec: &Spec, style: Display, spans: &Spans) -> bool {
        let unit = spec.unit();
        let missing = matches!(
            self.point.evidence,
            crate::features::metrics::Evidence::Unavailable
        );
        self.point.valid(unit)
            && self
                .provider
                .as_ref()
                .is_none_or(|v| !v.is_empty() && v.len() <= 128)
            && match (&self.previous, style.compares()) {
                (Some(point), true) => point.valid(unit),
                (None, true) => missing,
                (None, false) => true,
                _ => false,
            }
            && match style.series(spans.current) {
                None => self.values.is_empty(),
                Some(span) => {
                    (missing && self.values.is_empty())
                        || (self.values.len() == span.days() as usize
                            && self
                                .values
                                .iter()
                                .flatten()
                                .all(|v| v.scaled(unit).is_some()))
                }
            }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub goal: Goal,
    pub progress: Option<Progress>,
    pub provider: Option<String>,
}

impl Checkpoint {
    pub fn allowed(&self, goals: &[Goal]) -> bool {
        let spec = &self.goal.plan.spec;
        spec.available()
            && spec.provider() == self.provider
            && goals.iter().any(|g| {
                g.id == self.goal.id && g.plan.state != State::Archived && g.plan.spec == *spec
            })
    }
    fn valid(&self, id: &str, day: Day, week: WeekStart) -> bool {
        let goal = &self.goal;
        let plan = &goal.plan;
        goal.id == id
            && goal.valid()
            && plan.state != State::Archived
            && self
                .provider
                .as_ref()
                .is_none_or(|s| !s.is_empty() && s.len() <= 128)
            && self.progress.as_ref().is_none_or(|p| {
                goal.span(day, week) == Some(p.span)
                    && p.point.valid(plan.spec.unit())
                    && goal.measure(p.span, p.point.clone()) == *p
            })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Snapshot {
    Metrics(Vec<Observation>),
    Progress(Option<Box<Checkpoint>>),
}

impl Snapshot {
    pub fn capture(
        tile: &Tile,
        spans: &Spans,
        day: Day,
        goals: &[Goal],
        windows: &mut Windows,
    ) -> Option<Self> {
        match tile {
            Tile::Metrics { readings, style } => Some(Self::Metrics(
                readings
                    .iter()
                    .map(|s| Observation::capture(s, *style, spans, windows))
                    .collect(),
            )),
            Tile::Progress { goal_id } => {
                let item = goals.iter().find(|g| {
                    &g.id == goal_id && g.plan.state != State::Archived && g.plan.spec.available()
                });
                Some(Self::Progress(item.map(|g| {
                    Box::new(Checkpoint {
                        goal: g.clone(),
                        progress: g.progress_in(day, windows),
                        provider: g.plan.spec.provider(),
                    })
                })))
            }
            _ => None,
        }
    }
    pub fn valid(&self, tile: &Tile, spans: &Spans, day: Day, week: WeekStart) -> bool {
        match (self, tile) {
            (Self::Metrics(rows), Tile::Metrics { readings, style }) => {
                rows.len() == readings.len()
                    && rows
                        .iter()
                        .zip(readings)
                        .all(|(r, s)| r.valid(s, *style, spans))
            }
            (Self::Progress(item), Tile::Progress { goal_id }) => {
                item.as_ref().is_none_or(|v| v.valid(goal_id, day, week))
            }
            _ => false,
        }
    }
    pub fn fact(&self, tile: &Tile, spans: &Spans, name: &str) -> Option<String> {
        match (self, tile) {
            (Self::Metrics(rows), Tile::Metrics { readings, .. }) => {
                let (index, field) = match name.split_once('.') {
                    None => (0, name),
                    Some((i, key)) => (i.parse::<usize>().ok()?.checked_sub(1)?, key),
                };
                let spec = readings.get(index)?;
                let row = rows.get(index)?;
                if !row.allowed(spec) {
                    return None;
                }
                match field {
                    "current" => Some(row.point.display(spec.unit())),
                    "previous" => Some(row.previous.as_ref()?.display(spec.unit())),
                    "coverage" => row.point.note(spans.current),
                    _ => None,
                }
            }
            (Self::Progress(Some(p)), Tile::Progress { .. }) if p.allowed(&goals::all().ok()?) => {
                match name {
                    "current" => Some(p.progress.as_ref()?.point.display(p.goal.plan.spec.unit())),
                    "target" => Some(p.goal.plan.target()),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    pub fn facts(&self, key: &str, tile: &Tile, spans: &Spans) -> Value {
        match (self, tile) {
            (Self::Metrics(rows), Tile::Metrics { readings, .. }) => {
                let metrics = rows.iter().zip(readings).enumerate().map(|(i,(row,spec))| {
                    let unit = spec.unit();
                    let previous = row.previous.as_ref();
                    json!({
                        "key":format!("{key}.{}",i+1),
                        "reading":spec,
                        "current":row.point.display(unit),
                        "coverage":row.point.note(spans.current),
                        "previous":previous.map(|v|v.display(unit)),
                        "comparable":previous.is_some_and(|v|row.point.comparable(v,spans.current,spans.previous))
                    })
                }).collect::<Vec<_>>();
                json!({"key":key,"period":spans.current.json(),"metrics":metrics})
            }
            (Self::Progress(Some(p)), Tile::Progress { .. }) => json!({
                "key":key, "title":p.goal.plan.label(), "target":p.goal.plan.target(),
                "status":p.goal.plan.state, "period":p.progress.as_ref().map(|v|v.span.json()),
                "current":p.progress.as_ref().map(|v|v.point.display(p.goal.plan.spec.unit()))
            }),
            _ => json!({"key":key,"unavailable":true}),
        }
    }
}

pub fn selected_week(sunday: bool) -> WeekStart {
    if sunday {
        WeekStart::Sunday
    } else {
        WeekStart::Monday
    }
}

pub fn wearable(group: Dimension) -> bool {
    matches!(
        group,
        Dimension::Steps | Dimension::Sleep | Dimension::Paired
    )
}

pub fn health_provider() -> Option<String> {
    Spec::new(Metric::Steps).provider()
}
