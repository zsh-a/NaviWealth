//! The card freezes verified values at the requested close. The model's
//! summary and this projection use the same ledger, not parsed response text.
use super::*;
use crate::features::finance::portfolio::{
    allocation::{Allocation, SliceKey, TypeBucket},
    current,
};
use navi_finance::journal;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Portfolio {
    #[serde(default)]
    pub currency: Currency,
    pub span: Span,
    pub net: Option<i64>,
    pub debt: Option<i64>,
    pub opening: Option<i64>,
    pub missing: Vec<Currency>,
    pub at_cost: usize,
    pub allocation: Vec<(String, i64, u16)>,
    pub budget: Option<(i64, i64)>,
}

impl Portfolio {
    pub(super) fn valid(&self) -> bool {
        self.span.from <= self.span.to
            && self.span.to.days_since(self.span.from) < crate::features::metrics::MAX_REPORT_DAYS
            && self.allocation.len() <= 6
            && self
                .allocation
                .iter()
                .all(|(k, _, v)| k.len() <= 64 && *v <= 1000)
            && self.budget.is_none_or(|(limit, _)| limit > 0)
    }

    fn capture(span: Span, currency: Currency, opening_close: Day) -> Result<Self, String> {
        let day = span.to.0;
        let entries = finance::transactions_snapshot();
        let rates = finance::rates_snapshot();
        let book = finance::holdings_snapshot();
        let report = navi_finance::currency::Reporting {
            unit: currency,
            rates: &rates,
        };
        let available = |date| entries.iter().any(|t| t.at.date() <= date);
        let worth = |date| {
            book.overview_in(&entries, date, report)
                .map_err(|_| "analysis_unavailable")
        };
        let closing = worth(day)?;
        let before = opening_close.0;
        let opening = if available(before) {
            let start = worth(before)?;
            start.missing.is_empty().then_some(start.snapshot.net)
        } else {
            None
        };
        let balances = journal::own_balances_checked(entries.iter().filter(|t| t.at.date() <= day))
            .map_err(|_| "analysis_unavailable")?;
        let positions = current::ranked_holdings(&book, report, day)?;
        let allocation = Allocation::from_values(
            &balances,
            &positions.open,
            report,
            &finance::purposes_snapshot(),
            day,
            |_| None,
        )?;
        let mut missing = closing.missing;
        for c in allocation.excluded_currencies {
            if !missing.contains(&c) {
                missing.push(c);
            }
        }
        let complete = available(day) && missing.is_empty();
        let allocation = allocation
            .by_type
            .into_iter()
            .filter_map(|a| {
                let SliceKey::Type(kind) = a.key else {
                    return None;
                };
                let label = match kind {
                    TypeBucket::Holdings => copy("Holdings", "投资持仓"),
                    TypeBucket::Bank => copy("Bank", "银行存款"),
                    TypeBucket::Wallet => copy("Wallet", "电子钱包"),
                    TypeBucket::Cash => copy("Cash", "现金"),
                    TypeBucket::Brokerage => copy("Brokerage", "证券资金"),
                    TypeBucket::UnclassifiedCash => copy("Other cash", "其他资金"),
                };
                Some((label, a.amount_minor, a.share_tenths))
            })
            .collect();
        let budget = finance::monthly_budget()
            .filter(|limit| *limit > 0 && span.to == clock::today() && currency == Currency::CNY)
            .map(|limit| {
                let spent = navi_finance::review::spending_in(
                    &entries,
                    day.first_of_month(),
                    day,
                    Currency::CNY,
                );
                (limit, spent.total)
            });
        Ok(Self {
            span,
            currency,
            opening,
            net: complete.then_some(closing.snapshot.net),
            debt: complete.then_some(closing.snapshot.debt),
            missing,
            allocation,
            at_cost: positions
                .open
                .iter()
                .filter(|(_, p)| p.value.is_none())
                .count(),
            budget,
        })
    }
}

pub fn local_portfolio(request: Request, use_start_close: bool) -> Result<(), String> {
    if busy() || is_archived_segment() {
        return Err(copy(
            "Return to the current conversation first.",
            "请先回到当前对话。",
        ));
    }
    ensure_current()?;
    portfolio(
        &selected_segment().ok_or("session_missing")?,
        request.current,
        request.currency,
        if use_start_close {
            request.current.from
        } else {
            request.current.from.plus_days(-1)
        },
    )
}

pub(super) fn portfolio(
    id: &str,
    span: Span,
    currency: Currency,
    opening_close: Day,
) -> Result<(), String> {
    append_overview(
        running(id)?,
        Exhibit::Portfolio(Box::new(Portfolio::capture(span, currency, opening_close)?)),
    )
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nutrition {
    pub protein: i64,
    pub carbs: i64,
    pub fat: i64,
    pub goal: Option<i64>,
}
impl Nutrition {
    pub fn capture(span: Span) -> Option<Self> {
        let rows = (0..=span.to.days_since(span.from))
            .map(|d| meals::summary(span.from.plus_days(d)))
            .collect::<Vec<_>>();
        let avg = navi_health::review::intake(&rows).logged_average?;
        Some(Self::average(span, avg))
    }
    pub(super) fn average(span: Span, avg: navi_health::nutrition::Nutrients) -> Self {
        Self {
            protein: avg.protein.round() as i64,
            carbs: avg.carbs.round() as i64,
            fat: avg.fat.round() as i64,
            goal: settings::goal()
                .filter(|_| span.to == clock::today())
                .map(|g| g.round() as i64),
        }
    }
}
