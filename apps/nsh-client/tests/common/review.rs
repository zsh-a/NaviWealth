//! Review-specific actions and selection assertions.
use super::Headless;

pub fn press(app: &mut Headless, selector: &str) -> Result<(), String> {
    if matches!(
        selector,
        "id:extension-action-open-finance"
            | "id:extension-action-open-body"
            | "id:extension-action-open-net-worth"
            | "id:extension-action-open-intake"
    ) && !app.screen().matches(selector)?
        && app
            .screen()
            .matches("id:extension-action-toggle-unrecorded")?
    {
        super::tab::press(app, "pane-review", "id:extension-action-toggle-unrecorded")?;
    }
    // Spending, intake and weight share one card behind a switch.
    let tab = match selector {
        "id:extension-action-open-finance" => "id:extension-action-show-spending",
        "id:extension-action-open-intake" => "id:extension-action-show-intake",
        "id:extension-action-open-body" => "id:extension-action-show-weight",
        _ => "",
    };
    if !tab.is_empty() && !app.screen().matches(selector)? && app.screen().matches(tab)? {
        super::tab::press(app, "pane-review", tab)?;
    }
    super::tab::press(app, "pane-review", selector)
}

/// Wait until the header shows `key` (`week-0`, `month-1`, …).
pub fn selected(app: &mut Headless, key: &str) -> Result<(), String> {
    let (unit, back) = key
        .split_once('-')
        .and_then(|(unit, back)| Some((unit.to_owned(), back.parse::<u32>().ok()?)))
        .ok_or_else(|| format!("invalid Review period key {key}"))?;
    app.wait_until("id:review-presented-period", super::GONE, move |screen| {
        shown(screen.texts()).is_some_and(|(now, at)| now == unit && at == back)
    })
}

/// The period the header's caption names, in either language (`本周`,
/// `Last week`, `前 3 月`, `3 months ago`).
fn shown(texts: Vec<&str>) -> Option<(&'static str, u32)> {
    texts.into_iter().find_map(|text| {
        let name = text.split(" · ").next()?;
        Some(match name {
            "Week to date" | "本周" => ("week", 0),
            "Last week" | "上周" => ("week", 1),
            "Month to date" | "本月" => ("month", 0),
            "Last month" | "上月" => ("month", 1),
            other => {
                if let Some((count, unit)) =
                    other.strip_prefix("前 ").and_then(|r| r.split_once(' '))
                {
                    let unit = match unit {
                        "周" => "week",
                        "月" => "month",
                        _ => return None,
                    };
                    (unit, count.parse().ok()?)
                } else {
                    let (count, unit) = other.strip_suffix(" ago")?.split_once(' ')?;
                    let unit = match unit {
                        "weeks" => "week",
                        "months" => "month",
                        _ => return None,
                    };
                    (unit, count.parse().ok()?)
                }
            }
        })
    })
}

/// Reach `本周`, `上周`, `本月` or `上月` with the header's own controls: the
/// week/month pill, then the adjacent-period steps.
pub fn choose(app: &mut Headless, name: &str) -> Result<(), String> {
    use super::FlowActions;
    let target = match name {
        "This week" | "本周" => ("week", 0),
        "Last week" | "上周" => ("week", 1),
        "This month" | "本月" => ("month", 0),
        "Last month" | "上月" => ("month", 1),
        _ => return Err(format!("unknown Review period {name}")),
    };
    app.wait_for("id:review-presented-period")?;
    for _ in 0..24 {
        let current = shown(app.screen().texts())
            .ok_or_else(|| "the Review period caption is missing".to_owned())?;
        if current == target {
            return Ok(());
        }
        let control = if current.0 != target.0 {
            format!("id:extension-action-period-{}", target.0)
        } else if current.1 > target.1 {
            "id:extension-action-newer".to_owned()
        } else {
            "id:extension-action-older".to_owned()
        };
        press(app, &control)?;
        app.wait_until("id:review-presented-period", super::GONE, move |screen| {
            shown(screen.texts()).is_some_and(|now| now != current)
        })?;
    }
    Err(format!("Review period {name} was not reached"))
}
