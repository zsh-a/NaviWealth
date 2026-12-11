//! Review-specific actions and selection assertions.
use super::Headless;

pub fn press(app: &mut Headless, selector: &str) -> Result<(), String> {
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

/// The period the header's caption names (`本周`, `上周`, `前 3 月`).
fn shown(texts: Vec<&str>) -> Option<(&'static str, u32)> {
    texts.into_iter().find_map(|text| {
        let name = text.split(" · ").next()?;
        Some(match name {
            "本周" => ("week", 0),
            "上周" => ("week", 1),
            "本月" => ("month", 0),
            "上月" => ("month", 1),
            other => {
                let (count, unit) = other.strip_prefix("前 ")?.split_once(' ')?;
                let unit = match unit {
                    "周" => "week",
                    "月" => "month",
                    _ => return None,
                };
                (unit, count.parse().ok()?)
            }
        })
    })
}

/// Reach `本周`, `上周`, `本月` or `上月` with the header's own controls: the
/// week/month pill, then the adjacent-period steps.
pub fn choose(app: &mut Headless, name: &str) -> Result<(), String> {
    use super::FlowActions;
    let target = match name {
        "本周" => ("week", 0),
        "上周" => ("week", 1),
        "本月" => ("month", 0),
        "上月" => ("month", 1),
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
