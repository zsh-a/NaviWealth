//! Foreground scheduling for quotes, historical observations and daily valuations.
use super::{Currency, clock, finance};
use crate::{
    data::{catalog, history, tasks, valuation},
    nav,
};
use jiff::civil::Date;
use navi_finance::catalog::SecurityBinding;
use nsh_core::{platform::Lifecycle, prelude::*};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, Default, PartialEq)]
struct Generation(u64);

pub(super) fn invalidate() {
    global::<Generation>().update(|g| g.0 = g.0.wrapping_add(1));
}

pub(crate) fn generation() -> u64 {
    global::<Generation>().get().0
}

#[derive(Clone, Default, PartialEq)]
struct QuoteRetries(u64);

pub(crate) fn retry_quotes() {
    global::<QuoteRetries>().update(|r| r.0 = r.0.wrapping_add(1));
}

#[derive(Clone, PartialEq)]
struct Plan {
    epoch: u64,
    quote_retry: u64,
    day: Date,
    quotes: Vec<SecurityBinding>,
    currencies: Vec<Currency>,
    history: bool,
    has_records: bool,
}

impl Plan {
    fn current() -> Self {
        let day = clock::today().0;
        let book = finance::holdings_snapshot();
        let accounts = finance::accounts_snapshot();
        let bindings = catalog::bindings();
        let show_rates = match nav::open().last() {
            Some(nav::Route::ExtensionFeature {
                extension,
                route,
                params,
            }) => crate::data::extensions::get(extension).is_some_and(|ext| {
                ext.manifest()
                    .entry_point(navi_extensions::EntryPointKind::ValuationMaintenance)
                    == Some(route.as_str())
                    && params.get("security")
                        == Some(&navi_extensions::RouteParam::Text(String::new()))
            }),
            _ => false,
        };
        let needs = |currency| {
            accounts
                .iter()
                .any(|a| a.is_cash() && a.currency() == currency)
                || book.securities.iter().any(|s| s.currency() == currency)
        };
        let foreign = [Currency::HKD, Currency::USD];
        Self {
            epoch: generation(),
            quote_retry: global::<QuoteRetries>().get().0,
            day,
            history: show_rates || !bindings.is_empty() || foreign.into_iter().any(needs),
            quotes: bindings
                .into_iter()
                .filter(|b| {
                    book.securities
                        .iter()
                        .find(|s| s.id == b.security)
                        .is_some_and(|s| book.position(s, day).is_ok_and(|p| p.quantity > 0))
                })
                .collect(),
            currencies: foreign
                .into_iter()
                .filter(|&c| show_rates || needs(c))
                .collect(),
            has_records: !book.trades.is_empty() || !finance::transactions_snapshot().is_empty(),
        }
    }
}

const INTERVAL: Duration = Duration::from_secs(300);

#[derive(Clone, Default, PartialEq)]
struct Attempts {
    epoch: u64,
    quote_retry: u64,
    times: BTreeMap<String, i64>,
}
impl Attempts {
    fn take_due(&mut self, plan: &mut Plan, now: i64) {
        if self.epoch != plan.epoch {
            self.times.clear();
            self.epoch = plan.epoch;
        }
        if self.quote_retry != plan.quote_retry {
            // Explicitly retry quotes without resetting FX or history pacing.
            self.times
                .retain(|key, _| Currency::ALL.iter().any(|c| c.code() == key));
            self.quote_retry = plan.quote_retry;
        }
        self.times
            .retain(|_, at| (0..INTERVAL.as_millis() as i64).contains(&(now - *at)));
        let mut due = |key| {
            if let std::collections::btree_map::Entry::Vacant(entry) = self.times.entry(key) {
                entry.insert(now);
                true
            } else {
                false
            }
        };
        plan.quotes.retain(|b| {
            due(format!(
                "{}:{}:{}:{}",
                b.market, b.symbol, b.currency, b.security
            ))
        });
        plan.currencies.retain(|c| due(c.code().to_owned()));
    }
}

pub fn start() {
    start_with(super::fetch_fx);
}

fn start_with(fetch_rates: super::FetchRates) {
    let plan = computed(Plan::current);
    let pending = signal(None::<Plan>);
    let running = signal(false);
    let attempts = signal(Attempts::default());
    let schedule = move || {
        if lifecycle() != Lifecycle::Active {
            return;
        }
        let mut next = plan.get();
        if next.quotes.is_empty() {
            super::set_quote_refresh(super::QuoteRefresh::Idle);
        }
        if network().online() {
            history::resume();
        } else {
            // Keep the local daily valuation; do not consume a network retry
            // window while the system explicitly reports no connection.
            next.quotes.clear();
            next.currencies.clear();
            next.history = false;
        }
        pending.set(Some(next));
        if running.get_untracked() {
            return;
        }
        running.set(true);
        tasks::spawn_app(async move {
            while pending.get_untracked().is_some() {
                let Some(_permit) = tasks::automatic(tasks::AutomaticTask::Market).await else {
                    break;
                };
                if lifecycle() != Lifecycle::Active {
                    pending.set(None);
                    break;
                }
                let Some(mut work) = pending.get_untracked() else {
                    break;
                };
                pending.set(None);
                let history_currencies = work.currencies.clone();
                attempts.update(|cache| cache.take_due(&mut work, clock::now_ms()));
                super::update(
                    fetch_rates,
                    work.quotes,
                    work.currencies,
                    work.day,
                    work.epoch,
                )
                .await;
                // A holding can be sold or unlinked while its request is in flight.
                // Do not leave a refresh failure visible when no quote is needed.
                if plan.get_untracked().quotes.is_empty() {
                    super::set_quote_refresh(super::QuoteRefresh::Idle);
                }
                if generation() != work.epoch || lifecycle() != Lifecycle::Active {
                    continue;
                }
                if work.has_records
                    && let Err(e) = valuation::capture()
                {
                    log::warn!("daily valuation: {e}");
                }
                if work.history
                    && super::LIVE.load(super::Ordering::Relaxed)
                    && lifecycle() == Lifecycle::Active
                {
                    let from = work
                        .day
                        .checked_sub(jiff::Span::new().days(30))
                        .unwrap_or(work.day);
                    history::request_default(from, work.day, &history_currencies);
                }
            }
            running.set(false);
        });
    };
    effect(schedule);
    set_interval(INTERVAL, schedule);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, mpsc};

    struct FetchGate {
        started: mpsc::Sender<Vec<Currency>>,
        release: mpsc::Receiver<()>,
    }
    static FETCH_GATE: Mutex<Option<FetchGate>> = Mutex::new(None);

    #[component]
    fn ForeignAccountProbe() -> impl IntoElement {
        use crate::data::{db, market};
        use navi_finance::{
            account::{Account, AccountKind},
            currency::FxRate,
        };
        // Match App: a plan change disposes the scheduling effect's children,
        // so its worker must belong to the app root, including before first poll.
        tasks::mark_root();
        db::open().unwrap();
        finance::load().unwrap();
        catalog::load().unwrap();
        market::load().unwrap();
        market::disable_live();
        crate::data::extensions::load();
        start_with(|currencies, day| {
            let gate = FETCH_GATE.lock().unwrap();
            let gate = gate.as_ref().unwrap();
            gate.started.send(currencies.clone()).unwrap();
            gate.release.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(currencies
                .into_iter()
                .map(|currency| {
                    (
                        currency,
                        Ok(Some(FxRate {
                            currency,
                            day,
                            rate: 7_250_000,
                            source: "frankfurter:ecb".into(),
                        })),
                    )
                })
                .collect())
        });
        view()
            .child(text("Add dollar account").on_press(|| {
                finance::create_account(
                    Account::new_in(AccountKind::Assets, "Cash", Currency::USD).unwrap(),
                )
                .unwrap();
            }))
            .child(text("View rates").on_press(|| nav::push(nav::Route::PricesAndRates(None))))
            .child(text(|| {
                use crate::data::extensions::providers::{self, ProviderKey};
                if providers::available(ProviderKey::ValuationMaintenance).is_some() {
                    "Valuation provider ready"
                } else {
                    "Preparing valuation provider"
                }
            }))
            .child(text(|| {
                if nav::open().is_empty() {
                    "Home"
                } else {
                    "Showing rates"
                }
            }))
            .child(text(|| {
                let published = finance::rates_snapshot();
                db::with(|c| {
                    let stored = navi_finance::currency::rates(c).unwrap();
                    assert_eq!(*published, stored);
                    assert!(
                        stored
                            .iter()
                            .all(|r| r.rate == 7_250_000 && r.source == "frankfurter:ecb")
                    );
                    let changes = navi_finance::history::audit_rows(c, None, 10).unwrap();
                    format!("{} rates · {} changes", published.len(), changes.len())
                })
                .unwrap()
            }))
    }

    #[test]
    fn new_foreign_account_and_rates_page_fetch_and_publish_without_refresh() {
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        let (started, requests) = mpsc::channel();
        let (release, responses) = mpsc::channel();
        *FETCH_GATE.lock().unwrap() = Some(FetchGate {
            started,
            release: responses,
        });
        let mut app =
            Headless::start(EngineConfig::new(Root::of::<ForeignAccountProbe>())).unwrap();
        app.wait_for("0 rates · 0 changes").unwrap();
        app.wait_for("Valuation provider ready").unwrap();
        app.press("Add dollar account").unwrap();
        assert_eq!(
            requests.recv_timeout(Duration::from_secs(5)).unwrap(),
            [Currency::USD]
        );
        // Change the plan while USD is still in flight. The current fetch must
        // finish, then the same worker must pick up HKD without refetching USD.
        app.press("View rates").unwrap();
        app.wait_for("Showing rates").unwrap();
        release.send(()).unwrap();
        app.wait_for("1 rates · 1 changes").unwrap();
        assert_eq!(
            requests.recv_timeout(Duration::from_secs(5)).unwrap(),
            [Currency::HKD]
        );
        release.send(()).unwrap();
        app.wait_for("2 rates · 2 changes").unwrap();
        *FETCH_GATE.lock().unwrap() = None;
    }

    #[test]
    fn new_currencies_and_relinked_securities_do_not_wait_for_the_next_poll() {
        let mut cache = Attempts::default();
        let mut plan = Plan {
            epoch: 0,
            quote_retry: 0,
            day: jiff::civil::date(2026, 11, 21),
            quotes: vec![SecurityBinding {
                security: "fund".into(),
                market: "cn_a".into(),
                symbol: "510300".into(),
                currency: "CNY".into(),
            }],
            currencies: vec![Currency::USD],
            history: true,
            has_records: true,
        };
        cache.take_due(&mut plan.clone(), 0);
        plan.quotes[0].symbol = "510500".into();
        plan.currencies.push(Currency::HKD);
        let mut next = plan.clone();
        cache.take_due(&mut next, 100);
        assert_eq!(next.quotes, plan.quotes);
        assert_eq!(next.currencies, [Currency::HKD]);
        let mut retry = plan.clone();
        retry.quote_retry += 1;
        cache.take_due(&mut retry, 101);
        assert_eq!(
            retry.quotes, plan.quotes,
            "manual retry bypasses quote pacing"
        );
        assert!(
            retry.currencies.is_empty(),
            "manual quote retry leaves FX pacing intact"
        );
        plan.quote_retry += 1;
        next = plan.clone();
        cache.take_due(&mut next, 299999);
        assert!(next.quotes.is_empty() && next.currencies.is_empty());
        next = plan.clone();
        cache.take_due(&mut next, 300101);
        assert_eq!(next.quotes, plan.quotes);
        assert_eq!(next.currencies, plan.currencies);
        next.epoch += 1;
        cache.take_due(&mut next, 300101);
        assert_eq!(next.quotes, plan.quotes);
    }
}
