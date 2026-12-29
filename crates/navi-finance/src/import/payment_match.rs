//! A notification may name a wallet while the bank reports the funding card.
//! A short time match is a reason to ask, never an identity or a queue key.
use super::{AccountKind, Currency, DateTime, Source, Transaction};
use crate::statement::CanonicalSource;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Channel {
    Bank,
    BankStatement,
    Recorded,
    Wallet {
        provider: CanonicalSource,
        observed: bool,
    },
}

impl Channel {
    fn statement(provider: &str, id: &str) -> Option<Self> {
        Some(match provider {
            "bank-sms" => Self::Bank,
            "ccb" | "cmb-credit" => Self::BankStatement,
            _ => Self::Wallet {
                provider: CanonicalSource::wallet(provider)?,
                observed: id.starts_with("notice-")
                    || super::receipts::is_observation(provider, id),
            },
        })
    }

    // Two distinct order IDs are authoritative. Only an observation can
    // overlap another payment from the same wallet.
    fn compatible(self, other: Self) -> bool {
        match (self, other) {
            (
                Self::Wallet {
                    provider: a,
                    observed: x,
                },
                Self::Wallet {
                    provider: b,
                    observed: y,
                },
            ) => a == b && (x || y),
            _ => self != other,
        }
    }
}

struct Payment {
    channel: Channel,
    amount: i64,
    at: DateTime,
}

impl Payment {
    fn from_entry(entry: &Transaction) -> Option<Self> {
        let channel = match &entry.source {
            Source::Manual | Source::Recognition { .. } | Source::Extension { .. } => {
                Channel::Recorded
            }
            Source::Statement { provider, id } => Channel::statement(provider, id)?,
            _ => return None,
        };
        let own = entry.own_postings().next()?;
        if own.amount >= 0
            || own.account.currency() != Currency::CNY
            || !entry
                .postings
                .iter()
                .any(|p| p.account.kind() == AccountKind::Expenses)
        {
            return None;
        }
        Some(Self {
            channel,
            amount: own.amount,
            at: entry.at,
        })
    }
}

pub(super) fn window(at: DateTime) -> (DateTime, DateTime) {
    // SMS timestamps can omit seconds. Allow for rounding and delivery lag.
    let span = jiff::Span::new().minutes(2);
    (at.saturating_sub(span), at.saturating_add(span))
}

pub(super) fn related(a: &Transaction, b: &Transaction) -> bool {
    let (Some(a), Some(b)) = (Payment::from_entry(a), Payment::from_entry(b)) else {
        return false;
    };
    compatible(&a, &b)
}

pub(super) fn candidates<'a>(
    provider: &'a str,
    row: &'a crate::statement::Row,
    journal: &'a [Transaction],
) -> impl Iterator<Item = &'a Transaction> {
    let (start, end) = window(row.at);
    let from = if row.kind == crate::statement::Kind::Expense
        && row.amount < 0
        && row.has_time
        && row.currency == "CNY"
    {
        journal.partition_point(|t| t.at < start)
    } else {
        journal.len()
    };
    journal[from..]
        .iter()
        .take_while(move |t| t.at <= end)
        .filter(move |t| candidate(provider, row, t))
}

fn candidate(provider: &str, row: &crate::statement::Row, other: &Transaction) -> bool {
    let Some(channel) = row
        .reference
        .as_deref()
        .and_then(|id| Channel::statement(provider, id))
    else {
        return false;
    };
    let payment = Payment {
        channel,
        amount: row.amount,
        at: row.at,
    };
    Payment::from_entry(other).is_some_and(|kept| compatible(&payment, &kept))
}

fn compatible(a: &Payment, b: &Payment) -> bool {
    let (start, end) = window(a.at);
    a.amount == b.amount && a.channel.compatible(b.channel) && (start..=end).contains(&b.at)
}

type TimesByChannel = HashMap<Channel, BTreeSet<(DateTime, usize)>>;

#[derive(Default)]
pub(super) struct Index {
    times: HashMap<i64, TimesByChannel>,
}

impl Index {
    pub(super) fn add(&mut self, i: usize, entry: &Transaction) {
        if let Some(p) = Payment::from_entry(entry) {
            self.times
                .entry(p.amount)
                .or_default()
                .entry(p.channel)
                .or_default()
                .insert((p.at, i));
        }
    }

    pub(super) fn possible(&self, entry: &Transaction, exclude: Option<usize>) -> bool {
        let Some(p) = Payment::from_entry(entry) else {
            return false;
        };
        let (start, end) = window(p.at);
        let Some(channels) = self.times.get(&p.amount) else {
            return false;
        };
        channels.iter().any(|(&channel, times)| {
            p.channel.compatible(channel)
                && times
                    .range((start, 0)..=(end, usize::MAX))
                    .any(|(_, i)| Some(*i) != exclude)
        })
    }
}
