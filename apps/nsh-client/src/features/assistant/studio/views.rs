//! A generated layout carries queries, not executable UI or model-supplied facts.
//! The conversation keeps a snapshot; Today keeps just the moving queries.
use super::*;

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
    currency: Currency,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    exclude: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Tile {
    Reading(Reading),
    Ask { label: String, prompt: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub title: String,
    pub blocks: Vec<Tile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub layout: Layout,
    pub day: Day,
    pub reports: Vec<Report>,
}

fn label(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

impl Reading {
    fn valid(&self) -> bool {
        (1..=super::super::reports::MAX_REPORT_DAYS as u16).contains(&self.days)
            && (self.style != Style::Trend || (self.days > 1 && self.group.daily()))
            && (!self.group.health() || (self.filter.is_empty() && self.exclude.is_empty()))
            && [&self.filter, &self.exclude]
                .into_iter()
                .all(|s| s.is_empty() || label(s, 75))
    }

    fn request(&self, day: Day) -> Request {
        let n = i32::from(self.days);
        Request {
            current: Span {
                from: day.plus_days(1 - n),
                to: day,
            },
            previous: Span {
                from: day.plus_days(1 - 2 * n),
                to: day.plus_days(-n),
            },
            group: self.group,
            currency: self.currency,
            reduce_percent: None,
            spending: Spending {
                filter: self.filter.clone(),
                exclude: self.exclude.clone(),
                ..Default::default()
            },
        }
    }
}

impl Layout {
    fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.blocks.iter().filter_map(|tile| match tile {
            Tile::Reading(r) => Some(r),
            Tile::Ask { .. } => None,
        })
    }

    pub fn valid(&self) -> bool {
        label(&self.title, 60)
            && (1..=KEYS.len()).contains(&self.blocks.len())
            && self.readings().next().is_some()
            && self.blocks.iter().all(|block| match block {
                Tile::Reading(r) => r.valid(),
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

    pub fn render(&self, day: Day) -> Result<Board, String> {
        if !self.valid() {
            return Err("invalid_view".into());
        }
        let reports = self
            .readings()
            .map(|r| r.request(day).calculate())
            .collect::<Result<_, _>>()?;
        Ok(Board {
            layout: self.clone(),
            day,
            reports,
        })
    }
}

impl Board {
    pub fn valid(&self) -> bool {
        self.layout.valid()
            && self.layout.readings().count() == self.reports.len()
            && self
                .layout
                .readings()
                .zip(&self.reports)
                .all(|(tile, report)| {
                    report.valid()
                        && report.request == tile.request(self.day)
                        && report.blocks.is_empty()
                })
    }

    pub(super) fn fact(&self, key: &str) -> Option<String> {
        let (index, name) = key.split_once('.')?;
        self.reports
            .get(KEYS.iter().position(|&k| k == index)?)?
            .fact(name)
    }
}

pub fn compose(session: &str, args: &Value) -> Result<Value, String> {
    let layout: Layout = serde_json::from_value(args.clone()).map_err(|_| "invalid_view")?;
    let board = layout.render(clock::today())?;
    let facts = KEYS
        .iter()
        .zip(&board.reports)
        .map(|(key, r)| {
            json!({
                "key":key,
                "group":r.request.group,
                "from":r.request.current.from,
                "to":r.request.current.to,
                "current":r.now.figure(&r.request),
                "previous":r.before.figure(&r.request),
                "coverage":r.fact("coverage")
            })
        })
        .collect::<Vec<_>>();
    append_overview(running(session)?, Exhibit::View(board))?;
    Ok(
        json!({"display":"View shown, not pinned. The owner can pin it to Today. Refer to figures with {{a.current}}, {{a.previous}}, {{a.coverage}}, {{b.current}} etc. Literal digits are for dates, list numbers and planning intervals. Health uses recorded days including partial intake days. No observations means unknown.","readings":facts}),
    )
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
        let q = r.request(date);
        assert_eq!(q.current.from.to_string(), "2025-12-27");
        assert_eq!(q.previous.to.to_string(), "2025-12-26");
        assert_eq!(
            r.request(date.plus_days(1)).current.from.to_string(),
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
