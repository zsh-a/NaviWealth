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
                let text = format!("{} {}", merchant, t.note).to_lowercase();
                if ["外卖", "takeout", "food delivery"]
                    .iter()
                    .any(|tag| text.contains(tag))
                {
                    sample.delivery += net;
                }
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
        }
        let recent = format!("{} – {}", today.plus_days(-6), today);
        if let Some((name, v)) = visits
            .iter()
            .filter(|(_, v)| v.last_month >= 3)
            .max_by_key(|(_, v)| v.last_month)
        {
            out.profile.push(format!(
                "{} · {name} × {}",
                say("Most frequent in 28 days", "过去 28 天常去"),
                v.last_month
            ));
        }
        if let Some(budget) = self.budget {
            let limit = i128::from(budget);
            let elapsed = i128::from(today.0.day());
            let days = i128::from(today.0.days_in_month());
            out.profile.push(format!(
                "{} · {} / {}",
                say("Monthly spending", "本月支出"),
                money(monthly),
                money(limit)
            ));
            let pace = limit * elapsed / days;
            if monthly > limit || (elapsed >= 4 && monthly > pace + limit / 10) {
                out.findings.push(Finding {
                    kind: Kind::Budget,
                    priority: if monthly > limit { 110 } else { 91 },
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
            && prior.len() >= 8
        {
            prior.sort_unstable();
            let median = (prior[(prior.len() - 1) / 2] + prior[prior.len() / 2]) / 2;
            if amount >= 3 * median && amount - median >= 5000 {
                out.findings.push(Finding {
                    kind: Kind::Large,
                    priority: 88,
                    title: format!("{} {}", say("Large expense", "单笔支出较高"), money(amount)),
                    detail: format!(
                        "{day} · {}",
                        if name.is_empty() {
                            say("No merchant", "未填写商家")
                        } else {
                            name
                        }
                    ),
                    basis: format!(
                        "{} – {} · {} {} · n={}",
                        today.plus_days(-34),
                        today.plus_days(-7),
                        say("Median positive expense", "正支出中位数"),
                        money(median),
                        prior.len()
                    ),
                    evidence: vec![(day, money(amount))],
                    target: self.report(Dimension::Day, today, 7, Spending::default()),
                });
            }
        }
        if counts.iter().all(|&c| c >= 2)
            && let Some((account, [now, before])) = categories
                .into_iter()
                .filter(|(_, [now, old])| {
                    *now > 0 && now - old >= 3000 && *old >= 0 && *now * 4 > *old * 5
                })
                .max_by_key(|(_, [a, b])| a - b)
        {
            let label = account.name();
            out.findings.push(Finding {
                kind: Kind::Category,
                priority: 79,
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
            .filter(|(_, v)| v.current >= 3 && v.current >= v.prior + 2)
            .max_by_key(|(_, v)| v.current - v.prior)
        {
            out.findings.push(Finding {
                kind: Kind::Frequent,
                priority: 65,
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
        let recurring = visits
            .iter()
            .flat_map(|(name, v)| v.amounts.iter().map(move |(amt, days)| (*name, *amt, days)))
            .filter(|(_, _, days)| days.len() >= 3 && today.days_since(*days.last().unwrap()) < 7)
            .filter(|(_, _, days)| {
                let d = &days[days.len() - 3..];
                let gaps = [d[2].days_since(d[1]), d[1].days_since(d[0])];
                [6..=8, 26..=33]
                    .iter()
                    .any(|range| gaps.iter().all(|gap| range.contains(gap)))
            })
            .max_by_key(|(_, amt, _)| *amt);
        if let Some((name, amt, days)) = recurring {
            out.findings.push(Finding {
                kind: Kind::Regular,
                priority: 82,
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
        self.closings(out);
    }

    fn closings(&self, out: &mut Overview) {
        let end = self.today;
        let start = end.plus_days(-7);
        let n = self.entries.partition_point(|t| t.at.date() <= start.0);
        if n == 0 {
            return;
        }
        let period = format!("{start} → {end}");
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
            .filter(|(_, a, b)| a - b >= 10000 && (a - b) * 4 >= *a)
            .max_by_key(|(_, a, b)| a - b)
        {
            out.findings.push(Finding {
                kind: Kind::Balance,
                priority: 72,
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
        if let Ok(Outcome::Complete(a)) =
            attribution::attribute(&self.book, &self.entries, &self.rates, start.0, end.0)
            && a.start > 0
            && i128::from(a.change()).abs() >= 10000
            && i128::from(a.change()).abs() * 20 >= i128::from(a.start)
        {
            out.findings.push(Finding {
                kind: Kind::Worth,
                priority: 68,
                title: format!(
                    "{} · {}",
                    self.words("Net worth", "净资产变化"),
                    delta(a.change().into())
                ),
                detail: format!("{} → {}", money(a.start.into()), money(a.end.into())),
                basis: format!(
                    "{period} · {}",
                    self.words(
                        "Local closing valuations; missing prices use cost.",
                        "本机收盘估值，缺少报价时按成本计。"
                    )
                ),
                evidence: vec![],
                target: Target::Assets,
            });
        }
    }
}
