//! Explain a change in recorded spending, in one native currency.
//! Input rows are already scoped by the caller. Net split postings per entry
//! before counting payments, so splitting a purchase cannot inflate frequency.
use crate::money::Minor;
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub payments: u32,
    pub gross: Minor,
    /// A signed credit (zero or negative).
    pub refunds: Minor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comparison {
    pub before: Period,
    pub now: Period,
    /// Median of the earlier positive payments, rounded to the nearest minor unit.
    pub baseline: Option<Minor>,
    pub large_count: u32,
    pub large_total: Minor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    pub frequency: i128,
    pub ticket: i128,
    pub refunds: i128,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenario {
    pub saved: i128,
    pub net: i128,
}

#[derive(Debug, thiserror::Error)]
#[error("Spending exceeds the supported amount range")]
pub struct Overflow;

fn recorded<'a>(
    rows: impl IntoIterator<Item = (&'a str, Minor)>,
) -> Result<(Period, Vec<i128>), Overflow> {
    let mut by_entry = BTreeMap::new();
    for (id, amount) in rows {
        *by_entry.entry(id).or_insert(0_i128) += i128::from(amount);
    }
    let mut period = Period::default();
    let mut positives = Vec::new();
    for sum in by_entry.into_values() {
        let amount = Minor::try_from(sum).map_err(|_| Overflow)?;
        if amount > 0 {
            period.gross = period.gross.checked_add(amount).ok_or(Overflow)?;
            positives.push(sum);
        } else {
            period.refunds = period.refunds.checked_add(amount).ok_or(Overflow)?;
        }
    }
    period.payments = positives.len().try_into().map_err(|_| Overflow)?;
    Ok((period, positives))
}

/// Rounded median for display and minimum qualifying payment, both in minor
/// units. Use the *exact* median for the threefold and 50-unit thresholds.
pub fn large_payment_rule(positive: &mut [i128]) -> Option<(i128, i128)> {
    if positive.len() < 8 {
        return None;
    }
    positive.sort_unstable();
    let twice = positive[(positive.len() - 1) / 2].checked_add(positive[positive.len() / 2])?;
    let median = twice.checked_add(1)? / 2;
    Some((
        median,
        (twice.checked_mul(3)?.checked_add(1)? / 2).max(median + 5000),
    ))
}

pub fn compare<'a>(
    before: impl IntoIterator<Item = (&'a str, Minor)>,
    now: impl IntoIterator<Item = (&'a str, Minor)>,
) -> Result<Comparison, Overflow> {
    let (before, mut prior) = recorded(before)?;
    let (now, current) = recorded(now)?;
    let mut change = Comparison {
        now,
        before,
        baseline: None,
        large_count: 0,
        large_total: 0,
    };
    if let Some((median, minimum)) = large_payment_rule(&mut prior) {
        change.baseline = Some(median as Minor);
        for amount in current.into_iter().filter(|v| *v >= minimum) {
            change.large_count += 1;
            change.large_total += amount as Minor;
        }
    }
    Ok(change)
}

fn round_ratio(n: i128, d: i128) -> i128 {
    (n + n.signum() * (d / 2)) / d
}

impl Period {
    pub fn net(self) -> i128 {
        i128::from(self.gross) + i128::from(self.refunds)
    }
    pub fn average(self) -> Option<i128> {
        (self.payments > 0).then(|| round_ratio(self.gross.into(), self.payments.into()))
    }
    /// Change positive outlay only. Refunds stay fixed.
    pub fn reduce(self, percent: u8) -> Option<Scenario> {
        if !(1..=100).contains(&percent) || self.payments == 0 {
            return None;
        }
        let saved = round_ratio(i128::from(self.gross) * i128::from(percent), 100);
        Some(Scenario {
            saved,
            net: self.net() - saved,
        })
    }
}

impl Comparison {
    /// Price the change in count at the previous mean. Assign the remaining
    /// gross movement (including the rounding remainder) to mean ticket size.
    pub fn effects(self) -> Option<Effects> {
        if self.before.payments == 0 || self.now.payments == 0 {
            return None;
        }
        let diff = i128::from(self.now.payments) - i128::from(self.before.payments);
        let frequency = round_ratio(
            diff * i128::from(self.before.gross),
            i128::from(self.before.payments),
        );
        Some(Effects {
            frequency,
            ticket: i128::from(self.now.gross) - i128::from(self.before.gross) - frequency,
            refunds: i128::from(self.now.refunds) - i128::from(self.before.refunds),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_payments_refunds_and_counterfactual_share_one_scope() {
        let d = compare(
            [("a", 1001), ("b", 1000), ("r", -300)],
            [
                ("c", 500),
                ("c", 1200),
                ("d", 2000),
                ("e", 2300),
                ("s", -500),
            ],
        )
        .unwrap();
        assert_eq!(d.now.payments, 3);
        assert_eq!(
            d.effects(),
            Some(Effects {
                frequency: 1001,
                ticket: 2998,
                refunds: -200
            })
        );
        assert_eq!(
            d.now.reduce(20),
            Some(Scenario {
                saved: 1200,
                net: 4300
            })
        );
        assert_eq!(d.now.reduce(100).unwrap().net, -500);
        assert!(d.now.reduce(0).is_none() && d.now.reduce(101).is_none());
        assert!(compare([], [("s", -30)]).unwrap().effects().is_none());
        assert!(compare([], [("a", Minor::MAX), ("b", 1)]).is_err());
    }

    #[test]
    fn volume_ticket_and_refund_contributions_reconcile_at_cent_precision() {
        for n in 1..=10 {
            for m in 1..=8 {
                let before = (0..n)
                    .map(|i| (format!("b{i}"), 1001 + i * 19))
                    .collect::<Vec<_>>();
                let now = (0..m)
                    .map(|i| (format!("a{i}"), 2003 - i * 27))
                    .collect::<Vec<_>>();
                let prior = before
                    .iter()
                    .map(|(s, v)| (s.as_str(), *v))
                    .chain([("refund", -203)]);
                let current = now
                    .iter()
                    .map(|(s, v)| (s.as_str(), *v))
                    .chain([("return", -99)]);
                let d = compare(prior, current).unwrap();
                let e = d.effects().unwrap();
                assert_eq!(
                    d.before.net() + e.frequency + e.ticket + e.refunds,
                    d.now.net()
                );
                assert_eq!(
                    d.now.net(),
                    i128::from(m * 2003 - m * (m - 1) * 27 / 2 - 99)
                );
                assert_eq!(
                    d.now.reduce(25).unwrap().saved,
                    (i128::from(m * 2003 - m * (m - 1) * 27 / 2) + 2) / 4
                );
            }
        }
    }

    #[test]
    fn large_payments_use_the_exact_half_cent_boundary() {
        let before = [
            ("a", 3000),
            ("b", 3000),
            ("c", 3000),
            ("d", 3000),
            ("e", 3001),
            ("f", 3001),
            ("g", 3001),
            ("h", 3001),
        ];
        let d = compare(before, [("i", 9001), ("j", 9002)]).unwrap();
        assert_eq!(d.baseline, Some(3001));
        assert_eq!((d.large_count, d.large_total), (1, 9002));
    }
}
