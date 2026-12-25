//! Shared calendar windows for Review, reports and generated views.
use navi_finance::review as financial_review;
use navi_health::{
    meal::Day,
    review::{self, Period, WeekStart},
};
use serde_json::{Value, json};
// Native comparisons materialize daily series for both periods.
pub(crate) const MAX_REPORT_DAYS: i32 = 3660;

pub(crate) fn period_properties() -> Value {
    json!({
        "period":{"type":"string","enum":["week","month"],"description":"Defaults to month; cannot combine with from/to."},
        "back":{"type":"integer","minimum":0,"maximum":120,"description":"Completed calendar periods ago; only with period or the default month."},
        "from":{"type":"string","description":format!("Inclusive YYYY-MM-DD; requires to, at most {MAX_REPORT_DAYS} days.")},
        "to":{"type":"string","description":"Inclusive YYYY-MM-DD; requires from."}
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Span {
    pub from: Day,
    pub to: Day,
}
impl Span {
    pub(crate) fn days(self) -> i32 {
        self.to.days_since(self.from) + 1
    }
    pub(crate) fn contains(self, day: Day) -> bool {
        day >= self.from && day <= self.to
    }
    pub(crate) fn json(self) -> Value {
        json!({"from":self.from,"to":self.to,"calendar_days":self.days()})
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Spans {
    pub current: Span,
    pub previous: Span,
    pub(crate) basis: &'static str,
}

pub(crate) fn shift(day: Day, days: i32) -> Result<Day, String> {
    day.0
        .checked_add(jiff::Span::new().days(days))
        .map(Day)
        .map_err(|_| "invalid_date".into())
}

impl Spans {
    pub(crate) fn rolling(today: Day, days: i32) -> Result<Self, String> {
        if !(1..=MAX_REPORT_DAYS).contains(&days) {
            return Err("date_range_limit".into());
        }
        Self::interval(
            Span {
                from: shift(today, 1 - days)?,
                to: today,
            },
            today,
        )
    }

    pub(crate) fn interval(current: Span, today: Day) -> Result<Self, String> {
        if current.from > current.to || current.days() > MAX_REPORT_DAYS || current.to > today {
            return Err("date_range_limit".into());
        }
        let previous = Span {
            from: shift(current.from, -current.days())?,
            to: shift(current.from, -1)?,
        };
        Ok(Self {
            current,
            previous,
            basis: "preceding equal-length inclusive interval",
        })
    }

    pub(crate) fn parse(args: &Value, today: Day, week_start: WeekStart) -> Result<Self, String> {
        let object = args.as_object().ok_or("invalid_tool_arguments")?;
        if object
            .keys()
            .any(|key| !["period", "back", "from", "to"].contains(&key.as_str()))
        {
            return Err("invalid_tool_arguments".into());
        }
        if object.contains_key("from") || object.contains_key("to") {
            if object.contains_key("period") || object.contains_key("back") {
                return Err("invalid_tool_arguments".into());
            }
            let date = |key| -> Result<Day, String> {
                args.get(key)
                    .and_then(Value::as_str)
                    .ok_or("invalid_date")?
                    .parse()
                    .map_err(|_| "invalid_date".into())
            };
            let current = Span {
                from: date("from")?,
                to: date("to")?,
            };
            return Self::interval(current, today);
        }
        let period = match args.get("period") {
            None => Period::Month,
            Some(Value::String(s)) if s == "month" => Period::Month,
            Some(Value::String(s)) if s == "week" => Period::Week,
            _ => return Err("invalid_tool_arguments".into()),
        };
        let back = match args.get("back") {
            None => 0,
            Some(value) => value
                .as_u64()
                .filter(|&v| v <= 120)
                .ok_or("invalid_tool_arguments")? as i32,
        };
        let calendar = Calendar::new(period, today, back, week_start);
        let current = calendar.current();
        let previous = calendar.previous();
        // Explicitly reject arithmetic boundaries instead of accepting Day's
        // saturating convenience behavior at the limits of the calendar.
        if previous.to >= current.from || previous.from > previous.to {
            return Err("invalid_date".into());
        }
        Ok(Self {
            current,
            previous,
            basis: "Review calendar periods; current partial period compares equal elapsed days, completed periods compare their full predecessor",
        })
    }
}

/// Health charts keep the full prior period; money compares elapsed calendar days.
pub(crate) struct Calendar {
    pub days: Vec<Day>,
    pub previous_days: Vec<Day>,
    period: Period,
    today: Day,
}
impl Calendar {
    pub fn new(period: Period, today: Day, back: i32, week_start: WeekStart) -> Self {
        Self {
            days: review::period_days_starting(period, today, back, week_start),
            previous_days: review::period_days_starting(period, today, back + 1, week_start),
            period,
            today,
        }
    }
    pub fn current(&self) -> Span {
        Span {
            from: self.days[0],
            to: self.days[self.days.len() - 1],
        }
    }
    pub fn previous(&self) -> Span {
        let start = self.current().from;
        let end = match self.period {
            Period::Month => start.0.last_of_month(),
            Period::Week => start.plus_days(6).0,
        };
        let from = self.previous_days[0];
        Span {
            from,
            to: Day(financial_review::comparison_end(
                start.0,
                end,
                from.0,
                self.previous_days[self.previous_days.len() - 1].0,
                self.today.0,
            )),
        }
    }
}
