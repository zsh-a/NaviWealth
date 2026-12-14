//! Comparisons use recorded days, not zero-filled gaps. Paired observations
//! describe the owner's history only, and never imply a cause.
use super::*;

type Series = Vec<(Day, i64)>;
fn mean(series: &Series, kind: Kind) -> i64 {
    let total = series.iter().map(|(_, v)| *v).sum::<i64>();
    let count = series.len() as i64;
    if matches!(kind, Kind::Sleep | Kind::ActivitySleep | Kind::Steps) {
        total / count
    } else {
        (total + count / 2) / count
    }
}
fn display(kind: Kind, value: i64, zh: bool) -> String {
    match kind {
        Kind::Weight => format!("{:.1} kg", value as f64 / 10.),
        Kind::Protein => format!("{:.1} g", value as f64 / 10.),
        Kind::Sleep | Kind::ActivitySleep => format!("{} min", value / 60),
        Kind::Steps => format!("{value} {}", if zh { "步" } else { "steps" }),
        _ => format!("{value} kcal"),
    }
}

fn median(mut values: Vec<i64>) -> i64 {
    values.sort_unstable();
    let mid = values.len() / 2;
    (values[mid] + values[(values.len() - 1) / 2]) / 2
}

/// Compare each recent observation with its own weekday, not a mixture
/// of working days and weekends. One unusual day cannot drive the notice.
fn typical_shift(prior: &Series, recent: &Series) -> Option<(usize, i64, i64)> {
    let mut shifts = Vec::new();
    let mut spread = Vec::new();
    for (day, value) in recent {
        let sample = prior
            .iter()
            .filter(|(date, _)| date.0.weekday() == day.0.weekday())
            .map(|(_, v)| *v)
            .collect::<Vec<_>>();
        if sample.len() < 2 {
            continue;
        }
        let baseline = median(sample.clone());
        shifts.push(*value - baseline);
        spread.extend(sample.into_iter().map(|v| (v - baseline).abs()));
    }
    (shifts.len() >= 3).then(|| (shifts.len(), median(shifts), median(spread)))
}

fn material(kind: Kind, old: i64, delta: i64) -> bool {
    match kind {
        Kind::Sleep => delta <= -1800,
        Kind::Weight => delta.abs() >= 8,
        Kind::Steps => delta <= -1000 && -delta * 4 >= old,
        Kind::Protein => delta.abs() >= 100 && delta.abs() * 5 >= old,
        _ => delta.abs() >= 200 && delta.abs() * 5 >= old,
    }
}

impl Snapshot {
    pub(super) fn health(&self, out: &mut Overview, daily: &BTreeMap<Day, Daily>) {
        let end = self.today.plus_days(-1);
        let say = |en, zh| self.words(en, zh);
        for (kind, dimension, label, priority) in [
            (Kind::Sleep, Dimension::Sleep, say("Sleep", "睡眠"), 85),
            (
                Kind::Energy,
                Dimension::Nutrition,
                say("Energy intake", "摄入热量"),
                76,
            ),
            (
                Kind::Protein,
                Dimension::Protein,
                say("Protein", "蛋白质"),
                69,
            ),
            (Kind::Weight, Dimension::Weight, say("Weight", "体重"), 78),
            (
                Kind::Steps,
                Dimension::Steps,
                say("Daily steps", "步数"),
                66,
            ),
        ] {
            let series: Series = daily
                .iter()
                .filter_map(|(d, s)| {
                    let v = match kind {
                        Kind::Sleep => s.sleep,
                        Kind::Energy => s.kcal,
                        Kind::Protein => s.protein,
                        Kind::Weight => s.weight,
                        Kind::Steps => s.steps,
                        _ => None,
                    }?;
                    Some((*d, v))
                })
                .collect();
            let (recent, prior): (Series, Series) = series
                .into_iter()
                .partition(|(d, _)| end.days_since(*d) < 7);
            let fmt = |v| display(kind, v, self.zh);
            let goal = match kind {
                Kind::Energy => self.kcal_goal,
                Kind::Weight => self.kg_goal,
                _ => None,
            };
            let suffix = goal
                .map(|v| format!(" · {} {}", say("goal", "目标"), fmt(v)))
                .unwrap_or_default();
            if prior.len() >= 7 {
                out.profile.push((
                    kind,
                    format!(
                        "{label} · {} · n={}{}",
                        fmt(mean(&prior, kind)),
                        prior.len(),
                        suffix
                    ),
                ));
            } else if let Some(g) = goal {
                out.profile.push((
                    kind,
                    format!("{label} · {} {}", say("goal", "目标"), fmt(g)),
                ));
            }
            if recent.is_empty()
                && prior.len() >= 14
                && !out.findings.iter().any(|f| f.kind == Kind::Gap)
            {
                let (date, value) = *prior.last().unwrap();
                out.findings.push(Finding {
                    kind: Kind::Gap,
                    priority: 52,
                    title: format!(
                        "{label} · {}",
                        say("7 days without a log", "近 7 天没有记录")
                    ),
                    detail: format!("{} {date}", say("Last entry", "上次记录")),
                    basis: format!(
                        "{} · n={}",
                        say("Preceding 28 days", "再前 28 天"),
                        prior.len()
                    ),
                    evidence: vec![(date, fmt(value))],
                    target: self.report(dimension, end, 35, Spending::default()),
                });
            }
            if recent.len() < 3 || prior.len() < 7 {
                continue;
            }
            let now = mean(&recent, kind);
            let old = mean(&prior, kind);
            if !material(kind, old, now - old) {
                continue;
            }
            let matched = typical_shift(&prior, &recent);
            let persistent = matched.is_some_and(|(_, shift, noise)| {
                shift.signum() == (now - old).signum()
                    && material(kind, old, shift)
                    && shift.abs() >= noise * 2
            });
            let confidence = match matched {
                Some((days, shift, noise)) => {
                    let sign = if shift < 0 { "−" } else { "+" };
                    format!(
                        "{} {days} · {} {sign}{} · {} {}",
                        say("Matched weekdays", "同星期匹配天数"),
                        say("Median shift", "变化中位数"),
                        fmt(shift.abs()),
                        say("Typical variation", "日常波动"),
                        fmt(noise)
                    )
                }
                None => say(
                    "Too few matching weekdays for a Today notice",
                    "可匹配的同星期记录不足，仅供查看",
                )
                .into(),
            };
            let bonus = if goal.is_some_and(|g| (now - g).abs() > (old - g).abs()) {
                12
            } else {
                0
            };
            let Target::Report(mut request) = self.report(dimension, end, 7, Spending::default())
            else {
                unreachable!()
            };
            request.previous.from = end.plus_days(-34);
            out.findings.push(Finding {
                kind,
                priority: if persistent { priority + bonus } else { 0 },
                title: if kind == Kind::Weight {
                    format!(
                        "{} · {}",
                        say("7-day average weight", "近 7 天均重"),
                        fmt(now)
                    )
                } else {
                    format!("{label} · {} → {}", fmt(old), fmt(now))
                },
                detail: if kind == Kind::Weight {
                    format!(
                        "{} {}{suffix}",
                        say("Previous 28-day average", "此前 28 天均重"),
                        fmt(old)
                    )
                } else {
                    format!(
                        "{}{}",
                        say("28-day baseline vs last 7 days", "前 28 天与近 7 天日均值"),
                        suffix
                    )
                },
                basis: format!(
                    "{} – {end} · {} {} / {}\n{confidence}",
                    end.plus_days(-34),
                    say("Days logged", "记录天数"),
                    prior.len(),
                    recent.len()
                ),
                evidence: vec![],
                target: Target::Report(request),
            });
        }
        self.pairs(out, daily);
    }
    fn pairs(&self, out: &mut Overview, daily: &BTreeMap<Day, Daily>) {
        let say = |en, zh| self.words(en, zh);
        let mut steps = daily
            .iter()
            .filter_map(|(d, s)| {
                let next = daily.get(&d.plus_days(1))?.sleep?;
                Some((*d, s.steps?, next))
            })
            .collect::<Vec<_>>();
        steps.sort_by_key(|(_, n, _)| *n);
        let mut activity = [Series::new(), Series::new()];
        if steps.len() >= 8 {
            let pivot = steps[steps.len() / 2].1;
            for (d, n, sleep) in &steps {
                activity[usize::from(*n >= pivot)].push((*d, *sleep));
            }
        }
        let mut delivery = [Series::new(), Series::new()];
        let mut weekend = [Series::new(), Series::new()];
        for (&d, s) in daily {
            if let Some(kcal) = s.kcal
                && s.logged
            {
                delivery[usize::from(s.delivery > 0)].push((d, kcal));
                weekend[usize::from(d.0.weekday().to_monday_one_offset() > 5)].push((d, kcal));
            }
        }
        for (kind, [base, group], heading, minimum) in [
            (
                Kind::Delivery,
                delivery,
                say("No delivery tag / delivery tag", "未标外卖 / 标有外卖"),
                200,
            ),
            (
                Kind::ActivitySleep,
                activity,
                say(
                    "Next sleep after lower / higher steps",
                    "低步数日 / 高步数日的次日睡眠",
                ),
                1800,
            ),
            (
                Kind::Weekend,
                weekend,
                say("Weekdays / weekends", "工作日 / 周末"),
                150,
            ),
        ] {
            if base.len() < 4 || group.len() < 4 {
                continue;
            }
            let a = mean(&base, kind);
            let b = mean(&group, kind);
            let fmt = |v| display(kind, v, self.zh);
            let spend = |rows: &Series| {
                rows.iter().map(|(d, _)| daily[d].spending).sum::<i128>() / rows.len() as i128
            };
            let mut detail = format!("{} / {} · n={}/{}", fmt(a), fmt(b), base.len(), group.len());
            let mut notable = (a - b).abs() >= minimum;
            if kind == Kind::Weekend {
                let (x, y) = (spend(&base), spend(&group));
                notable |= (x - y).abs() >= 3000;
                detail = format!("{} / {} · {detail}", money(x), money(y));
            }
            let mut evidence = Vec::new();
            for (is_group, part) in [(false, &base), (true, &group)] {
                for &(day, value) in part {
                    let s = &daily[&day];
                    let extra = match kind {
                        Kind::Delivery => {
                            if is_group {
                                money(s.delivery)
                            } else {
                                say("Untagged", "未标外卖").into()
                            }
                        }
                        Kind::Weekend => money(s.spending),
                        _ => format!(
                            "{} {} → {}",
                            s.steps.unwrap(),
                            say("steps", "步"),
                            day.plus_days(1)
                        ),
                    };
                    evidence.push((day, format!("{extra} · {}", fmt(value))));
                }
            }
            evidence.sort_by_key(|(day, _)| std::cmp::Reverse(*day));
            let method = match kind {
                Kind::ActivitySleep => format!(
                    "{} {} {}",
                    say("Split at upper median", "按步数上中位数"),
                    steps[steps.len() / 2].1,
                    say("steps, paired with next morning", "分组，配对次日睡眠")
                ),
                Kind::Delivery => say(
                    "Delivery keyword in merchant or note; recorded days only",
                    "商家或备注含“外卖”、takeout 或 food delivery，限同时有收支与饮食记录的日期",
                )
                .into(),
                _ => say(
                    "Recorded spending and energy per paired day",
                    "仅比较同时有支出与饮食记录的日期，按日平均",
                )
                .into(),
            };
            out.findings.push(Finding {
                kind,
                priority: if notable { 61 } else { 0 },
                title: heading.into(),
                detail,
                basis: format!(
                    "{method} · {}",
                    say("35 days, association only", "近 35 天，不代表因果关系")
                ),
                evidence,
                target: Target::Days,
            });
        }
    }
}
