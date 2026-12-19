//! Derived on demand from the exact full populations behind the report.
//! The provider and the owner see the same dated, source-bound statements.
use super::{analysis::Evidence, *};
use crate::i18n::money_format::format_wide;
use navi_finance::review::drivers;
use std::collections::BTreeSet;

pub struct Explanation {
    amounts: Option<drivers::Comparison>,
    pub quality: String,
    pub trend: Option<String>,
    pub contributors: Vec<String>,
    pub recurring: Vec<String>,
    pub repeats: Vec<(Day, String)>,
}

fn signed(v: i128, currency: Currency) -> String {
    format!(
        "{}{}",
        if v > 0 { "+" } else { "" },
        format_wide(v, currency)
    )
}

fn payments(rows: &[Evidence]) -> impl Iterator<Item = (&str, i64)> {
    rows.iter()
        .filter_map(|r| Some((r.id.as_deref()?, r.value)))
}

pub(super) fn regular(days: &[Day]) -> bool {
    let [.., a, b, c] = days else { return false };
    [6..=8, 26..=33]
        .iter()
        .any(|range| range.contains(&c.days_since(*b)) && range.contains(&b.days_since(*a)))
}

#[derive(Default)]
struct Patterns {
    repeats: Vec<(Day, String)>,
    recurring: Vec<String>,
}

fn patterns(rows: &[Vec<Evidence>; 2], req: &Request) -> Patterns {
    if req.group.health() {
        return Patterns::default();
    }
    let currency = req.currency;
    let mut entries = BTreeMap::new();
    for row in rows.iter().flatten().filter(|r| r.named) {
        *entries
            .entry((row.day, &row.label, &row.id))
            .or_insert(0_i128) += i128::from(row.value);
    }
    let mut groups = BTreeMap::new();
    for ((day, merchant, _), value) in entries {
        if value > 0 {
            *groups.entry((day, merchant, value)).or_insert(0usize) += 1;
        }
    }
    let mut by_payee = BTreeMap::new();
    for &(day, name, value) in groups.keys() {
        by_payee
            .entry((name, value))
            .or_insert_with(Vec::new)
            .push(day);
    }
    let mut recurring = by_payee
        .into_iter()
        .filter(|(_, days)| {
            regular(days) && days.last().is_some_and(|day| *day >= req.current.from)
        })
        .collect::<Vec<_>>();
    recurring.sort_by_key(|((_, amount), _)| std::cmp::Reverse(*amount));
    let recurring = recurring
        .into_iter()
        .take(3)
        .map(|((merchant, value), days)| {
            let dates = days[days.len() - 3..]
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            format!(
                "{merchant} · {} × 3\n{}",
                format_wide(value, currency),
                dates.join(" · ")
            )
        })
        .collect();
    let repeats = groups
        .into_iter()
        .filter(|((day, _, _), _)| *day >= req.current.from)
        .rev()
        .filter(|(_, n)| *n >= 2)
        .take(3)
        .map(|((day, merchant, value), n)| {
            (
                day,
                format!("{merchant} · {} × {n}", format_wide(value, currency)),
            )
        })
        .collect();
    Patterns { repeats, recurring }
}

/// Three consecutive equal windows ending at the selected end date.
/// No interpolation. Finance compares net totals, health recorded-day means.
fn trend(req: &Request, rows: &[Evidence]) -> Option<String> {
    let len = (req.current.to.days_since(req.current.from) + 1) / 3;
    if len < 3 {
        return None;
    }
    let mut days = [BTreeSet::new(), BTreeSet::new(), BTreeSet::new()];
    let mut values: [Total; 3] = Default::default();
    for r in rows {
        let i = (req.current.to.days_since(r.day) / len) as usize;
        if i >= 3 {
            continue;
        }
        days[2 - i].insert(r.day);
        let bucket = &mut values[2 - i];
        bucket.value = bucket.value.checked_add(r.value)?;
    }
    for (v, d) in values.iter_mut().zip(days) {
        if d.len() < 2 {
            return None;
        }
        v.count = d.len();
    }
    let direction = |a: &Total, b: &Total| {
        let factor = |v: &Total| {
            if req.group.health() {
                v.count as i128
            } else {
                1
            }
        };
        (i128::from(b.value) * factor(a)).cmp(&(i128::from(a.value) * factor(b)))
    };
    use std::cmp::Ordering::*;
    let pattern = match (
        direction(&values[0], &values[1]),
        direction(&values[1], &values[2]),
    ) {
        (Greater, Greater) => copy("Rising", "连续上升"),
        (Less, Less) => copy("Falling", "连续下降"),
        (Greater, Less) => copy("Rose, then fell", "先升后降"),
        (Less, Greater) => copy("Fell, then rose", "先降后升"),
        _ => copy("Three periods", "三期对比"),
    };
    let figures = values.map(|v| v.figure(req)).join(" → ");
    Some(format!(
        "{pattern} · {len} {} · {figures}",
        copy("days each", "天一期")
    ))
}

impl Report {
    pub fn verified_rows(&self) -> Option<[Vec<Evidence>; 2]> {
        self.revision?;
        let rows = self.request.evidence();
        let mut fresh = self.request.summarize(&rows).ok()?;
        fresh.blocks.clone_from(&self.blocks);
        (fresh == *self).then_some(rows)
    }
    pub fn explanation(&self) -> Option<Explanation> {
        Explanation::from_rows(self, &self.verified_rows()?).ok()
    }
}

impl Explanation {
    pub(super) fn from_rows(r: &Report, rows: &[Vec<Evidence>; 2]) -> Result<Self, String> {
        let request = &r.request;
        let health = request.group.health();
        let [now, prior] = rows;
        let coverage = |span: Span, entries: &[Evidence]| {
            let dates = entries.iter().map(|r| r.day).collect::<BTreeSet<_>>();
            format!("{}/{}", dates.len(), span.to.days_since(span.from) + 1)
        };
        let quality = format!(
            "{} · {} → {}",
            copy("Days with matching records", "有匹配记录的天数"),
            coverage(request.previous, prior),
            coverage(request.current, now)
        );
        let amounts = if health {
            None
        } else {
            Some(
                drivers::compare(payments(prior), payments(now))
                    .map_err(|_| "analysis_output_limit")?,
            )
        };
        let mut contributors = Vec::new();
        if !health
            && r.now.count > 0
            && r.before.count > 0
            && !matches!(request.group, Dimension::Day | Dimension::Repeat)
        {
            let mut rest = i128::from(r.now.value) - i128::from(r.before.value);
            for g in r.groups.iter().take(3) {
                let delta = i128::from(g.now.value) - i128::from(g.before.value);
                if delta == 0 {
                    continue;
                }
                rest -= delta;
                let name = if g.name.is_empty() {
                    copy("Unspecified", "未填写")
                } else {
                    g.name.clone()
                };
                contributors.push(format!("{name} · {}", signed(delta, request.currency)));
            }
            if rest != 0 {
                contributors.push(format!(
                    "{} · {}",
                    copy("All other groups", "其余合计"),
                    signed(rest, request.currency)
                ));
            }
        }
        let Patterns { repeats, recurring } = patterns(rows, request);
        Ok(Self {
            amounts,
            quality,
            trend: trend(request, now),
            contributors,
            repeats,
            recurring,
        })
    }

    pub fn changes(&self, req: &Request) -> Option<[String; 3]> {
        let d = self.amounts?;
        let e = d.effects()?;
        let money = |v| format_wide(v, req.currency);
        let delta = |v| signed(v, req.currency);
        Some([
            format!(
                "{} {} → {} · {}",
                copy("Payments", "消费笔数"),
                d.before.payments,
                d.now.payments,
                delta(e.frequency)
            ),
            format!(
                "{} {} → {} · {}",
                copy("Mean payment", "单笔均额"),
                money(d.before.average()?),
                money(d.now.average()?),
                delta(e.ticket)
            ),
            format!(
                "{} · {}",
                copy("Refund effect", "退款影响"),
                delta(e.refunds)
            ),
        ])
    }
    pub fn outliers(&self, req: &Request) -> Option<String> {
        let d = self.amounts?;
        if d.large_count == 0 {
            return None;
        }
        let money = |v| format_wide(v, req.currency);
        Some(format!(
            "{} {} · {} {} · {} {}",
            copy("Previous median", "上期中位数"),
            money(d.baseline?.into()),
            d.large_count,
            copy("large payments", "笔大额支出"),
            copy("Net without them", "排除后净支出"),
            money(d.now.net() - i128::from(d.large_total))
        ))
    }
    pub fn budget_left(&self, req: &Request, pct: u8) -> Option<String> {
        let day = clock::today();
        if req.currency != Currency::CNY
            || req.current.to != day
            || req.current.from.0 != day.0.first_of_month()
        {
            return None;
        }
        let limit = finance::monthly_budget()?;
        let simulation = self.amounts?.now.reduce(pct)?;
        let all = navi_finance::review::spending_in(
            &finance::transactions_snapshot(),
            req.current.from.0,
            day.0,
            req.currency,
        );
        let remaining = i128::from(limit) - i128::from(all.total) + simulation.saved;
        Some(format!(
            "{} {}",
            copy("Monthly budget left in this scenario", "模拟后本月预算余额"),
            format_wide(remaining, req.currency)
        ))
    }
    pub fn scenario(&self, req: &Request, pct: u8) -> Option<String> {
        let simulation = self.amounts?.now.reduce(pct)?;
        let money = |v| format_wide(v, req.currency);
        Some(format!(
            "{} {pct}% · {} {} · {} {}",
            copy("If purchases fell", "若正支出减少"),
            copy("Saved", "可少花"),
            money(simulation.saved),
            copy("Net spending", "净支出"),
            money(simulation.net)
        ))
    }
    pub fn highlight(&self, req: &Request, key: &str) -> Option<String> {
        match key {
            "drivers" => self.changes(req).map(|lines| lines.join("\n")),
            "trend" => self.trend.clone(),
            "scenario" => self.scenario(req, req.reduce_percent?),
            _ => None,
        }
    }
    pub(super) fn facts(&self, req: &Request) -> Value {
        json!({"coverage":self.quality,"drivers":self.changes(req),"trend":self.trend,"large_payments":self.outliers(req),
            "group_contributions":self.contributors,"possible_repeats":self.repeats,"possible_recurring":self.recurring,"scenario":self.highlight(req,"scenario")})
    }
}
