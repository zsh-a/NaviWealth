//! Actionable checks derived from confirmed facts. No queue, network or persisted
//! finding: closing a gap removes it on the next publication.
use super::*;
use crate::features::{
    dining,
    goals::{Cycle, Goal, Kind as Condition, Native, State},
    metrics::{Domain, Metric, Windows},
    reminders,
    review::today_projection,
};
use navi_extensions::TodayMeal;

fn meal_name(meal: TodayMeal) -> String {
    match meal {
        TodayMeal::Breakfast => copy("Breakfast", "早餐"),
        TodayMeal::Lunch => copy("Lunch", "午餐"),
        TodayMeal::Dinner => copy("Dinner", "晚餐"),
    }
}

fn scheduled(day: Day) -> impl Iterator<Item = reminders::Rule> {
    reminders::all()
        .into_iter()
        .filter(move |r| {
            r.state == reminders::State::On
                && r.rule.until.is_none_or(|d| d >= day.0)
                && (matches!(r.rule.when, reminders::When::Change {})
                    || r.rule.when.on(day.0).is_some())
        })
        .map(|r| r.rule)
}

pub(super) fn missing(day: Day) -> Option<Finding> {
    // The action opens a meal draft in the conversation. Leave the slot
    // for actionable local findings when there is no configured account.
    settings::ready_account()?;
    let gap = today_projection::meal_gap(day)?;
    let meal = gap.meal;
    use navi_health::meal::MealSlot;
    let slot = match meal {
        TodayMeal::Breakfast => MealSlot::Breakfast,
        TodayMeal::Lunch => MealSlot::Lunch,
        TodayMeal::Dinner => MealSlot::Dinner,
    };
    if scheduled(day).any(|rule| rule.meal_gap() == Some(slot)) {
        return None;
    }
    let name = meal_name(meal);
    let period = match meal {
        TodayMeal::Breakfast => 6..11,
        TodayMeal::Lunch => 11..15,
        TodayMeal::Dinner => 17..22,
    };
    let entries = finance::transactions_snapshot();
    dining::observe_changes();
    let matches = dining::purchases(&entries, day)
        .filter(|t| {
            !t.time_unknown
                && period.contains(&t.at.hour())
                && t.purchase().is_some_and(|(c, _)| {
                    t.amount_in(&navi_finance::account::defaults::expense("餐饮").in_currency(c))
                        > 0
                })
                && !dining::is_linked(&t.id)
        })
        .take(3)
        .collect::<Vec<_>>();
    let basis = format!(
        "{} {} {}",
        copy("Logged on", "过去 7 天有"),
        gap.recorded,
        copy(
            "of the last 7 days. Only confirmed meals count.",
            "天记过这餐，仅统计已确认的餐食。"
        )
    );
    let detail = match matches.as_slice() {
        [entry] => {
            let (currency, amount) = entry.purchase()?;
            format!(
                "{} · {} {} {}",
                copy("Unlinked payment", "未关联付款"),
                clock::transaction_time(entry),
                entry.payee,
                crate::i18n::money_format::format_wide(i128::from(amount), currency)
            )
        }
        [] => copy("No meal logged yet.", "今天还没有这餐的记录。"),
        _ => copy(
            "Several payments could match. Check before linking.",
            "有多笔可能相关的付款，请核对后再关联。",
        ),
    };
    Some(Finding {
        kind: Kind::MissingMeal,
        notice: true,
        title: format!("{name} · {}", copy("Add a meal?", "要补记吗？")),
        detail,
        basis,
        evidence: Vec::new(),
        target: Target::MissingMeal { day, meal },
    })
}

pub(super) fn native(g: &[Goal], day: Day) -> (Option<i64>, Option<i64>, Option<i64>) {
    let value = |source: Native| {
        g.iter()
            .find(|g| g.id == source.id() && g.plan.active(day))
            .map(|g| g.plan.value)
    };
    (
        value(Native::Budget),
        value(Native::Energy),
        value(Native::Weight),
    )
}

fn assess(goal: &Goal, today: Day, windows: &mut Windows) -> Option<Finding> {
    let plan = &goal.plan;
    if plan.state != State::Active
        || matches!(plan.native(), Some(Native::Budget))
        || !plan.spec.available()
        || plan.start.is_some_and(|d| today < d)
    {
        return None;
    }
    // Don't call a running period a shortfall. A spending cap or current
    // allocation can, however, be outside its bounds already.
    let live = plan.spec.metric == Metric::Allocation
        || (plan.kind == Condition::Limit
            && matches!(
                plan.spec.metric,
                Metric::Spending | Metric::PersonalCost | Metric::DeliveryCost
            ));
    let yesterday = today.plus_days(-1);
    let day = if live && plan.active(today) {
        today
    } else {
        yesterday
    };
    if !plan.active(day) || goal.effective.is_some_and(|d| d > day) {
        return None;
    }
    let progress = goal.progress_in(day, windows)?;
    let from = progress.span.from;
    let end = match plan.cycle {
        Cycle::Day => day,
        Cycle::Month => Day(day.0.last_of_month()),
        Cycle::Week => crate::features::metrics::Calendar::new(
            navi_health::review::Period::Week,
            day,
            0,
            crate::i18n::s().week_start(),
        )
        .current()
        .from
        .plus_days(6),
        Cycle::Once => plan.deadline?,
    };
    let through = plan.deadline.map_or(end, |d| d.min(end));
    if (!live && through >= today) || progress.met != Some(false) {
        return None;
    }
    let unit = plan.spec.unit();
    let actual = progress.point.display(unit);
    let title = if matches!(plan.native(), Some(Native::Allocation(_))) {
        format!(
            "{} · {}",
            plan.label(),
            copy("Allocation drift", "配置偏离")
        )
    } else {
        format!("{} · {actual}", plan.label())
    };
    let mut detail = format!("{} · {}", plan.condition(), progress.span.label());
    if let Some(gap) = progress.difference(plan) {
        detail.push_str(&format!(" · {gap}"));
    }
    let mut basis = plan.spec.basis();
    if let Some(note) = progress.point.note(progress.span) {
        basis.push_str(&format!(" · {note}"))
    }
    if plan.spec.metric == Metric::Allocation {
        basis.push_str(&format!(" · {actual}"))
    }
    let evidence = if plan.spec.metric.domain() == Domain::Assets {
        Vec::new()
    } else {
        vec![(day, plan.label())]
    };
    Some(Finding {
        kind: Kind::Goal,
        notice: true,
        title,
        detail,
        basis,
        evidence,
        target: Target::Goal {
            id: goal.id.clone(),
            revision: goal.revision,
            from,
            through,
        },
    })
}

pub(super) fn deviations(goals: &[Goal], day: Day) -> Vec<Finding> {
    if goals.is_empty() {
        return vec![];
    }
    let mut windows = Windows::default();
    let explicit: Vec<_> = scheduled(day)
        .filter_map(|r| r.goal_id().map(str::to_owned))
        .collect();
    goals
        .iter()
        // A chosen tolerance band is more specific than the provider's exact weight.
        .filter(|g| {
            !matches!(g.plan.native(), Some(Native::Allocation(_)))
                || !goals.iter().any(|band| {
                    band.plan.active(day)
                        && band.plan.spec == g.plan.spec
                        && band.plan.kind == Condition::Range
                        && band.plan.native().is_none()
                })
        })
        .filter(|g| !explicit.contains(&g.id))
        .filter_map(|g| assess(g, day, &mut windows))
        .collect()
}

pub(super) fn merged(
    mut overview: Overview,
    assets: Overview,
    meal: Option<Finding>,
    targets: Vec<Finding>,
) -> Overview {
    let mut rows = Vec::new();
    rows.extend(meal);
    rows.extend(targets);
    rows.extend(assets.findings);
    // Place one instance of each subject/period. Feedback uses the same key.
    rows.append(&mut overview.findings);
    let mut seen = std::collections::BTreeSet::new();
    rows.retain(|f| seen.insert(f.key()));
    overview.findings = rows;
    overview
}

impl AssetSnapshot {
    pub(super) fn cash_and_valuation(&self, output: &mut Overview) {
        use crate::features::finance::portfolio::current;
        let Ok(p) = current::compute(&self.entries, &self.book, &self.rates, &[], self.today.0)
        else {
            return;
        };
        let say = |en, zh| self.words(en, zh);
        if !p.excluded.is_empty() || !p.at_cost.is_empty() {
            let mut why = Vec::new();
            if !p.excluded.is_empty() {
                let units = p
                    .excluded
                    .keys()
                    .map(|c| c.code())
                    .collect::<Vec<_>>()
                    .join("、");
                why.push(format!("{} {units}", say("Missing rates:", "缺少汇率")));
            }
            if !p.at_cost.is_empty() {
                let names = p
                    .at_cost
                    .iter()
                    .take(3)
                    .map(|(_, n)| n.as_str())
                    .collect::<Vec<_>>()
                    .join("、");
                why.push(format!("{} {names}", say("Using cost:", "按成本估值")));
            }
            output.findings.push(Finding {
                kind: Kind::Valuation,
                notice: true,
                title: say("Check asset valuations", "核对资产估值").into(),
                detail: why.join(" · "),
                basis: format!(
                    "{} · {}",
                    date_label(self.today, self.today, self.zh),
                    say(
                        "Allocation checks wait for complete prices and FX.",
                        "报价与汇率补齐前，暂停判断配置偏差。"
                    )
                ),
                target: Target::Assets,
                evidence: vec![],
            });
        }
        // A negative book balance without an earlier positive balance may
        // simply indicate an account whose opening balance was never entered.
        let Some(start) = self.today.0.yesterday().ok() else {
            return;
        };
        let Ok(prior) = navi_finance::journal::own_balances_checked(
            self.entries.iter().filter(|t| t.at.date() <= start),
        ) else {
            return;
        };
        for (account, &now) in &p.balances {
            if now >= 0 || account.kind() != AccountKind::Assets || !account.is_cash() {
                continue;
            }
            let Some(&was) = prior.get(account).filter(|n| **n > 0) else {
                continue;
            };
            let amount =
                |v: i64| crate::i18n::money_format::format_wide(i128::from(v), account.currency());
            output.findings.push(Finding {
                kind: Kind::Shortfall,
                notice: true,
                title: format!(
                    "{} · {}",
                    account.name(),
                    say("Negative ledger balance", "账面余额不足")
                ),
                detail: format!("{} → {}", amount(was), amount(now)),
                basis: say(
                    "Compare the opening balance and today's postings with your account.",
                    "请核对期初余额和今天的收支、转账。",
                )
                .into(),
                evidence: vec![(self.today, amount(now))],
                target: Target::Account(account.to_string()),
            });
        }
    }
}
