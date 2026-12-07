//! Slots (where extensions may contribute) and the view vocabulary the app renders with its own
//! components. Views are data: unknown node types and fields are rejected, and strings are text.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Number;

/// A place in the app an extension may contribute to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Slot {
    /// Cards on Today.
    TodayCards,
    TodaySuggestions,
    ReviewSections,
    AccountDetails,
    HoldingDetails,
    RecordDetails,
    Settings,
    ExtensionPage,
}

impl Slot {
    pub(crate) const fn allows_state(self) -> bool {
        matches!(self, Self::Settings | Self::ExtensionPage)
    }

    pub(crate) const fn allows_actions(self) -> bool {
        matches!(
            self,
            Self::TodayCards | Self::ReviewSections | Self::Settings | Self::ExtensionPage
        )
    }
}

/// A node of an extension view. Adding a node is one variant here and one arm in the app's
/// renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum View {
    /// Complete semantic tab: its own title and bounded toolbar, not a contribution card.
    Page {
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtitle: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        toolbar: Vec<ToolbarAction>,
        children: Vec<View>,
    },
    /// Equal-width reading columns; host reflows at large font scales.
    Row {
        children: Vec<View>,
    },
    Section {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        children: Vec<View>,
    },
    Surface {
        children: Vec<View>,
    },
    Figure {
        label: String,
        value: String,
        scale: FigureScale,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    #[serde(rename = "action-row")]
    ActionRow {
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtitle: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payload: Option<serde_json::Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<ActionIcon>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
    },
    #[serde(rename = "action-button")]
    ActionButton {
        label: String,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payload: Option<serde_json::Value>,
        variant: ActionVariant,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<ActionIcon>,
    },
    Segments {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        options: Vec<SegmentAction>,
    },
    Timeline {
        /// Extend to the page edges while preserving the content gutter.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        full_width: bool,
        children: Vec<View>,
    },
    #[serde(rename = "timeline-day")]
    TimelineDay {
        /// Canonical civil date; the renderer localizes the visible heading.
        day: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        /// Individually bounded facts that wrap without truncating values.
        facts: Vec<String>,
        children: Vec<View>,
    },
    Ribbon {
        items: Vec<BarItem>,
    },
    Card {
        title: String,
        children: Vec<View>,
    },
    Stack {
        children: Vec<View>,
    },
    /// Host-rendered independent Review contributions for the selected period.
    /// No child output is exposed to the parent extension.
    #[serde(rename = "review-contributions")]
    ReviewContributions {
        selection: crate::ReviewSelection,
    },
    /// Host-rendered Today cards for independently enabled contributors.
    #[serde(rename = "today-contributions")]
    TodayContributions {},
    /// Independent native contributions for the exact selected account.
    #[serde(rename = "account-contributions")]
    AccountContributions {},
    /// Independent native contributions for the selected holding.
    #[serde(rename = "holding-contributions")]
    HoldingContributions {},
    Metric {
        value: String,
        #[serde(default)]
        caption: Option<String>,
    },
    List {
        items: Vec<Item>,
    },
    Text {
        text: String,
    },
    /// An explicit owner action dispatched back to the current extension entry.
    Button {
        label: String,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payload: Option<serde_json::Value>,
    },
    /// A host-owned edit of one private storage key. No callback or script is
    /// carried by a control; only the validated next primitive value.
    Control {
        control: Control,
    },
    Bars {
        items: Vec<BarItem>,
    },
    Progress {
        label: String,
        value: Number,
        max: Number,
        /// Optional prototype flag. It must agree with the numeric comparison.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        over: Option<bool>,
        /// Exact owner-facing text when numeric geometry is normalized.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        marker: Option<ProgressMarker>,
    },
    #[serde(rename = "dots-head")]
    DotsHead {
        days: Vec<String>,
    },
    Dots {
        label: String,
        values: Vec<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        days: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        #[serde(default, rename = "showCount")]
        show_count: bool,
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vs: Option<String>,
    },
    /// Consecutive dated observations. Missing values are gaps, not zeroes.
    Sparkline {
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        points: Vec<SparkPoint>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<SparkReference>,
        /// Connect actual observations across gaps, without filling missing values.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        connect_observed: bool,
        /// Native local selection and expanded chart, not a script callback.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        inspect: bool,
        /// Read-only chart preview; detailed inspection belongs in its feature route.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        compact: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sparse: bool,
    },
    /// A calendar interval with an explicit intensity scale. `null` means
    /// no observation; a measured zero remains a separate value.
    #[serde(rename = "calendar-heatmap")]
    CalendarHeatmap {
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        start: String,
        values: Vec<Option<Number>>,
        max: Number,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        day_actions: Vec<CalendarDayAction>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark_label: Option<String>,
    },
    /// Integer flows in one declared unit. The host verifies conservation
    /// before using the shared native Sankey component.
    Sankey {
        label: String,
        unit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        currency: Option<crate::ReviewCurrency>,
        columns: Vec<Vec<FlowNode>>,
        links: Vec<FlowLink>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub title: String,
    #[serde(default)]
    pub sub: Option<String>,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FigureScale {
    Display,
    Lead,
    Tile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionVariant {
    Primary,
    Tonal,
    Ghost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionIcon {
    Food,
    Transaction,
    Weight,
    Garmin,
    Event,
    Account,
    Holding,
    Calendar,
    Search,
    Add,
    Settings,
    Edit,
    Receipt,
    Clock,
    Sparkle,
    More,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolbarAction {
    pub label: String,
    pub action: String,
    pub icon: ActionIcon,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentAction {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub selected: bool,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarItem {
    pub label: String,
    pub value: Number,
    pub max: Number,
    /// The extension can add a unit or localized format; geometry and
    /// accessibility still use the typed numeric values.
    pub display: String,
}

/// A named reference point on the same scale as a progress bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressMarker {
    pub value: Number,
    pub label: String,
}

/// A labelled horizontal reference on a dated series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparkReference {
    pub value: Number,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparkPoint {
    pub day: String,
    pub value: Option<Number>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarDayAction {
    pub day: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlowNode {
    pub key: String,
    pub label: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlowLink {
    pub from: String,
    pub to: String,
    pub value: i64,
}

/// A declarative editable setting. Its displayed value is part of the
/// accepted view descriptor, so the host can reject stale actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub key: String,
    /// Storage is the default preference binding; State is mount-local.
    #[serde(default, skip_serializing_if = "ControlBinding::is_storage")]
    pub binding: ControlBinding,
    pub label: String,
    pub value: ControlValue,
    pub spec: ControlSpec,
}

/// The map a control edits on an accepted owner action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlBinding {
    #[default]
    Storage,
    State,
}

impl ControlBinding {
    fn is_storage(&self) -> bool {
        *self == Self::Storage
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ControlValue {
    Bool(bool),
    Integer(i64),
    Text(String),
}

impl ControlValue {
    pub fn json(&self) -> serde_json::Value {
        match self {
            Self::Bool(value) => (*value).into(),
            Self::Integer(value) => (*value).into(),
            Self::Text(value) => value.clone().into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ControlSpec {
    Chips {
        options: Vec<ControlOption>,
    },
    Stepper {
        min: i64,
        max: i64,
        step: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    Toggle,
    Date {
        min: String,
        max: String,
    },
    Text {
        max_chars: u16,
        #[serde(default)]
        allow_empty: bool,
    },
}

const MAX_CONTROL_INTEGER: i64 = 1_000_000;
const MAX_CONTROL_OPTIONS: usize = 8;
const MAX_CONTROL_TEXT: usize = 400;

fn control_key(key: &str) -> bool {
    key.len() <= 40
        && key.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && !matches!(key, "constructor" | "prototype")
}

fn control_label(value: &str) -> bool {
    !value.trim().is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

fn civil(value: &str) -> Option<jiff::civil::Date> {
    let date = value.parse::<jiff::civil::Date>().ok()?;
    (date.to_string() == value && (1900..=2100).contains(&date.year())).then_some(date)
}

impl Control {
    pub fn check(&self) -> Result<(), String> {
        if !control_key(&self.key) || !control_label(&self.label) {
            return Err("invalid control key or label".into());
        }
        match &self.spec {
            ControlSpec::Chips { options } => {
                let mut keys = BTreeSet::new();
                if options.is_empty()
                    || options.len() > MAX_CONTROL_OPTIONS
                    || options.iter().any(|option| {
                        !control_key(&option.value)
                            || !control_label(&option.label)
                            || !keys.insert(&option.value)
                    })
                {
                    return Err("invalid or duplicate control choices".into());
                }
            }
            ControlSpec::Stepper {
                min,
                max,
                step,
                unit,
            } => {
                if !(-MAX_CONTROL_INTEGER..=MAX_CONTROL_INTEGER).contains(min)
                    || !(-MAX_CONTROL_INTEGER..=MAX_CONTROL_INTEGER).contains(max)
                    || min >= max
                    || !(1..=MAX_CONTROL_INTEGER).contains(step)
                    || (max - min) % step != 0
                    || unit
                        .as_ref()
                        .is_some_and(|unit| unit.chars().count() > 12 || !control_label(unit))
                {
                    return Err("invalid control stepper bounds".into());
                }
            }
            ControlSpec::Toggle => {}
            ControlSpec::Date { min, max } => {
                if civil(min)
                    .zip(civil(max))
                    .is_none_or(|(min, max)| min > max)
                {
                    return Err("invalid control date range".into());
                }
            }
            ControlSpec::Text { max_chars, .. } => {
                if !(1..=MAX_CONTROL_TEXT).contains(&usize::from(*max_chars)) {
                    return Err("invalid control text bound".into());
                }
            }
        }
        if !self.accepts(&self.value) {
            return Err("invalid current control value".into());
        }
        Ok(())
    }

    /// A next value must have the same exact primitive type and meet the
    /// accepted descriptor's bounds. No coercion or arbitrary JSON writes.
    pub fn accepts(&self, value: &ControlValue) -> bool {
        match (&self.spec, value) {
            (ControlSpec::Chips { options }, ControlValue::Text(value)) => {
                options.iter().any(|option| &option.value == value)
            }
            (ControlSpec::Stepper { min, max, step, .. }, ControlValue::Integer(value)) => {
                *step > 0
                    && (*min..=*max).contains(value)
                    && (i128::from(*value) - i128::from(*min)) % i128::from(*step) == 0
            }
            (ControlSpec::Toggle, ControlValue::Bool(_)) => true,
            (ControlSpec::Date { min, max }, ControlValue::Text(value)) => civil(min)
                .zip(civil(max))
                .zip(civil(value))
                .is_some_and(|((min, max), value)| (min..=max).contains(&value)),
            (
                ControlSpec::Text {
                    max_chars,
                    allow_empty,
                },
                ControlValue::Text(value),
            ) => {
                value.chars().count() <= usize::from(*max_chars)
                    && (*allow_empty || !value.trim().is_empty())
                    && !value.chars().any(char::is_control)
            }
            _ => false,
        }
    }
}

const MAX_DEPTH: usize = 8;
const MAX_CHILDREN: usize = 24;
const MAX_TEXT: usize = 160;
const MAX_DAYS: usize = 7;
const MAX_DOT_COUNT: u8 = 99;
const MAX_NUMBER: f64 = 1_000_000_000_000.0;
const MIN_MAXIMUM: f64 = 0.000001;
/// Counts every node and repeated entry, shared across all output views.
pub(crate) const MAX_VIEW_ELEMENTS: usize = 192;

fn text(s: &str) -> Result<(), String> {
    if s.chars().count() > MAX_TEXT {
        Err(format!("text over {MAX_TEXT} characters"))
    } else {
        Ok(())
    }
}

fn label(s: &str) -> Result<(), String> {
    text(s)?;
    if s.trim().is_empty() {
        Err("a chart label or display must not be empty".into())
    } else {
        Ok(())
    }
}

fn count(budget: &mut usize, n: usize) -> Result<(), String> {
    *budget = budget
        .checked_sub(n)
        .ok_or("view element budget exceeded")?;
    Ok(())
}

fn ratio(value: &Number, max: &Number) -> Result<(f64, f64), String> {
    let valid = |n: &Number| {
        n.as_f64()
            .filter(|n| n.is_finite() && (0.0..=MAX_NUMBER).contains(n))
    };
    let value = valid(value).ok_or("invalid chart value")?;
    let max = valid(max)
        .filter(|n| *n >= MIN_MAXIMUM)
        .ok_or("invalid chart maximum")?;
    Ok((value, max))
}

fn days(labels: &[String], budget: &mut usize) -> Result<(), String> {
    if labels.is_empty() || labels.len() > MAX_DAYS {
        return Err(format!("dots require 1 to {MAX_DAYS} days"));
    }
    count(budget, labels.len())?;
    for day in labels {
        label(day)?;
        if day.chars().count() > 16 {
            return Err("dot day label over 16 characters".into());
        }
    }
    Ok(())
}

fn chart_unit(unit: Option<&str>) -> Result<(), String> {
    if unit.is_some_and(|u| u.chars().count() > 12 || !control_label(u)) {
        return Err("invalid chart unit".into());
    }
    Ok(())
}

fn chart_day(start: jiff::civil::Date, offset: usize) -> Option<jiff::civil::Date> {
    let day = start
        .checked_add(jiff::Span::new().days(offset as i32))
        .ok()?;
    (1900..=2100).contains(&day.year()).then_some(day)
}

fn sparkline(points: &[SparkPoint], sparse: bool, budget: &mut usize) -> Result<(), String> {
    if !(2..=90).contains(&points.len()) || !points.iter().any(|p| p.value.is_some()) {
        return Err("sparkline needs 2 to 90 days and at least one observation".into());
    }
    count(budget, points.len())?;
    let start = civil(&points[0].day).ok_or("invalid sparkline day")?;
    let mut previous = None;
    for (index, point) in points.iter().enumerate() {
        let date = civil(&point.day).ok_or("invalid sparkline day")?;
        if (sparse && (point.value.is_none() || previous.is_some_and(|old| date <= old)))
            || (!sparse && chart_day(start, index) != Some(date))
            || point.value.as_ref().is_some_and(|value| {
                value
                    .as_f64()
                    .is_none_or(|n| !n.is_finite() || n.abs() > MAX_NUMBER)
            })
        {
            return Err("sparkline dates or values disagree with its observation mode".into());
        }
        previous = Some(date);
    }
    Ok(())
}

fn heatmap(
    start: &str,
    values: &[Option<Number>],
    max: &Number,
    budget: &mut usize,
) -> Result<(), String> {
    if !(1..=42).contains(&values.len())
        || civil(start)
            .and_then(|day| chart_day(day, values.len().saturating_sub(1)))
            .is_none()
    {
        return Err("calendar heatmap requires 1 to 42 consecutive civil days".into());
    }
    count(budget, values.len())?;
    // Validate the scale even if there are no measured days.
    ratio(&0.into(), max)?;
    for value in values.iter().flatten() {
        let (value, max) = ratio(value, max)?;
        if value > max {
            return Err("heatmap value exceeds maximum".into());
        }
    }
    Ok(())
}

fn heatmap_interactions(
    start: &str,
    days: usize,
    day_actions: &[CalendarDayAction],
    marks: &[String],
    mark_label: Option<&str>,
    budget: &mut usize,
) -> Result<(), String> {
    let first = civil(start).ok_or("invalid heatmap start")?;
    let last = chart_day(first, days - 1).ok_or("invalid heatmap end")?;
    let in_range = |value: &str| civil(value).is_some_and(|day| (first..=last).contains(&day));
    let mut marked = BTreeSet::new();
    if (!marks.is_empty() && mark_label.is_none())
        || mark_label.is_some_and(|label| !control_label(label) || label.chars().count() > 40)
        || marks
            .iter()
            .any(|day| !in_range(day) || !marked.insert(day))
    {
        return Err("invalid calendar marks or mark label".into());
    }
    let mut dates = BTreeSet::new();
    let mut actions = BTreeSet::new();
    for action in day_actions {
        if !in_range(&action.day)
            || !dates.insert(&action.day)
            || !crate::valid_extension_id(&action.action)
            || !actions.insert(&action.action)
            || !crate::effects::valid_action_payload(action.payload.as_ref())
        {
            return Err("invalid calendar day action".into());
        }
    }
    count(budget, marks.len() + day_actions.len())
}

fn sankey(columns: &[Vec<FlowNode>], links: &[FlowLink], budget: &mut usize) -> Result<(), String> {
    use std::collections::BTreeMap;
    const MAX_FLOW: i64 = 1_000_000_000_000;
    if !(2..=3).contains(&columns.len())
        || columns.iter().any(|c| c.is_empty() || c.len() > 6)
        || (columns.len() == 3 && columns[1].len() != 1)
        || !(1..=36).contains(&links.len())
    {
        return Err(
            "sankey needs 2 columns or 3 with a single middle total, and bounded links".into(),
        );
    }
    count(
        budget,
        columns.iter().map(Vec::len).sum::<usize>() + links.len(),
    )?;
    let mut nodes = BTreeMap::new();
    let mut total = None;
    for (index, column) in columns.iter().enumerate() {
        let mut column_total = 0i64;
        for node in column {
            label(&node.label)?;
            if node.label.chars().count() > 40
                || !crate::valid_extension_id(&node.key)
                || !(1..=MAX_FLOW).contains(&node.value)
                || nodes
                    .insert(node.key.as_str(), (index, node.value))
                    .is_some()
            {
                return Err("invalid or duplicate sankey node".into());
            }
            column_total += node.value;
        }
        if column_total > MAX_FLOW || total.is_some_and(|old| old != column_total) {
            return Err("sankey columns must conserve the exact total".into());
        }
        total = Some(column_total);
    }
    let mut edges = BTreeSet::new();
    let mut incoming = BTreeMap::<&str, i64>::new();
    let mut outgoing = BTreeMap::<&str, i64>::new();
    for link in links {
        let (from, _) = nodes
            .get(link.from.as_str())
            .ok_or("unknown sankey source")?;
        let (to, _) = nodes.get(link.to.as_str()).ok_or("unknown sankey target")?;
        if *to != from + 1
            || !(1..=MAX_FLOW).contains(&link.value)
            || !edges.insert((link.from.as_str(), link.to.as_str()))
        {
            return Err("sankey links must be unique positive flows to the next column".into());
        }
        *outgoing.entry(&link.from).or_default() += link.value;
        *incoming.entry(&link.to).or_default() += link.value;
    }
    for (key, (column, value)) in nodes {
        if (column > 0 && incoming.get(key) != Some(&value))
            || (column + 1 < columns.len() && outgoing.get(key) != Some(&value))
        {
            return Err("sankey link sums do not match node values".into());
        }
    }
    Ok(())
}

impl View {
    fn children(&self) -> &[Self] {
        match self {
            Self::Card { children, .. }
            | Self::Stack { children }
            | Self::Page { children, .. }
            | Self::Section { children, .. }
            | Self::Surface { children }
            | Self::Row { children }
            | Self::Timeline { children, .. }
            | Self::TimelineDay { children, .. } => children,
            _ => &[],
        }
    }

    pub(crate) fn holding_contributions(&self) -> usize {
        usize::from(matches!(self, Self::HoldingContributions {}))
            + self
                .children()
                .iter()
                .map(Self::holding_contributions)
                .sum::<usize>()
    }

    pub(crate) fn account_contributions(&self) -> usize {
        usize::from(matches!(self, Self::AccountContributions {}))
            + self
                .children()
                .iter()
                .map(Self::account_contributions)
                .sum::<usize>()
    }

    pub(crate) fn today_contributions(&self) -> usize {
        usize::from(matches!(self, Self::TodayContributions {}))
            + self
                .children()
                .iter()
                .map(Self::today_contributions)
                .sum::<usize>()
    }

    pub(crate) fn review_contributions(&self) -> Vec<&crate::ReviewSelection> {
        fn visit<'a>(node: &'a View, result: &mut Vec<&'a crate::ReviewSelection>) {
            if let View::ReviewContributions { selection } = node {
                result.push(selection);
            }
            for child in node.children() {
                visit(child, result);
            }
        }
        let mut result = Vec::new();
        visit(self, &mut result);
        result
    }

    /// Recursively lists controls in a checked view. The app uses the exact
    /// accepted descriptor to bind an owner action to the current result.
    pub fn control_descriptors(&self) -> Vec<&Control> {
        fn visit<'a>(node: &'a View, result: &mut Vec<&'a Control>) {
            if let View::Control { control } = node {
                result.push(control);
            }
            for child in node.children() {
                visit(child, result);
            }
        }
        let mut result = Vec::new();
        visit(self, &mut result);
        result
    }

    /// Recursively lists stable owner-action identities. The app authenticates
    /// each press against the current result.
    pub fn button_actions(&self) -> Vec<&str> {
        fn visit<'a>(node: &'a View, result: &mut Vec<&'a str>) {
            match node {
                View::Button { action, .. }
                | View::ActionRow { action, .. }
                | View::ActionButton { action, .. } => result.push(action),
                View::Page { toolbar, .. } => {
                    result.extend(toolbar.iter().map(|item| item.action.as_str()));
                }
                View::Segments { options, .. } => {
                    result.extend(options.iter().map(|item| item.action.as_str()));
                }
                View::CalendarHeatmap { day_actions, .. } => {
                    result.extend(day_actions.iter().map(|item| item.action.as_str()));
                }
                _ => {}
            }
            for child in node.children() {
                visit(child, result);
            }
        }
        let mut result = Vec::new();
        visit(self, &mut result);
        result
    }

    /// Returns the exact accepted payload for an action identity. The outer
    /// Option distinguishes an absent action from one with no payload.
    pub fn button_payload(&self, action: &str) -> Option<Option<&serde_json::Value>> {
        let own = match self {
            Self::Button {
                action: id,
                payload,
                ..
            }
            | Self::ActionRow {
                action: id,
                payload,
                ..
            }
            | Self::ActionButton {
                action: id,
                payload,
                ..
            } if id == action => Some(payload.as_ref()),
            Self::Page { toolbar, .. } => toolbar
                .iter()
                .find(|item| item.action == action)
                .map(|item| item.payload.as_ref()),
            Self::Segments { options, .. } => options
                .iter()
                .find(|item| item.action == action)
                .map(|item| item.payload.as_ref()),
            Self::CalendarHeatmap { day_actions, .. } => day_actions
                .iter()
                .find(|item| item.action == action)
                .map(|item| item.payload.as_ref()),
            _ => None,
        };
        own.or_else(|| {
            self.children()
                .iter()
                .find_map(|child| child.button_payload(action))
        })
    }

    /// One output may edit each key only once, and only in the extension's
    /// own Settings or dedicated page mount; previews never write.
    pub(crate) fn check_controls(
        &self,
        slot: Slot,
        keys: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        if matches!(self, Self::Page { .. }) && slot != Slot::ExtensionPage {
            return Err("page layout requires ExtensionPage".into());
        }
        for control in self.control_descriptors() {
            if !slot.allows_state() {
                return Err("controls require Settings or ExtensionPage".into());
            }
            if !keys.insert(control.key.clone()) {
                return Err("duplicate control key".into());
            }
        }
        Ok(())
    }

    /// Checks the bounds a well-formed view must stay within.
    pub fn check(&self) -> Result<(), String> {
        let mut budget = MAX_VIEW_ELEMENTS;
        self.check_with_budget(&mut budget)
    }

    pub(crate) fn check_with_budget(&self, budget: &mut usize) -> Result<(), String> {
        fn check_action(
            label: &str,
            action: &str,
            payload: Option<&serde_json::Value>,
        ) -> Result<(), String> {
            if !control_label(label)
                || !crate::valid_extension_id(action)
                || !crate::effects::valid_action_payload(payload)
            {
                return Err("invalid button label, action identity or payload".into());
            }
            Ok(())
        }
        fn walk(v: &View, depth: usize, budget: &mut usize) -> Result<(), String> {
            if depth > MAX_DEPTH {
                return Err(format!("view nested deeper than {MAX_DEPTH}"));
            }
            count(budget, 1)?;
            match v {
                View::Card { title, children } => {
                    text(title)?;
                    children_check(children, depth, budget)
                }
                View::Page {
                    title,
                    subtitle,
                    toolbar,
                    children,
                } => {
                    if depth != 1 || toolbar.len() > 4 {
                        return Err("page must be a root with at most four toolbar actions".into());
                    }
                    text(title)?;
                    subtitle.as_deref().map_or(Ok(()), text)?;
                    count(budget, toolbar.len())?;
                    for item in toolbar {
                        check_action(&item.label, &item.action, item.payload.as_ref())?;
                    }
                    children_check(children, depth, budget)
                }
                View::Row { children } => {
                    if children.len() > 4 {
                        return Err("row requires at most four columns".into());
                    }
                    children_check(children, depth, budget)
                }
                View::Section { title, children } => {
                    title.as_deref().map_or(Ok(()), text)?;
                    children_check(children, depth, budget)
                }
                View::Stack { children } | View::Surface { children } => {
                    children_check(children, depth, budget)
                }
                View::Timeline { children, .. } => {
                    if !children
                        .iter()
                        .all(|node| matches!(node, View::TimelineDay { .. }))
                    {
                        return Err("timeline children must be day groups".into());
                    }
                    let mut days = BTreeSet::new();
                    for node in children {
                        if let View::TimelineDay { day, .. } = node
                            && !days.insert(day)
                        {
                            return Err("duplicate timeline day".into());
                        }
                    }
                    children_check(children, depth, budget)
                }
                View::TimelineDay {
                    day,
                    caption,
                    facts,
                    children,
                } => {
                    if civil(day).is_none() {
                        return Err("invalid timeline civil day".into());
                    }
                    caption.as_deref().map_or(Ok(()), text)?;
                    if facts.len() > MAX_CHILDREN {
                        return Err("too many timeline facts".into());
                    }
                    count(budget, facts.len())?;
                    facts.iter().try_for_each(|fact| text(fact))?;
                    let mut keys = BTreeSet::new();
                    for child in children {
                        if let View::ActionRow { key: Some(key), .. } = child
                            && (key.is_empty() || !keys.insert(key))
                        {
                            return Err("empty or duplicate timeline record key".into());
                        }
                    }
                    children_check(children, depth, budget)
                }
                View::Figure {
                    label,
                    value,
                    caption,
                    ..
                } => {
                    text(label)?;
                    text(value)?;
                    caption.as_deref().map_or(Ok(()), text)
                }
                View::ActionRow {
                    label,
                    subtitle,
                    time,
                    value,
                    action,
                    payload,
                    key,
                    ..
                } => {
                    check_action(label, action, payload.as_ref())?;
                    subtitle.as_deref().map_or(Ok(()), text)?;
                    time.as_deref().map_or(Ok(()), text)?;
                    value.as_deref().map_or(Ok(()), text)?;
                    key.as_deref().map_or(Ok(()), text)
                }
                View::ActionButton {
                    label,
                    action,
                    payload,
                    ..
                } => check_action(label, action, payload.as_ref()),
                View::Segments { label, options } => {
                    label.as_deref().map_or(Ok(()), text)?;
                    if options.is_empty()
                        || options.len() > 8
                        || options.iter().filter(|option| option.selected).count() > 1
                    {
                        return Err("segments require 1–8 options and at most one selection".into());
                    }
                    count(budget, options.len())?;
                    for option in options {
                        check_action(&option.label, &option.action, option.payload.as_ref())?;
                        option.detail.as_deref().map_or(Ok(()), text)?;
                    }
                    Ok(())
                }
                View::TodayContributions {}
                | View::AccountContributions {}
                | View::HoldingContributions {} => Ok(()),
                View::ReviewContributions { selection } => {
                    if selection.back > 120 {
                        return Err("invalid Review contribution selection".into());
                    }
                    Ok(())
                }
                View::Metric { value, caption } => {
                    text(value)?;
                    caption.as_deref().map_or(Ok(()), text)
                }
                View::List { items } => {
                    if items.len() > MAX_CHILDREN {
                        return Err(format!("more than {MAX_CHILDREN} items"));
                    }
                    count(budget, items.len())?;
                    items.iter().try_for_each(|i| {
                        text(&i.title)?;
                        text(&i.value)?;
                        i.sub.as_deref().map_or(Ok(()), text)
                    })
                }
                View::Text { text: t } => text(t),
                View::Button {
                    label,
                    action,
                    payload,
                } => check_action(label, action, payload.as_ref()),
                View::Control { control } => {
                    control.check()?;
                    if let ControlSpec::Chips { options } = &control.spec {
                        count(budget, options.len())?;
                    }
                    Ok(())
                }
                View::Bars { items } | View::Ribbon { items } => {
                    if items.is_empty() || items.len() > MAX_CHILDREN {
                        return Err(format!("bars require 1 to {MAX_CHILDREN} items"));
                    }
                    count(budget, items.len())?;
                    for item in items {
                        label(&item.label)?;
                        label(&item.display)?;
                        let (value, max) = ratio(&item.value, &item.max)?;
                        if value > max {
                            return Err("bar value exceeds maximum".into());
                        }
                    }
                    Ok(())
                }
                View::Progress {
                    label: name,
                    value,
                    max,
                    over,
                    display,
                    marker,
                } => {
                    label(name)?;
                    let (value, maximum) = ratio(value, max)?;
                    if over.is_some_and(|over| over != (value > maximum)) {
                        return Err("progress over flag contradicts its value".into());
                    }
                    if let Some(display) = display {
                        label(display)?;
                    }
                    if let Some(marker) = marker {
                        label(&marker.label)?;
                        let (position, _) = ratio(&marker.value, max)?;
                        if position > maximum {
                            return Err("progress marker exceeds maximum".into());
                        }
                        count(budget, 1)?;
                    }
                    Ok(())
                }
                View::DotsHead { days: labels } => days(labels, budget),
                View::Dots {
                    label: name,
                    values,
                    days: labels,
                    unit,
                    summary,
                    vs,
                    ..
                } => {
                    label(name)?;
                    label(summary)?;
                    unit.as_deref().map_or(Ok(()), text)?;
                    vs.as_deref().map_or(Ok(()), text)?;
                    if values.is_empty()
                        || values.len() > MAX_DAYS
                        || values.iter().any(|&v| v > MAX_DOT_COUNT)
                    {
                        return Err(format!(
                            "dots require 1 to {MAX_DAYS} values between 0 and {MAX_DOT_COUNT}"
                        ));
                    }
                    count(budget, values.len())?;
                    if let Some(labels) = labels {
                        if labels.len() != values.len() {
                            return Err("dot day and value lengths differ".into());
                        }
                        days(labels, budget)?;
                    }
                    Ok(())
                }
                View::Sparkline {
                    label: name,
                    unit,
                    points,
                    reference,
                    connect_observed,
                    inspect,
                    compact,
                    sparse,
                } => {
                    label(name)?;
                    if *compact && *inspect {
                        return Err("compact sparklines cannot request inspection".into());
                    }
                    if *sparse && !(*inspect && *connect_observed) {
                        return Err("sparse sparklines require native inspection and connected observations".into());
                    }
                    chart_unit(unit.as_deref())?;
                    if let Some(reference) = reference {
                        label(&reference.label)?;
                        if reference
                            .value
                            .as_f64()
                            .is_none_or(|v| !v.is_finite() || v.abs() > MAX_NUMBER)
                        {
                            return Err("invalid sparkline reference".into());
                        }
                        count(budget, 1)?;
                    }
                    sparkline(points, *sparse, budget)
                }
                View::CalendarHeatmap {
                    label: name,
                    unit,
                    start,
                    values,
                    max,
                    day_actions,
                    marks,
                    mark_label,
                } => {
                    label(name)?;
                    chart_unit(unit.as_deref())?;
                    heatmap(start, values, max, budget)?;
                    heatmap_interactions(
                        start,
                        values.len(),
                        day_actions,
                        marks,
                        mark_label.as_deref(),
                        budget,
                    )
                }
                View::Sankey {
                    label: name,
                    unit,
                    currency,
                    columns,
                    links,
                } => {
                    label(name)?;
                    chart_unit(Some(unit))?;
                    if currency.is_some_and(|currency| match currency {
                        crate::ReviewCurrency::Cny => unit != "CNY",
                        crate::ReviewCurrency::Hkd => unit != "HKD",
                        crate::ReviewCurrency::Usd => unit != "USD",
                    }) {
                        return Err("Sankey currency and unit disagree".into());
                    }
                    sankey(columns, links, budget)
                }
            }
        }
        fn children_check(
            children: &[View],
            depth: usize,
            budget: &mut usize,
        ) -> Result<(), String> {
            if children.len() > MAX_CHILDREN {
                return Err(format!("more than {MAX_CHILDREN} children"));
            }
            children.iter().try_for_each(|c| walk(c, depth + 1, budget))
        }
        walk(self, 1, budget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn semantic_page_actions_share_checked_payloads_and_layout_bounds() {
        let wire = json!({"type":"page","title":"Records","toolbar":[{"label":"Calendar","icon":"calendar","action":"open-calendar","payload":{"day":"2026-12-05"}}],"children":[{"type":"segments","options":[{"label":"All","action":"all","selected":true}]},{"type":"timeline","children":[{"type":"timeline-day","day":"2026-12-05","facts":["CNY 12.50"],"children":[{"type":"action-row","label":"Meal","action":"open-record","key":"meal-1","payload":{"id":"meal-1"}}]}]}]});
        let view: View = serde_json::from_value(wire.clone()).unwrap();
        view.check().unwrap();
        assert_eq!(
            view.button_actions(),
            vec!["open-calendar", "all", "open-record"]
        );
        assert_eq!(
            view.button_payload("open-record"),
            Some(Some(&json!({"id":"meal-1"})))
        );
        assert_eq!(view.button_payload("all"), Some(None));
        assert_eq!(view.button_payload("missing"), None);
        assert!(
            view.check_controls(Slot::ExtensionPage, &mut BTreeSet::new())
                .is_ok()
        );
        assert!(
            view.check_controls(Slot::Settings, &mut BTreeSet::new())
                .is_err()
        );
        let nested: View =
            serde_json::from_value(json!({"type":"stack","children":[wire.clone()]})).unwrap();
        assert!(nested.check().is_err());
        let mut invalid = wire;
        invalid["children"][1]["children"] = json!([{"type":"text","text":"not a day"}]);
        let invalid: View = serde_json::from_value(invalid).unwrap();
        assert!(invalid.check().is_err());
    }

    #[test]
    fn timeline_days_require_canonical_dates_and_unique_bounded_entries() {
        let day = json!({"type":"timeline-day","day":"2026-12-05","caption":"All day","facts":["CNY 12.50","650 kcal"],"children":[{"type":"action-row","label":"Meal","action":"meal","key":"meal-1"}]});
        let timeline = |days: Vec<serde_json::Value>| {
            serde_json::from_value::<View>(
                json!({"type":"timeline","full_width":true,"children":days}),
            )
            .unwrap()
        };
        assert!(timeline(vec![day.clone()]).check().is_ok());
        assert!(timeline(vec![day.clone(), day.clone()]).check().is_err());
        let mut invalid = day.clone();
        invalid["day"] = json!("2026-02-30");
        assert!(timeline(vec![invalid]).check().is_err());
        let mut invalid = day.clone();
        invalid["facts"] = json!(vec!["fact"; MAX_CHILDREN + 1]);
        assert!(timeline(vec![invalid]).check().is_err());
        let mut invalid = day;
        invalid["children"].as_array_mut().unwrap().push(json!({"type":"action-row","label":"Another meal","action":"another-meal","key":"meal-1"}));
        assert!(timeline(vec![invalid]).check().is_err());
    }

    #[test]
    fn marked_calendar_actions_are_exact_accepted_button_payloads() {
        let valid = json!({"type":"calendar-heatmap","label":"Health","start":"2026-12-01","values":[null,0,4],"max":4,
            "marks":["2026-12-02"],"mark_label":"Weight recorded",
            "day_actions":[{"day":"2026-12-01","action":"open-one","payload":{"day":"2026-12-01"}},{"day":"2026-12-03","action":"open-three"}]});
        let view: View = serde_json::from_value(valid.clone()).unwrap();
        view.check().unwrap();
        assert_eq!(view.button_actions(), vec!["open-one", "open-three"]);
        assert_eq!(
            view.button_payload("open-one"),
            Some(Some(&json!({"day":"2026-12-01"})))
        );
        assert_eq!(view.button_payload("open-three"), Some(None));
        assert_eq!(view.button_payload("unknown"), None);
        for (pointer, bad) in [
            ("/marks", json!(["2026-12-02", "2026-12-02"])),
            ("/marks", json!(["2026-12-04"])),
            ("/mark_label", json!(null)),
            ("/mark_label", json!("x".repeat(41))),
            ("/day_actions/0/day", json!("2026-12-04")),
            ("/day_actions/0/day", json!("2026-12-03")),
            ("/day_actions/0/action", json!("open-three")),
            ("/day_actions/0/action", json!("../open")),
            ("/day_actions/0/payload", json!("x".repeat(1024))),
        ] {
            let mut value = valid.clone();
            *value.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<View>(value)
                    .unwrap()
                    .check()
                    .is_err(),
                "{pointer}"
            );
        }
        let manifest=crate::Manifest::parse(r#"{"id":"calendar","name":"Calendar","version":"1","api":"2","slots":["extension-page","record-details"],"permissions":[]}"#).unwrap();
        let parse = |slot: Slot, view: serde_json::Value| {
            crate::Outputs::parse(
                &json!({"views":[{"slot":slot,"view":view}]}).to_string(),
                &manifest,
                &[],
                slot,
            )
        };
        assert!(parse(Slot::ExtensionPage, valid.clone()).is_ok());
        assert!(parse(Slot::RecordDetails, valid.clone()).is_err());
        assert!(parse(Slot::ExtensionPage,json!({"type":"stack","children":[valid,{"type":"button","label":"Duplicate","action":"open-one"}]})).is_err());
    }

    #[test]
    fn sankey_currency_unit_must_be_exact_without_changing_flow_geometry() {
        let wire = json!({"type":"sankey","label":"Cash","unit":"CNY","currency":"CNY",
            "columns":[[{"key":"income","label":"Income","value":100}],[{"key":"spent","label":"Spent","value":100}]],
            "links":[{"from":"income","to":"spent","value":100}]});
        let view: View = serde_json::from_value(wire.clone()).unwrap();
        view.check().unwrap();
        let mut wrong = wire;
        wrong["currency"] = json!("USD");
        assert!(
            serde_json::from_value::<View>(wrong.clone())
                .unwrap()
                .check()
                .is_err()
        );
        wrong.as_object_mut().unwrap().remove("currency");
        assert!(
            serde_json::from_value::<View>(wrong)
                .unwrap()
                .check()
                .is_ok()
        );
    }

    #[test]
    fn rejects_unknown_types_fields_and_deep_or_long_views() {
        let parse = |s: &str| serde_json::from_str::<View>(s);
        assert!(parse(r#"{"type":"html","html":"<script>alert(1)</script>"}"#).is_err());
        assert!(parse(r#"{"type":"text","text":"hi","onclick":"x()"}"#).is_err());
        let markup = parse(r#"{"type":"text","text":"<img src=x onerror=alert(1)>"}"#).unwrap();
        assert!(
            markup.check().is_ok(),
            "markup is just text; the app never interprets it"
        );
        let deep = (0..MAX_DEPTH).fold(r#"{"type":"text","text":"x"}"#.to_string(), |acc, _| {
            format!(r#"{{"type":"card","title":"t","children":[{acc}]}}"#)
        });
        assert!(parse(&deep).unwrap().check().is_err());
        let long = format!(
            r#"{{"type":"text","text":"{}"}}"#,
            "字".repeat(MAX_TEXT + 1)
        );
        assert!(parse(&long).unwrap().check().is_err());
    }

    #[test]
    fn typed_controls_accept_only_their_primitive_and_declared_bounds() {
        let controls: [serde_json::Value; 5] = [
            json!({"key":"limitMg","label":"Daily limit","value":250,"spec":{"type":"stepper","min":50,"max":1000,"step":25,"unit":"mg"}}),
            json!({"key":"mode","label":"Mode","value":"small","spec":{"type":"chips","options":[{"value":"small","label":"Small"},{"value":"large","label":"Large"}]}}),
            json!({"key":"enabled","label":"Enabled","value":true,"spec":{"type":"toggle"}}),
            json!({"key":"day","label":"Day","value":"2026-12-05","spec":{"type":"date","min":"2026-12-01","max":"2026-12-31"}}),
            json!({"key":"note","label":"Note","value":"Hello","spec":{"type":"text","max_chars":12,"allow_empty":true}}),
        ];
        let parsed: Vec<Control> = controls
            .iter()
            .cloned()
            .map(|value| serde_json::from_value(value).unwrap())
            .collect();
        for control in &parsed {
            control.check().unwrap();
        }
        assert!(parsed[0].accepts(&ControlValue::Integer(275)));
        assert!(!parsed[0].accepts(&ControlValue::Integer(251)));
        assert!(!parsed[0].accepts(&ControlValue::Text("250".into())));
        assert!(parsed[1].accepts(&ControlValue::Text("large".into())));
        assert!(!parsed[1].accepts(&ControlValue::Text("other".into())));
        assert!(parsed[2].accepts(&ControlValue::Bool(false)));
        assert!(!parsed[2].accepts(&ControlValue::Integer(0)));
        assert!(parsed[3].accepts(&ControlValue::Text("2026-12-06".into())));
        assert!(!parsed[3].accepts(&ControlValue::Text("2026-12-32".into())));
        assert!(!parsed[3].accepts(&ControlValue::Text("2027-01-01".into())));
        assert!(parsed[4].accepts(&ControlValue::Text("".into())));
        assert!(!parsed[4].accepts(&ControlValue::Text("a\nb".into())));
        assert!(!parsed[4].accepts(&ControlValue::Text("字".repeat(13))));
        let invalid = |value: serde_json::Value| {
            serde_json::from_value::<Control>(value)
                .ok()
                .is_none_or(|control| control.check().is_err())
        };
        let mut node = controls[0].clone();
        node["key"] = json!("../other");
        assert!(invalid(node));
        let mut node = controls[0].clone();
        node["value"] = json!(250.5);
        assert!(invalid(node));
        let mut node = controls[0].clone();
        node["spec"]["step"] = json!(0);
        assert!(invalid(node));
        let mut node = controls[1].clone();
        node["spec"]["options"][1]["value"] = json!("small");
        assert!(invalid(node));
        let mut node = controls[2].clone();
        node["onChange"] = json!("writeBusiness()");
        assert!(invalid(node));
        let mut node = controls[3].clone();
        node["spec"]["min"] = json!("2026-02-30");
        assert!(invalid(node));
        let mut node = controls[4].clone();
        node["spec"]["max_chars"] = json!(400);
        node["value"] = json!("界".repeat(400));
        assert!(!invalid(node.clone()));
        node["value"] = json!("界".repeat(401));
        assert!(invalid(node.clone()));
        node["spec"]["max_chars"] = json!(401);
        assert!(invalid(node));
    }

    #[test]
    fn controls_are_unique_and_only_allowed_in_owner_settings_or_page() {
        let descriptor: Control = serde_json::from_value(
            json!({"key":"enabled","label":"Enabled","value":true,"spec":{"type":"toggle"}}),
        )
        .unwrap();
        let view = View::Stack {
            children: vec![View::Control {
                control: descriptor.clone(),
            }],
        };
        view.check().unwrap();
        assert_eq!(view.control_descriptors(), vec![&descriptor]);
        assert!(
            view.check_controls(Slot::TodayCards, &mut BTreeSet::new())
                .is_err()
        );
        assert!(
            view.check_controls(Slot::ReviewSections, &mut BTreeSet::new())
                .is_err()
        );
        let mut keys = BTreeSet::new();
        view.check_controls(Slot::Settings, &mut keys).unwrap();
        assert!(view.check_controls(Slot::Settings, &mut keys).is_err());
        assert!(
            view.check_controls(Slot::ExtensionPage, &mut BTreeSet::new())
                .is_ok()
        );
    }

    #[test]
    fn dated_charts_and_flows_reject_malformed_or_nonconserving_data() {
        let spark = json!({"type":"sparkline","label":"Weight","unit":"kg","points":[{"day":"2026-12-01","value":70.2},{"day":"2026-12-02","value":null},{"day":"2026-12-03","value":69.9}]});
        let heat = json!({"type":"calendar-heatmap","label":"Walks","start":"2026-12-01","values":[null,0,2,4],"max":4});
        let flow = json!({"type":"sankey","label":"Flows","unit":"CNY","columns":[[{"key":"a","label":"A","value":12},{"key":"b","label":"B","value":8}],[{"key":"all","label":"Total","value":20}],[{"key":"c","label":"C","value":15},{"key":"d","label":"D","value":5}]],"links":[{"from":"a","to":"all","value":12},{"from":"b","to":"all","value":8},{"from":"all","to":"c","value":15},{"from":"all","to":"d","value":5}]});
        let valid = |value: serde_json::Value| {
            serde_json::from_value::<View>(value).is_ok_and(|v| v.check().is_ok())
        };
        for node in [&spark, &heat, &flow] {
            assert!(valid(node.clone()));
        }
        for (path, replacement) in [
            ("/points/1/day", json!("2026-12-03")),
            ("/points/0/day", json!("2026-02-30")),
            ("/points/0/value", json!(1e15)),
        ] {
            let mut invalid = spark.clone();
            *invalid.pointer_mut(path).unwrap() = replacement;
            assert!(!valid(invalid));
        }
        for (path, replacement) in [
            ("/values/1", json!(-1)),
            ("/values/2", json!(5)),
            ("/max", json!(0)),
            ("/start", json!("2100-12-31")),
        ] {
            let mut invalid = heat.clone();
            *invalid.pointer_mut(path).unwrap() = replacement;
            assert!(!valid(invalid));
        }
        for (path, replacement) in [
            ("/links/0/value", json!(11)),
            ("/links/0/to", json!("c")),
            ("/links/1/from", json!("a")),
            ("/links/1/from", json!("unknown")),
            ("/columns/1/0/value", json!(21)),
        ] {
            let mut invalid = flow.clone();
            *invalid.pointer_mut(path).unwrap() = replacement;
            assert!(!valid(invalid));
        }
    }

    #[cfg(feature = "runtime")]
    #[test]
    fn caffeine_example_checks_samples_and_recalculates_from_typed_coffee_values() {
        use crate::{EventValue, Host, Limits, Package, examples};
        let package = Package::parse(include_bytes!("../examples/caffeine.nwx")).unwrap();
        let host = Host::start(Limits::default());
        host.activate(package.clone()).wait().unwrap().unwrap();
        let provider = Package::parse(examples::GENERAL_EVENTS).unwrap();
        let provider_version = provider.manifest.version.clone();
        host.activate(provider).wait().unwrap().unwrap();
        let mut input = package
            .view_contracts()
            .map(|(_, sample)| sample)
            .find(|s| s.slot == Slot::TodayCards)
            .unwrap()
            .inputs
            .clone();
        input.shared[0].version = provider_version;
        input.storage.insert("limitMg".into(), json!(275));
        input.storage.insert("mgPerCup".into(), json!(100));
        input.shared[0].records[0].events[0].value = EventValue::Quantity(3);
        assert!(matches!(
            host.run("caffeine", Slot::TodayCards, input.clone(), &[])
                .wait()
                .unwrap(),
            Err(crate::ExtError::DependencyUnavailable)
        ));
        let result = host
            .run_scoped(
                "caffeine",
                Slot::TodayCards,
                input.clone(),
                &[],
                &["events".into()],
            )
            .wait()
            .unwrap()
            .unwrap();
        let View::Card { children, .. } = &result.views[0].view else {
            panic!("card")
        };
        assert!(matches!(&children[0],View::Metric{value,..} if value=="300 mg"));
        assert!(
            matches!(&children[1],View::Progress{value,max,over:Some(true),..} if value.as_i64()==Some(300)&&max.as_i64()==Some(275))
        );
        input.shared[0].records[0].events[0].value = EventValue::Quantity(10001);
        let result = host
            .run_scoped("caffeine", Slot::TodayCards, input, &[], &["events".into()])
            .wait()
            .unwrap()
            .unwrap();
        let View::Card { children, .. } = &result.views[0].view else {
            panic!("card")
        };
        assert!(matches!(&children[0],View::Text{text} if text.contains("超出估算范围")));
    }

    #[test]
    fn sparse_sparkline_requires_observed_values_and_native_inspection() {
        let wire = json!({"type":"sparkline","label":"Price","points":[{"day":"2026-01-02","value":10},{"day":"2026-03-06","value":12},{"day":"2026-12-05","value":15}],"inspect":true,"connect_observed":true,"sparse":true});
        let parse = |wire: serde_json::Value| serde_json::from_value::<View>(wire).unwrap().check();
        assert!(parse(wire.clone()).is_ok());
        for (pointer, bad) in [
            ("/sparse", json!(false)),
            ("/inspect", json!(false)),
            ("/connect_observed", json!(false)),
            ("/points/1/day", json!("2026-01-02")),
            ("/points/1/day", json!("2026-01-01")),
            ("/points/1/value", json!(null)),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(parse(changed).is_err(), "{pointer}");
        }
    }

    #[test]
    fn sparkline_reference_and_local_inspection_preserve_checked_daily_values() {
        let valid = json!({"type":"sparkline","label":"Weights","unit":"kg","inspect":true,"connect_observed":true,"reference":{"value":70,"label":"Goal"},"points":[{"day":"2026-12-01","value":71},{"day":"2026-12-02","value":null},{"day":"2026-12-03","value":70.5}]});
        let check = |value| {
            serde_json::from_value::<View>(value)
                .map_err(|e| e.to_string())
                .and_then(|v| v.check())
        };
        assert!(check(valid.clone()).is_ok());
        for reference in [
            json!({"value":1000000000001u64,"label":"Goal"}),
            json!({"value":70,"label":""}),
            json!({"value":70,"label":"Goal","callback":true}),
        ] {
            let mut invalid = valid.clone();
            invalid["reference"] = reference;
            assert!(check(invalid).is_err());
        }
        let mut invalid = valid;
        invalid["points"][1]["day"] = json!("2026-12-04");
        assert!(check(invalid).is_err());
    }

    #[test]
    fn progress_display_and_reference_marker_use_validated_geometry() {
        let valid = json!({"type":"progress","label":"Budget","value":10001,"max":10000,"over":true,"display":"175%","marker":{"value":4000,"label":"Day 12/30"}});
        let check = |value| {
            serde_json::from_value::<View>(value)
                .map_err(|e| e.to_string())
                .and_then(|v| v.check())
        };
        assert!(check(valid.clone()).is_ok());
        for marker in [
            json!({"value":10001,"label":"Out of scale"}),
            json!({"value":-1,"label":"Before start"}),
            json!({"value":4000,"label":""}),
            json!({"value":4000,"label":"Day","extra":true}),
        ] {
            let mut invalid = valid.clone();
            invalid["marker"] = marker;
            assert!(check(invalid).is_err());
        }
        let mut invalid = valid.clone();
        invalid["display"] = json!("");
        assert!(check(invalid).is_err());
        let mut invalid = valid;
        invalid["value"] = json!(10000);
        assert!(check(invalid).is_err());
    }

    #[test]
    fn numeric_charts_reject_bad_ranges_and_inconsistent_flags() {
        let progress = |value: serde_json::Value, max: serde_json::Value, over: bool| {
            json!({
                "type":"progress","label":"Today","value":value,"max":max,"over":over
            })
        };
        let checked = |value| {
            serde_json::from_value::<View>(value)
                .map_err(|e| e.to_string())
                .and_then(|v| v.check())
        };
        assert!(checked(progress(json!(450.25), json!(400), true)).is_ok());
        assert!(checked(progress(json!(1), json!(0), true)).is_err());
        assert!(checked(progress(json!(1), json!(0.0000001), true)).is_err());
        assert!(checked(progress(json!(-1), json!(1), false)).is_err());
        assert!(checked(progress(json!(1_000_000_000_001_u64), json!(1), true)).is_err());
        assert!(checked(progress(json!(450), json!(400), false)).is_err());
        assert!(checked(progress(json!("1"), json!(2), false)).is_err());
        assert!(
            checked(
                json!({"type":"bars","items":[{"label":"A","value":0.5,"max":1,"display":"0.5"}]})
            )
            .is_ok()
        );
        assert!(
            checked(
                json!({"type":"bars","items":[{"label":"A","value":1.5,"max":1,"display":"1.5"}]})
            )
            .is_err()
        );
        assert!(checked(json!({"type":"bars","items":[{"label":"A","value":1,"max":1,"display":"1","onPress":"call"}]})).is_err());
    }

    #[test]
    fn dots_require_aligned_bounded_cells_and_the_tree_has_an_aggregate_budget() {
        let checked = |value| {
            serde_json::from_value::<View>(value)
                .map_err(|e| e.to_string())
                .and_then(|v| v.check())
        };
        assert!(checked(json!({"type":"dots","label":"A","values":[0,2,0,1,0,0,1],"summary":"4","showCount":true})).is_ok());
        assert!(
            checked(json!({"type":"dots","label":"A","values":[1,2],"days":["Mon"],"summary":"3"}))
                .is_err()
        );
        assert!(
            checked(json!({"type":"dots","label":"A","values":[100],"summary":"100"})).is_err()
        );
        assert!(
            checked(json!({"type":"dots","label":"A","values":[1.5],"summary":"1.5"})).is_err()
        );
        assert!(
            checked(json!({"type":"dots-head","days":["M","T","W","T","F","S","S","M"]})).is_err()
        );
        let item = json!({"title":"One","value":"2"});
        let lists = vec![json!({"type":"list","items":vec![item;24]}); 8];
        assert!(checked(json!({"type":"stack","children":lists})).is_err());
    }
}
