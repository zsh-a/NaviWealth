//! A notification may name a wallet while the bank reports the funding card.
//! A short time match is a reason to ask, never an identity or a queue key.
use super::{AccountKind, Currency, DateTime, Source, Transaction};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Channel {
    Bank,
    BankStatement,
    Recorded,
    Alipay,
    AlipayObservation,
    Wechat,
    WechatObservation,
}

impl Channel {
    fn statement(provider: &str, id: &str) -> Option<Self> {
        let observed = id.starts_with("notice-") || super::receipts::is_observation(provider, id);
        Some(match provider {
            "bank-sms" => Channel::Bank,
            "ccb" | "cmb-credit" => Channel::BankStatement,
            "alipay" if observed => Channel::AlipayObservation,
            "wechat" if observed => Channel::WechatObservation,
            "alipay" => Channel::Alipay,
            "wechat" => Channel::Wechat,
            _ => return None,
        })
    }

    fn counterparts(self) -> &'static [Self] {
        use Channel::*;
        match self {
            Bank => &[
                Recorded,
                BankStatement,
                Alipay,
                AlipayObservation,
                Wechat,
                WechatObservation,
            ],
            BankStatement => &[
                Recorded,
                Bank,
                Alipay,
                AlipayObservation,
                Wechat,
                WechatObservation,
            ],
            Recorded => &[
                Bank,
                BankStatement,
                Alipay,
                AlipayObservation,
                Wechat,
                WechatObservation,
            ],
            Alipay => &[Recorded, Bank, BankStatement, AlipayObservation],
            Wechat => &[Recorded, Bank, BankStatement, WechatObservation],
            AlipayObservation => &[Recorded, Bank, BankStatement, Alipay, AlipayObservation],
            WechatObservation => &[Recorded, Bank, BankStatement, Wechat, WechatObservation],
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

pub(super) fn unique<'a>(
    provider: &str,
    row: &crate::statement::Row,
    journal: &'a [Transaction],
) -> Option<&'a Transaction> {
    if row.kind != crate::statement::Kind::Expense
        || row.amount >= 0
        || !row.has_time
        || row.currency != "CNY"
    {
        return None;
    }
    let (start, end) = window(row.at);
    let from = journal.partition_point(|t| t.at < start);
    let mut matches = journal[from..]
        .iter()
        .take_while(|t| t.at <= end)
        .filter(|t| candidate(provider, row, t));
    let entry = matches.next()?;
    matches.next().is_none().then_some(entry)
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
    a.amount == b.amount
        && a.channel.counterparts().contains(&b.channel)
        && (start..=end).contains(&b.at)
}

#[derive(Default)]
pub(super) struct Index {
    times: HashMap<(Channel, i64), BTreeSet<(DateTime, usize)>>,
}

impl Index {
    pub(super) fn add(&mut self, i: usize, entry: &Transaction) {
        if let Some(p) = Payment::from_entry(entry) {
            self.times
                .entry((p.channel, p.amount))
                .or_default()
                .insert((p.at, i));
        }
    }

    pub(super) fn possible(&self, entry: &Transaction, exclude: Option<usize>) -> bool {
        let Some(p) = Payment::from_entry(entry) else {
            return false;
        };
        let (start, end) = window(p.at);
        p.channel.counterparts().iter().any(|&channel| {
            self.times.get(&(channel, p.amount)).is_some_and(|times| {
                times
                    .range((start, 0)..=(end, usize::MAX))
                    .any(|(_, i)| Some(*i) != exclude)
            })
        })
    }
}
