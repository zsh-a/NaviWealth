//! Foreground-only public multi-market refresh. Network work stays off the UI thread.
use crate::{
    features::finance::ledger as finance,
    infrastructure::{clock, database as db, diagnostics::Operation},
};
use market_data_rs::{
    FetchOptions, MarketData, Symbol, Tencent, cache::NoCache, transport::HttpClient,
};
use navi_finance::{
    catalog,
    currency::Currency,
    holdings,
    market::{self, MarketQuote},
};
use nsh_core::prelude::*;
use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

mod automatic;
mod fx;
pub use automatic::start;
pub(crate) use automatic::{MarketView, generation, retry_quotes};
use fx::{FetchRates, fetch_fx};
pub(crate) use fx::{RateStatus, rate_requests_snapshot, rate_status, set_rate_status};

/// Immediately retry fetching the latest exchange rate for one currency.
pub(crate) fn retry_fx(currency: Currency) {
    let day = clock::today().0;
    let epoch = generation();
    crate::infrastructure::tasks::spawn_app(async move {
        fx::refresh(fetch_fx, vec![currency], day, epoch, false).await;
    });
}

/// State of the actual foreground quote request. Saved observations stay in
/// the ledger even while refreshing or after a partial provider failure.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum QuoteRefresh {
    #[default]
    Idle,
    Loading,
    Failed,
    Ready,
}

pub(crate) fn quote_refresh() -> QuoteRefresh {
    global::<QuoteRefresh>().get()
}

pub(crate) fn set_quote_refresh(state: QuoteRefresh) {
    global::<QuoteRefresh>().set(state);
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Quotes(std::rc::Rc<Vec<MarketQuote>>);

fn publish_quotes(quotes: Vec<MarketQuote>) {
    let stored = global::<Quotes>();
    if stored.with_untracked(|s| *s.0 != quotes) {
        stored.set(Quotes(quotes.into()));
    }
}

/// Saved quote provenance may change without changing its amount or date.
/// Publish this revision with the committed finance/market snapshots so
/// consumers cannot retain the old provider label on an equal-price edit.
#[derive(Clone, Default, PartialEq, Eq)]
struct PriceProvenance(u64);

pub(crate) fn price_provenance_revision() -> u64 {
    global::<PriceProvenance>().get().0
}

pub(crate) fn provenance_changed() {
    global::<PriceProvenance>().update(|revision| revision.0 = revision.0.wrapping_add(1));
}

/// Resolve visible price labels from one set of bindings and sampled quotes per list.
pub struct PriceSources {
    bindings: Vec<catalog::SecurityBinding>,
    quotes: std::rc::Rc<Vec<MarketQuote>>,
    days: clock::MarketDays,
}

pub enum PriceSource {
    Manual,
    Close(String),
    Sampled {
        observed_at: jiff::Timestamp,
        previous_close: bool,
    },
}

impl PriceSources {
    pub fn current() -> Self {
        price_provenance_revision();
        Self {
            bindings: crate::features::finance::catalog::bindings(),
            quotes: global::<Quotes>().with(|s| s.0.clone()),
            days: clock::market_days(),
        }
    }

    pub fn binding(&self, security: &str) -> Option<&catalog::SecurityBinding> {
        self.bindings.iter().find(|b| b.security == security)
    }

    pub fn is_earlier(&self, q: &holdings::Quote, currency: Currency) -> bool {
        q.day < self.days.for_currency(currency)
    }

    pub fn source(&self, q: &holdings::Quote) -> Option<PriceSource> {
        db::with(|c| {
            if navi_finance::history::has_manual_price(c, q).ok()? {
                return Some(PriceSource::Manual);
            }
            let binding = self.binding(&q.security)?;
            if let Some(bar) = navi_finance::history::bars(c, binding, q.day, q.day)
                .ok()?
                .into_iter()
                .find(|b| b.close == q.price)
            {
                return Some(PriceSource::Close(bar.provider));
            }
            let symbol = market::canonical_binding(binding)?;
            self.quotes
                .iter()
                .find(|mark| {
                    mark.security == q.security
                        && mark.symbol == symbol
                        && mark.currency == binding.currency
                        && mark.price == q.price
                        && mark.day() == q.day
                })
                .map(|mark| PriceSource::Sampled {
                    observed_at: mark.observed_at,
                    previous_close: mark.previous_close_only,
                })
        })
        .flatten()
    }

    /// The saved close of the session before a current provider quote. Manual
    /// prices, stale quotes and skipped sessions have no daily change.
    pub fn previous_close(
        &self,
        q: &holdings::Quote,
        source: Option<&PriceSource>,
    ) -> Option<(jiff::civil::Date, i64)> {
        if !matches!(
            source?,
            PriceSource::Close(_)
                | PriceSource::Sampled {
                    previous_close: false,
                    ..
                }
        ) {
            return None;
        }
        let binding = self.binding(&q.security)?;
        let currency = Currency::parse(&binding.currency)?;
        if !market::adjacent_sessions(q.day, self.days.for_currency(currency)) {
            return None;
        }
        let from = q.day.saturating_sub(jiff::Span::new().days(4));
        let to = q.day.yesterday().ok()?;
        let bar = db::with(|c| navi_finance::history::bars(c, binding, from, to))?
            .ok()?
            .pop()?;
        market::adjacent_sessions(bar.day, q.day).then_some((bar.day, bar.close))
    }
}
pub(super) fn publish_loaded(quotes: Vec<MarketQuote>) {
    batch(|| {
        publish_quotes(quotes);
        provenance_changed();
    });
    fx::reset();
    set_quote_refresh(QuoteRefresh::Idle);
    automatic::invalidate();
}
/// Read committed price inputs together, then publish provenance and valuations in one batch.
pub(crate) fn reload_prices() -> Result<(), String> {
    let (quotes, book, rates) = db::with(|c| -> Result<_, String> {
        let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
        let quotes = market::load(&tx).map_err(|e| e.to_string())?;
        let current = finance::holdings_snapshot();
        let manual =
            holdings::store::manual_quotes(&tx, &current.securities).map_err(|e| e.to_string())?;
        let book = holdings::Book {
            securities: current.securities.clone(),
            trades: current.trades.clone(),
            quotes: manual,
        };
        let book =
            market::valued_book_with_quotes(&tx, book, &quotes).map_err(|e| e.to_string())?;
        let rates = navi_finance::currency::rates(&tx).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok((quotes, book, rates))
    })
    .ok_or("database unavailable")??;
    batch(|| {
        publish_quotes(quotes);
        finance::publish_prices(book, rates);
        provenance_changed();
    });
    Ok(())
}

pub(crate) struct Client {
    pub(crate) runtime: tokio::runtime::Runtime,
    service: MarketData,
    pub(crate) http: reqwest::Client,
}
/// Whether quotes and exchange rates may come from the public providers.
static LIVE: AtomicBool = AtomicBool::new(true);

pub(crate) fn live_enabled() -> bool {
    LIVE.load(Ordering::Relaxed)
}

/// Turns the public providers off for this process. The market transport is
/// its own HTTP client, outside the engine's network, so a headless test's
/// stub network cannot answer it; without this a test's result would depend
/// on whether the machine can reach the providers.
pub fn disable_live() {
    LIVE.store(false, Ordering::Relaxed);
}

pub(crate) fn client() -> Result<&'static Client, String> {
    if !LIVE.load(Ordering::Relaxed) {
        return Err("live market data disabled".to_owned());
    }
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(|_| "market runtime unavailable".to_owned())?;
            let _guard = runtime.enter();
            let tls = crate::infrastructure::tls::config()
                .map_err(|_| "TLS configuration unavailable".to_owned())?;
            let http = reqwest::Client::builder()
                .use_preconfigured_tls(tls)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .user_agent("NaviWealth/0.6")
                .build()
                .map_err(|_| "market transport unavailable".to_owned())?;
            let service = MarketData::builder()
                .register(Tencent)
                .cache(Arc::new(NoCache))
                .http(Arc::new(HttpClient::with_client(http.clone())))
                .build()
                .map_err(|_| "market provider unavailable".to_owned())?;
            drop(_guard);
            Ok(Client {
                runtime,
                service,
                http,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}
type QuoteResult = (catalog::SecurityBinding, Result<MarketQuote, String>);
fn fetch(bindings: Vec<catalog::SecurityBinding>) -> Result<Vec<QuoteResult>, String> {
    let client = client()?;
    client.runtime.block_on(async {
        let mut out = Vec::new();
        // SDK enforces batches, quotas, retries and per-symbol failures.
        for batch in bindings.chunks(100) {
            let mut valid = Vec::new();
            for b in batch {
                if b.market != "cn_a" {
                    let code = match b.market.as_str() {
                        "hk_stock" => format!(
                            "hk{}",
                            market::hong_kong_code(&b.symbol).unwrap_or_default()
                        ),
                        "us_stock" => format!("us{}", b.symbol),
                        _ => {
                            out.push((b.clone(), Err("unsupported market".into())));
                            continue;
                        }
                    };
                    let result = async {
                        b.validate().map_err(|_| "unsupported binding".to_owned())?;
                        let response = client
                            .http
                            .get(format!("https://qt.gtimg.cn/q={code}"))
                            .timeout(Duration::from_secs(12))
                            .send()
                            .await
                            .map_err(|_| "quote request failed")?
                            .error_for_status()
                            .map_err(|_| "quote request rejected")?;
                        let bytes = response
                            .bytes()
                            .await
                            .map_err(|_| "quote response failed")?;
                        if bytes.len() > 16384 {
                            return Err("quote response too large".into());
                        }
                        market::parse_tencent(
                            b,
                            &String::from_utf8_lossy(&bytes),
                            jiff::Timestamp::now(),
                        )
                        .map_err(|_| "quote identity invalid".into())
                    }
                    .await;
                    out.push((b.clone(), result));
                    continue;
                }
                match b.symbol.parse::<Symbol>() {
                    Ok(s) => valid.push((b.clone(), s)),
                    Err(_) => out.push((b.clone(), Err("unsupported symbol".into()))),
                }
            }
            if valid.is_empty() {
                continue;
            }
            let results = client
                .service
                .quotes(
                    valid.iter().map(|(_, s)| s.clone()).collect(),
                    FetchOptions {
                        refresh: true,
                        allow_stale: false,
                    },
                )
                .await;
            match results {
                Err(_) => {
                    for (b, _) in valid {
                        out.push((b, Err("quote refresh failed".into())));
                    }
                }
                Ok(results) => {
                    for ((binding, symbol), outcome) in valid.into_iter().zip(results) {
                        if outcome.symbol != symbol {
                            out.push((binding, Err("quote identity invalid".into())));
                            continue;
                        }
                        let result = outcome
                            .result
                            .map_err(|_| "quote unavailable".to_owned())
                            .and_then(|data| {
                                if data.data.validate(&symbol).is_err() || data.source != "tencent"
                                {
                                    return Err("quote identity invalid".into());
                                }
                                let price =
                                    holdings::parse_units(&data.data.price.normalize().to_string())
                                        .filter(|p| *p > 0)
                                        .ok_or("quote price invalid")?;
                                Ok(MarketQuote {
                                    security: binding.security.clone(),
                                    symbol: data.data.symbol.to_string(),
                                    currency: data.data.currency,
                                    provider: data.source,
                                    price,
                                    observed_at: data
                                        .data
                                        .observed_at
                                        .to_rfc3339()
                                        .parse()
                                        .map_err(|_| "quote time invalid")?,
                                    fetched_at: data
                                        .fetched_at
                                        .to_rfc3339()
                                        .parse()
                                        .map_err(|_| "fetch time invalid")?,
                                    previous_close_only: data.data.previous_close_only,
                                })
                            });
                        out.push((binding, result));
                    }
                }
            }
        }
        Ok(out)
    })
}
/// Keep successful observations even when a different provider is unavailable.
async fn update(
    fetch_rates: FetchRates,
    quotes: Vec<catalog::SecurityBinding>,
    currencies: Vec<Currency>,
    day: jiff::civil::Date,
    epoch: u64,
) {
    if quotes.is_empty() && currencies.is_empty() {
        return;
    }
    let mut changed = false;
    let mut quote_result = None;
    let mut diagnostic = None;
    if !quotes.is_empty() && live_enabled() {
        diagnostic = Some(Operation::start("market", "market.quotes"));
        set_quote_refresh(QuoteRefresh::Loading);
        let requested = quotes.len();
        match blocking(move || fetch(quotes)).await {
            Ok(Ok(rows)) if generation() == epoch => {
                let mut failed = rows.len() != requested;
                for (_, result) in rows {
                    match result.and_then(|q| {
                        db::with(|c| market::save(c, &q, jiff::Timestamp::now()))
                            .ok_or("database unavailable")?
                            .map_err(|e| e.to_string())
                    }) {
                        Ok(saved) => changed |= saved,
                        Err(_) => failed = true,
                    }
                }
                quote_result = Some(if failed {
                    QuoteRefresh::Failed
                } else {
                    QuoteRefresh::Ready
                });
            }
            _ => {
                quote_result = Some(QuoteRefresh::Failed);
            }
        }
    }
    // The archive sees committed provider revisions even if a later
    // publication of the effective valuation fails.
    if changed {
        crate::features::finance::history::invalidate();
    }
    if !currencies.is_empty() && generation() == epoch {
        fx::refresh(fetch_rates, currencies, day, epoch, changed).await;
    } else if changed && generation() == epoch && reload_prices().is_err() {
        quote_result = Some(QuoteRefresh::Failed);
    }
    if generation() == epoch
        && let Some(state) = quote_result
    {
        set_quote_refresh(state);
    }
    if let Some(diagnostic) = diagnostic {
        if generation() != epoch {
            diagnostic.finish_as("cancelled", "market.superseded");
        } else if quote_result == Some(QuoteRefresh::Ready) {
            diagnostic.finish("success");
        } else {
            diagnostic.finish_as("failed", "market.quotes_failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "explicit public-network smoke test"]
    fn foreign_quotes_and_ecb_fx_public_tls_smoke() {
        let bindings = [
            ("hk_stock", "00700", "HKD"),
            ("us_stock", "AAPL", "USD"),
            ("us_stock", "BRK.B", "USD"),
        ]
        .map(|(market, symbol, currency)| catalog::SecurityBinding {
            security: "smoke".into(),
            market: market.into(),
            symbol: symbol.into(),
            currency: currency.into(),
        });
        for (binding, result) in fetch(bindings.into()).unwrap() {
            let q = result.expect("valid foreign quote");
            q.validate(&binding, jiff::Timestamp::now()).unwrap();
            assert_eq!(q.currency, binding.currency);
        }
        for (_, rate) in fetch_fx(
            vec![Currency::HKD, Currency::USD],
            jiff::Timestamp::now()
                .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                .date(),
        )
        .unwrap()
        {
            assert!(rate.unwrap().expect("dated ECB rate").rate > 0);
        }
    }
    #[test]
    #[ignore = "explicit public-network smoke test"]
    fn tencent_public_quote_tls_smoke() {
        let binding = catalog::SecurityBinding {
            security: "smoke".into(),
            market: "cn_a".into(),
            symbol: "510300".into(),
            currency: "CNY".into(),
        };
        let rows = fetch(vec![binding.clone()]).expect("public request completes");
        assert_eq!(rows.len(), 1);
        let q = rows[0].1.as_ref().expect("provider returns a valid quote");
        q.validate(&binding, jiff::Timestamp::now()).unwrap();
        assert_eq!(q.symbol, "510300.SH");
        assert!(q.price > 0);
    }
}
