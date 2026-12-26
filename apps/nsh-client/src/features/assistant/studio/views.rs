//! A generated layout carries queries, not executable UI or model-supplied facts.
//! The conversation keeps a snapshot; Today keeps just the moving queries.
use super::*;
mod metrics;
use crate::features::metrics::Spec;
pub(crate) use metrics::{
    Checkpoint, Display, Observation, Period, Snapshot, health_provider, wearable,
};
use navi_health::review::WeekStart;
pub const MAX_SAVED: usize = 24;

pub const MAX_BLOCKS: usize = 6;
const KEYS: [&str; MAX_BLOCKS] = ["a", "b", "c", "d", "e", "f"];

impl Request {
    pub fn reading_title(&self) -> String {
        if self.group == Dimension::Day {
            copy("Total spending", "支出合计")
        } else {
            self.group.title()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Metric,
    Comparison,
    Breakdown,
    Ranking,
    Trend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub group: Dimension,
    pub days: u16,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub currency: Currency,
    #[serde(default)]
    pub filter: String,
    #[serde(default)]
    pub exclude: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Tile {
    Reading(Reading),
    Metrics {
        readings: Vec<Spec>,
        #[serde(default)]
        style: Display,
    },
    Progress {
        goal_id: String,
    },
    Ask {
        label: String,
        prompt: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<Period>,
    pub blocks: Vec<Tile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub layout: Layout,
    pub day: Day,
    pub reports: Vec<Option<Report>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snapshots: Vec<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sunday: bool,
}

fn label(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

impl Reading {
    fn valid(&self) -> bool {
        (1..=crate::features::metrics::MAX_REPORT_DAYS as u16).contains(&self.days)
            && (self.style != Style::Ranking || !self.group.daily())
            && (self.style != Style::Trend || (self.days > 1 && self.group.daily()))
            && (!self.group.health() || (self.filter.is_empty() && self.exclude.is_empty()))
            && [&self.filter, &self.exclude]
                .into_iter()
                .all(|s| s.is_empty() || label(s, 75))
    }

    fn request(
        &self,
        day: Day,
        period: Option<Period>,
        week: WeekStart,
    ) -> Result<Request, String> {
        let spans = period
            .unwrap_or(Period::RollingDays { days: self.days })
            .spans(day, week)?;
        Ok(Request {
            current: spans.current,
            previous: spans.previous,
            group: self.group,
            currency: self.currency,
            reduce_percent: None,
            spending: Spending {
                filter: self.filter.clone(),
                exclude: self.exclude.clone(),
                ..Default::default()
            },
        })
    }
}

impl Layout {
    fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.blocks.iter().filter_map(|tile| match tile {
            Tile::Reading(r) => Some(r),
            _ => None,
        })
    }

    pub(crate) fn valid_title(&self) -> bool {
        label(&self.title, 60)
    }

    pub fn valid(&self) -> bool {
        self.valid_title()
            && (1..=KEYS.len()).contains(&self.blocks.len())
            && self.period.is_none_or(Period::valid)
            && self.blocks.iter().any(|t| !matches!(t, Tile::Ask { .. }))
            && self.blocks.iter().all(|block| match block {
                Tile::Reading(r) => r.valid(),
                Tile::Metrics { readings, style } => style.valid(readings),
                Tile::Progress { goal_id } => label(goal_id, 160),
                Tile::Ask {
                    label: name,
                    prompt,
                } => {
                    label(name, 48)
                        && !prompt.trim().is_empty()
                        && prompt.chars().count() <= 1000
                        && !prompt.chars().any(|c| c.is_control() && c != '\n')
                }
            })
    }

    pub fn default_period(&self) -> Period {
        self.period.unwrap_or_else(|| {
            self.readings()
                .next()
                .map_or(Period::MONTH, |r| Period::RollingDays { days: r.days })
        })
    }

    pub fn render(&self, day: Day) -> Result<Board, String> {
        if !self.valid() {
            return Err("invalid_view".into());
        }
        let week = crate::i18n::s().week_start();
        let spans = self.default_period().spans(day, week)?;
        let provider = self
            .readings()
            .any(|r| wearable(r.group))
            .then(health_provider)
            .flatten();
        let reports = self
            .readings()
            .map(|r| {
                if wearable(r.group) && provider.is_none() {
                    return None;
                }
                r.request(day, self.period, week)
                    .and_then(|req| req.calculate())
                    .ok()
            })
            .collect();
        let goals = if self
            .blocks
            .iter()
            .any(|t| matches!(t, Tile::Progress { .. }))
        {
            crate::features::goals::all().unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut windows = crate::features::metrics::Windows::default();
        let snapshots = self
            .blocks
            .iter()
            .filter_map(|t| Snapshot::capture(t, &spans, day, &goals, &mut windows))
            .collect();
        Ok(Board {
            layout: self.clone(),
            day,
            reports,
            snapshots,
            provider,
            sunday: week == WeekStart::Sunday,
        })
    }
}

impl Board {
    pub fn spans(&self) -> Result<Spans, String> {
        self.layout
            .default_period()
            .spans(self.day, metrics::selected_week(self.sunday))
    }

    pub fn valid(&self) -> bool {
        if !self.layout.valid() {
            return false;
        }
        let week = metrics::selected_week(self.sunday);
        let Ok(spans) = self.spans() else {
            return false;
        };
        let snapshots = || {
            self.layout
                .blocks
                .iter()
                .filter(|t| matches!(t, Tile::Metrics { .. } | Tile::Progress { .. }))
        };
        self.layout.readings().count() == self.reports.len()
            && self
                .provider
                .as_ref()
                .is_none_or(|v| !v.is_empty() && v.len() <= 128)
            && self.layout.readings().zip(&self.reports).all(|(tile, r)| {
                r.as_ref().is_none_or(|report| {
                    report.valid()
                        && report.blocks.is_empty()
                        && tile
                            .request(self.day, self.layout.period, week)
                            .is_ok_and(|req| req == report.request)
                })
            })
            && snapshots().count() == self.snapshots.len()
            && snapshots()
                .zip(&self.snapshots)
                .all(|(tile, s)| s.valid(tile, &spans, self.day, week))
    }

    fn blocks(&self) -> impl Iterator<Item = (&Tile, ValueBlock<'_>)> {
        let mut reports = self.reports.iter();
        let mut snapshots = self.snapshots.iter();
        self.layout.blocks.iter().filter_map(move |tile| {
            let value = match tile {
                Tile::Reading(_) => ValueBlock::Report(reports.next()?.as_ref()),
                Tile::Metrics { .. } | Tile::Progress { .. } => {
                    ValueBlock::Snapshot(snapshots.next()?)
                }
                Tile::Ask { .. } => return None,
            };
            Some((tile, value))
        })
    }

    pub(super) fn fact(&self, key: &str) -> Option<String> {
        let (index, name) = key.split_once('.')?;
        let (tile, value) = self.blocks().nth(KEYS.iter().position(|k| *k == index)?)?;
        match value {
            ValueBlock::Report(Some(r))
                if !wearable(r.request.group)
                    || (self.provider.is_some() && self.provider == health_provider()) =>
            {
                r.fact(name)
            }
            ValueBlock::Snapshot(row) => row.fact(tile, &self.spans().ok()?, name),
            _ => None,
        }
    }
}

enum ValueBlock<'a> {
    Report(Option<&'a Report>),
    Snapshot(&'a Snapshot),
}

pub fn compose(session: &str, args: &Value) -> Result<Value, String> {
    let layout: Layout = serde_json::from_value(args.clone()).map_err(|_| "invalid_view")?;
    let board = layout.render(clock::today())?;
    let spans = board.spans()?;
    let facts = KEYS
        .iter()
        .zip(board.blocks())
        .map(|(key, (tile, block))| match block {
            ValueBlock::Report(Some(r)) => json!({
                "key":key, "group":r.request.group,
                "from":r.request.current.from, "to":r.request.current.to,
                "current":r.now.figure(&r.request), "previous":r.before.figure(&r.request),
                "coverage":r.fact("coverage")
            }),
            ValueBlock::Report(None) => json!({"key":key, "unavailable":true}),
            ValueBlock::Snapshot(row) => row.facts(key, tile, &spans),
        })
        .collect::<Vec<_>>();
    append_overview(running(session)?, Exhibit::View(board))?;
    Ok(
        json!({"display":"Snapshot shown. Only the owner can save or pin. Cite figures with {{a.current}}, {{b.1.current}}, {{b.2.previous}} or {{c.target}} using the returned keys. Do not infer changes from missing or incomparable observations.","readings":facts}),
    )
}

/// Explicit taps only. A replacement is conditional on exactly what the owner
/// reviewed, and follows the pinned copy when the two were still identical.
pub fn save(before: Option<&Layout>, after: Option<Layout>) -> Result<(), String> {
    let workspace = workspace();
    let same_name = |layout: &Layout| {
        workspace
            .saved_views
            .iter()
            .find(|v| v.title == layout.title)
    };
    let stored = before.is_some_and(|old| same_name(old) == Some(old));
    // A Today-only view appears in the library too. Editing it should keep
    // the pin attached, but still consumes a new saved slot.
    if before.is_some_and(|old| !stored && workspace.today_view.as_ref() != Some(old))
        || after
            .as_ref()
            .is_some_and(|v| !v.valid() || same_name(v).is_some_and(|other| Some(other) != before))
    {
        return Err(copy(
            "The saved view changed. Reopen it.",
            "视图已变化，请重新打开。",
        ));
    }
    if !stored && after.is_some() && workspace.saved_views.len() >= MAX_SAVED {
        return Err(copy(
            "Remove a saved view first.",
            "已达到保存上限，请先移除一个视图。",
        ));
    }
    configure(move |w| {
        if let Some(old) = before {
            w.saved_views.retain(|v| v != old);
            if w.today_view.as_ref() == Some(old) {
                w.today_view = after.clone();
            }
        }
        if let Some(v) = after {
            w.saved_views.insert(0, v);
        }
    })
}

pub fn toggle(layout: &Layout) -> Result<(), String> {
    configure(|w| {
        w.today_view = (w.today_view.as_ref() != Some(layout)).then(|| layout.clone());
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_uses_moving_equal_periods_and_rejects_invented_data() {
        let spec: Layout = serde_json::from_value(json!({"title":"Week","blocks":[
            {"kind":"reading","group":"day","days":7,"style":"trend"},
            {"kind":"ask","label":"Why?","prompt":"Check the evidence."}
        ]}))
        .unwrap();
        assert!(spec.valid());
        let r = spec.readings().next().unwrap();
        let date: Day = "2026-01-02".parse().unwrap();
        let q = r.request(date, None, WeekStart::Monday).unwrap();
        assert_eq!(q.current.from.to_string(), "2025-12-27");
        assert_eq!(q.previous.to.to_string(), "2025-12-26");
        assert_eq!(
            r.request(date.plus_days(1), None, WeekStart::Monday)
                .unwrap()
                .current
                .from
                .to_string(),
            "2025-12-28"
        );
        let mut args = serde_json::to_value(&spec).unwrap();
        args["blocks"][0]["value"] = json!("42");
        assert!(serde_json::from_value::<Layout>(args).is_err());
        for bad in [
            json!({"kind":"reading","group":"sleep","days":0}),
            json!({"kind":"reading","group":"category","days":7,"style":"trend"}),
            json!({"kind":"ask","label":"Ask","prompt":"Check"}),
        ] {
            let mut args = serde_json::to_value(&spec).unwrap();
            args["blocks"][0] = bad;
            assert!(!serde_json::from_value::<Layout>(args).unwrap().valid());
        }
    }
}
