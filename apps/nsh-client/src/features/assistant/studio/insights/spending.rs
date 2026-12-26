//! CNY spending and closing balances. Amounts stay in minor units.
use super::*;
use navi_finance::{
    attribution::{self, Outcome},
    journal,
};

#[derive(Default)]
struct Visits {
    current: usize,
    prior: usize,
    last_month: usize,
    amounts: BTreeMap<i128, Vec<Day>>,
    payments: Vec<(Day, i128)>,
}

impl Snapshot {
    pub(super) fn spending(&self, out: &mut Overview, daily: &mut BTreeMap<Day, Daily>) {
        let today = self.today;
        let say = |en, zh| self.words(en, zh);
        let mut prior = Vec::new();
        let mut largest = None;
        let mut categories = BTreeMap::<Account, [i128; 2]>::new();
        let mut visits = BTreeMap::<&str, Visits>::new();
        let mut counts = [0usize; 2];
        let mut monthly = 0_i128;
        let start = self
            .entries
            .partition_point(|t| t.at.date() < today.plus_days(-99).0);
        for t in &self.entries[start..] {
            let day = Day(t.at.date());
            let age = today.days_since(day);
            if age < 0 {
                continue;
            }
            let mut net = 0_i128;
            let mut matched = false;
            for p in &t.postings {
                if p.account.kind() != AccountKind::Expenses
                    || p.account.currency() != Currency::CNY
                {
                    continue;
                }
                matched = true;
                net += i128::from(p.amount);
                if age < 14 {
                    categories.entry(p.account.clone()).or_default()[usize::from(age >= 7)] +=
                        i128::from(p.amount);
                }
            }
            if !matched {
                continue;
            }
            if age < 14 {
                counts[usize::from(age >= 7)] += 1;
            }
            if day.0 >= today.0.first_of_month() {
                monthly += net;
            }
            let merchant = t.payee.trim();
            if let Some(sample) = daily.get_mut(&day) {
                sample.logged = true;
                sample.spending += net;
            }
            if net <= 0 {
                continue;
            }
            if (7..35).contains(&age) {
                prior.push(net);
            }
            if age < 7 {
                largest = largest.max(Some((net, day, merchant)));
            }
            if merchant.is_empty() || merchant.len() > 1024 {
                continue;
            }
            let v = visits.entry(merchant).or_default();
            v.current += usize::from(age < 7);
            v.prior += usize::from((7..14).contains(&age));
            v.last_month += usize::from((1..=28).contains(&age));
            v.amounts.entry(net).or_default().push(day);
            v.payments.push((day, net));
        }
        let date = |day| date_label(day, today, self.zh);
        let recent = format!("{} – {}", date(today.plus_days(-6)), date(today));
        if let Some((name, v)) = visits
            .iter()
            .filter(|(_, v)| v.last_month >= 3)
            .max_by_key(|(_, v)| v.last_month)
        {
            out.profile.push((
                Kind::Frequent,
                format!(
                    "{} · {name} × {}",
                    say("Most frequent in 28 days", "过去 28 天常去"),
                    v.last_month
                ),
            ));
        }
        if let Some(budget) = self.budget {
            let limit = i128::from(budget);
            let elapsed = i128::from(today.0.day());
            let days = i128::from(today.0.days_in_month());
            out.profile.push((
                Kind::Budget,
                format!(
                    "{} · {} / {}",
                    say("Monthly spending", "本月支出"),
                    money(monthly),
                    money(limit)
                ),
            ));
            let pace = limit * elapsed / days;
            if monthly > pace {
                out.findings.push(Finding {
                    kind: Kind::Budget,
                    notice: monthly > limit,
                    title: format!(
                        "{} {}",
                        if monthly > limit {
                            say("Over budget by", "本月已超预算")
                        } else {
                            say("Ahead of budget pace by", "本月支出快于均匀进度")
                        },
                        money(monthly - if monthly > limit { limit } else { pace })
                    ),
                    detail: format!(
                        "{} {} / {}",
                        say("Spent", "已支出"),
                        money(monthly),
                        money(limit)
                    ),
                    basis: format!(
                        "{} {elapsed}/{days} · {}",
                        say("Even pace", "按天均分"),
                        money(pace)
                    ),
                    evidence: vec![],
                    target: self.report(
                        Dimension::Category,
                        today,
                        i32::from(today.0.day()),
                        Spending::default(),
                    ),
                });
            }
        }
        if let Some((amount, day, name)) = largest
            && let Some((median, threshold)) =
                navi_finance::review::drivers::large_payment_rule(&mut prior)
            && amount >= threshold
        {
            out.findings.push(Finding {
                kind: Kind::Large,
                notice: true,
                title: format!("{} {}", say("Large expense", "单笔支出较高"), money(amount)),
                detail: format!(
                    "{} · {}",
                    date(day),
                    if name.is_empty() {
                        say("No merchant", "未填写商家")
                    } else {
                        name
                    }
                ),
                basis: format!(
                    "{} – {} · {} {} · n={}",
                    date(today.plus_days(-34)),
                    date(today.plus_days(-7)),
                    say("Median positive expense", "正支出中位数"),
                    money(median),
                    prior.len()
                ),
                evidence: vec![(day, money(amount))],
                target: self.report(Dimension::Day, today, 7, Spending::default()),
            });
        }
        if counts.iter().all(|&c| c >= 2)
            && let Some((account, [now, before])) = categories
                .into_iter()
                .filter(|(_, [now, old])| now > old && *now > 0 && *old >= 0)
                .max_by_key(|(_, [a, b])| a - b)
        {
            let label = account.name();
            out.findings.push(Finding {
                kind: Kind::Category,
                notice: false,
                title: format!("{label} · {}", delta(now - before)),
                detail: format!(
                    "{} · {} → {}",
                    say("Last 7 vs prior 7 days", "近 7 天与前 7 天相比"),
                    money(before),
                    money(now)
                ),
                basis: format!(
                    "{} · {}",
                    recent,
                    say("Recorded expenses net of refunds", "已记支出，扣除退款")
                ),
                evidence: vec![],
                target: self.report(
                    Dimension::Merchant,
                    today,
                    7,
                    Spending {
                        category: Some(account),
                        ..Default::default()
                    },
                ),
            });
        }
        if let Some((name, v)) = visits
            .iter()
            .filter(|(_, v)| v.current > 1 && v.current > v.prior)
            .max_by_key(|(_, v)| v.current - v.prior)
        {
            out.findings.push(Finding {
                kind: Kind::Frequent,
                notice: false,
                title: format!("{name} · {} {}", v.current, say("purchases", "笔消费")),
                detail: format!(
                    "{} · {} → {}",
                    say("Last 7 vs prior 7 days", "近 7 天与前 7 天相比"),
                    v.prior,
                    v.current
                ),
                basis: format!(
                    "{recent} · {}",
                    say("Positive purchases only", "仅计正支出笔数")
                ),
                evidence: vec![],
                target: self.report(
                    Dimension::Day,
                    today,
                    7,
                    Spending {
                        merchant: Some(name.to_string()),
                        ..Default::default()
                    },
                ),
            });
        }
        // Report the observed price change, not a claim that the merchant
        // has a subscription. Only contiguous, same-cadence visits qualify.
        for (name, v) in &visits {
            let [.., (a, first), (b, second), (c, last)] = v.payments.as_slice() else {
                continue;
            };
            if first != second
                || second == last
                || today.days_since(*c) >= 7
                || !super::super::explain::regular(&[*a, *b, *c])
            {
                continue;
            }
            out.findings.push(Finding {
                kind: Kind::ChargeChange,
                notice: true,
                title: format!(
                    "{} · {name}",
                    say("Recurring amount changed", "周期付款金额有变化")
                ),
                detail: format!("{} → {}", money(*second), money(*last)),
                basis: say(
                    "Three purchases at a similar interval. Check the receipts.",
                    "同一商户连续三次付款间隔相近，请核对账单。",
                )
                .into(),
                evidence: vec![
                    (*c, money(*last)),
                    (*b, money(*second)),
                    (*a, money(*first)),
                ],
                target: self.report(
                    Dimension::Day,
                    today,
                    100,
                    Spending {
                        merchant: Some(name.to_string()),
                        ..Default::default()
                    },
                ),
            });
        }
        let recurring = visits
            .iter()
            .flat_map(|(name, v)| v.amounts.iter().map(move |(amt, days)| (*name, *amt, days)))
            .filter(|(_, _, days)| {
                super::super::explain::regular(days)
                    && days.last().is_some_and(|day| today.days_since(*day) < 7)
            })
            .max_by_key(|(_, amt, _)| *amt);
        if let Some((name, amt, days)) = recurring {
            out.findings.push(Finding {
                kind: Kind::Regular,
                notice: true,
                title: format!(
                    "{} · {name}",
                    say("Regular payment pattern", "可能是周期扣款")
                ),
                detail: format!("{} × 3", money(amt)),
                basis: say(
                    "Same payee and amount, not a confirmed subscription.",
                    "同一商家、同一金额，尚未确认是订阅。",
                )
                .into(),
                evidence: days
                    .iter()
                    .rev()
                    .take(3)
                    .map(|day| (*day, money(amt)))
                    .collect(),
                target: self.report(
                    Dimension::Day,
                    today,
                    100,
                    Spending {
                        merchant: Some(name.to_string()),
                        ..Default::default()
                    },
                ),
            });
        }
    }
}

impl AssetSnapshot {
    pub(super) fn closings(&self, out: &mut Overview) {
        let end = self.today;
        let start = end.plus_days(-7);
        let n = self.entries.partition_point(|t| t.at.date() <= start.0);
        if n == 0 {
            return;
        }
        let period = format!(
            "{} → {}",
            date_label(start, end, self.zh),
            date_label(end, end, self.zh)
        );
        let worth =
            match attribution::attribute(&self.book, &self.entries, &self.rates, start.0, end.0) {
                Ok(Outcome::Complete(a)) if a.start > 0 && a.change() != 0 => Some(a),
                _ => None,
            };
        let m = self.entries.partition_point(|t| t.at.date() <= end.0);
        if let (Ok(before), Ok(after)) = (
            journal::own_balances_checked(&self.entries[..n]),
            journal::own_balances_checked(&self.entries[..m]),
        ) && let Some((account, a, b)) = before
            .iter()
            .filter(|(a, b)| {
                a.currency() == Currency::CNY && a.kind() == AccountKind::Assets && **b > 0
            })
            .map(|(acc, v)| {
                (
                    acc,
                    i128::from(*v),
                    i128::from(*after.get(acc).unwrap_or(&0)),
                )
            })
            .filter(|(account, a, b)| {
                a > b
                // When this account is the whole balance sheet, the net-worth
                // breakdown already explains the same movement.
                && !worth.as_ref().is_some_and(|w| i128::from(w.start)==*a && i128::from(w.end)==*b)
                && !out.findings.iter().any(|f|f.kind == Kind::Shortfall &&
                    matches!(&f.target,Target::Account(id) if id==account.as_str()))
            })
            .max_by_key(|(_, a, b)| a - b)
        {
            out.findings.push(Finding {
                kind: Kind::Balance,
                notice: false,
                title: format!("{} · {}", account.name(), delta(b - a)),
                detail: format!("{} → {}", money(a), money(b)),
                basis: format!(
                    "{period} · {}",
                    self.words("Book balances include transfers", "账面余额，包含转账")
                ),
                evidence: vec![],
                target: Target::Account(account.to_string()),
            });
        }
        if let Some(a) = worth {
            let breakdown = [
                (
                    self.words("Net savings", "收支结余"),
                    i128::from(a.income) + i128::from(a.spending),
                ),
                (
                    self.words("Investment", "投资盈亏"),
                    i128::from(a.investment),
                ),
                (self.words("FX", "汇率"), i128::from(a.exchange)),
                (self.words("Opening", "期初"), i128::from(a.openings)),
                (self.words("Adjustments", "调整"), i128::from(a.adjustments)),
            ]
            .into_iter()
            .filter(|(_, n)| *n != 0)
            .map(|(title, n)| format!("{title} {}", delta(n)))
            .collect::<Vec<_>>()
            .join(" · ");
            out.findings.push(Finding {
                kind: Kind::Worth,
                notice: false,
                title: format!(
                    "{} · {}",
                    self.words("Net worth", "净资产变化"),
                    delta(a.change().into())
                ),
                detail: format!("{} → {}", money(a.start.into()), money(a.end.into())),
                basis: format!("{period}\n{breakdown}"),
                evidence: vec![],
                target: Target::Assets,
            });
        }
    }
}
