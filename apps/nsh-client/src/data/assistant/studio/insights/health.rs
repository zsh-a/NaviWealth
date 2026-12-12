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
                out.profile.push(format!(
                    "{label} · {} · n={}{}",
                    fmt(mean(&prior, kind)),
                    prior.len(),
                    suffix
                ));
            } else if let Some(g) = goal {
                out.profile
                    .push(format!("{label} · {} {}", say("goal", "目标"), fmt(g)));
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
            let changed = match kind {
                Kind::Sleep => old - now >= 1800,
                Kind::Weight => (now - old).abs() >= 8,
                Kind::Steps => old - now >= 1000 && now * 4 <= old * 3,
                Kind::Protein => (now - old).abs() >= 100 && (now - old).abs() * 5 >= old,
                _ => (now - old).abs() >= 200 && (now - old).abs() * 5 >= old,
            };
            if !changed {
                continue;
            }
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
                priority: priority + bonus,
                title: format!("{label} · {} → {}", fmt(old), fmt(now)),
                detail: format!(
                    "{}{}",
                    say("28-day baseline vs last 7 days", "前 28 天与近 7 天日均值"),
                    suffix
                ),
                basis: format!(
                    "{} – {end} · {} {} / {}",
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
            if kind == Kind::Weekend {
                let (x, y) = (spend(&base), spend(&group));
                if (a - b).abs() < minimum && (x - y).abs() < 3000 {
                    continue;
                }
                detail = format!("{} / {} · {detail}", money(x), money(y));
            } else if (a - b).abs() < minimum {
                continue;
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
                    say("Split at median", "按步数中位数"),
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
                priority: 61,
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
