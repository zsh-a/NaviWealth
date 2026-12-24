//! Foreground scheduling for quotes, historical observations and daily valuations.
use super::{Currency, clock, finance};
use crate::{
    features::finance::{catalog, history, valuation},
    infrastructure::tasks,
};
use jiff::{
    Timestamp,
    civil::{Date, Weekday},
    tz::TimeZone,
};
use navi_finance::{catalog::SecurityBinding, market::Session};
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
    quote_visible: bool,
    detail: Option<String>,
    quotes: Vec<SecurityBinding>,
    currencies: Vec<Currency>,
    history: Option<HistoryPlan>,
    has_records: bool,
}

#[derive(Clone, PartialEq)]
struct HistoryPlan {
    day: Date,
    market_days: clock::MarketDays,
    watched: Vec<String>,
    bindings: Vec<SecurityBinding>,
    currencies: Vec<Currency>,
}

impl HistoryPlan {
    // MarketDays changes at each exchange midnight. Until then the next
    // close is the only event that advances a security's history window.
    fn next_close(&self, now: i64) -> Option<i64> {
        self.bindings
            .iter()
            .filter_map(|b| {
                let session = Session::for_market(&b.market)?;
                let day = self.market_days.for_currency(Currency::parse(&b.currency)?);
                if matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) {
                    return None;
                }
                let close = session.close(day).as_millisecond();
                (close > now).then_some(close)
            })
            .min()
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct MarketView {
    pub show_rates: bool,
    pub quote_visible: bool,
    pub detail: Option<String>,
}

impl Plan {
    fn current(view: MarketView, quotes: Vec<SecurityBinding>, has_transactions: bool) -> Self {
        let day = clock::today().0;
        let book = finance::holdings_snapshot();
        let accounts = finance::accounts_snapshot();
        let bindings = catalog::bindings();
        let MarketView {
            show_rates,
            quote_visible,
            detail,
        } = view;
        let needs = |currency| {
            accounts
                .iter()
                .any(|a| a.is_cash() && a.currency() == currency)
                || book.securities.iter().any(|s| s.currency() == currency)
        };
        let currencies: Vec<_> = [Currency::HKD, Currency::USD]
            .into_iter()
            .filter(|&c| show_rates || needs(c))
            .collect();
        let history = (!bindings.is_empty() || !currencies.is_empty()).then(|| HistoryPlan {
            day,
            market_days: clock::market_days(),
            watched: catalog::watched(),
            bindings: bindings.clone(),
            currencies: currencies.clone(),
        });
        Self {
            epoch: generation(),
            quote_retry: global::<QuoteRetries>().get().0,
            day,
            quote_visible,
            detail,
            history,
            quotes,
            currencies,
            has_records: !book.trades.is_empty() || has_transactions,
        }
    }
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const QUOTE_DETAIL: i64 = 30_000;
const QUOTE_VISIBLE: i64 = MINUTE;
const QUOTE_QUIET: i64 = HOUR;
const QUOTE_CLOSED: i64 = 6 * HOUR;
const FX_INTERVAL: i64 = 6 * HOUR;

/// Regular weekday sessions, including a short post-close provider delay.
/// No exchange holiday calendar is bundled: holidays can still be polled,
/// but a long lunch break, overnight and weekends use the slower cadence.
fn next_quote_at(market: &str, last: i64, cadence: i64) -> i64 {
    let Some(Session {
        zone,
        windows: sessions,
    }) = Session::for_market(market)
    else {
        return last.saturating_add(QUOTE_CLOSED);
    };
    let Ok(at) = Timestamp::from_millisecond(last) else {
        return last.saturating_add(QUOTE_CLOSED);
    };
    let date = at.to_zoned_datetime(zone.clone()).date();
    let mut next = last.saturating_add(QUOTE_CLOSED);
    // The off-hours cap is shorter than a day, so today and tomorrow cover
    // every opening or close that can precede it.
    for date in [Some(date), date.tomorrow().ok()].into_iter().flatten() {
        if matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday) {
            continue;
        }
        for &(open_h, open_m, close_h, close_m) in sessions {
            let open = date
                .at(open_h, open_m, 0, 0)
                .to_zoned_datetime(zone.clone())
                .expect("regular market hour")
                .timestamp()
                .as_millisecond();
            let close = date
                .at(close_h, close_m, 0, 0)
                .to_zoned_datetime(zone.clone())
                .expect("regular market hour")
                .timestamp()
                .as_millisecond();
            if last >= close {
                continue;
            }
            let due = if last < open {
                open
            } else {
                last.saturating_add(cadence).min(close)
            };
            next = next.min(due);
        }
    }
    next
}

/// ECB rates are published on working days around 16:00 Central European
/// time. Allow an hour for upstream ingestion and retain a six-hour fallback
/// for delayed publications, nonregular days and provider corrections.
fn next_fx_at(last: i64) -> i64 {
    let zone = TimeZone::get("Europe/Brussels").expect("bundled ECB timezone");
    let Ok(at) = Timestamp::from_millisecond(last) else {
        return last.saturating_add(FX_INTERVAL);
    };
    let date = at.to_zoned_datetime(zone.clone()).date();
    let mut next = last.saturating_add(FX_INTERVAL);
    for date in [Some(date), date.tomorrow().ok()].into_iter().flatten() {
        if matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday) {
            continue;
        }
        let publication = date
            .at(17, 0, 0, 0)
            .to_zoned_datetime(zone.clone())
            .expect("regular ECB hour")
            .timestamp()
            .as_millisecond();
        if publication > last {
            next = next.min(publication);
        }
    }
    next
}

fn quote_key(binding: &SecurityBinding) -> String {
    format!(
        "{}:{}:{}:{}",
        binding.market, binding.symbol, binding.currency, binding.security
    )
}

#[derive(Clone, Copy, PartialEq)]
struct Attempt {
    at: i64,
    failed: bool,
}

#[derive(Clone, Default, PartialEq)]
struct Attempts {
    epoch: u64,
    quote_retry: u64,
    quotes: BTreeMap<String, Attempt>,
    fx: BTreeMap<Currency, Attempt>,
    history: Option<HistoryPlan>,
    valuation: Option<(Date, Attempt)>,
    history_deadline: Option<i64>,
}

#[derive(Default)]
struct Work {
    quotes: Vec<SecurityBinding>,
    currencies: Vec<Currency>,
    history: Option<HistoryPlan>,
    valuation: bool,
}
impl Work {
    fn empty(&self) -> bool {
        self.quotes.is_empty()
            && self.currencies.is_empty()
            && self.history.is_none()
            && !self.valuation
    }
}

impl Attempts {
    fn due(&self, plan: &Plan, now: i64, online: bool) -> (Work, Option<i64>) {
        let epoch = self.epoch == plan.epoch;
        let mut next = None::<i64>;
        let mut ready = |at: i64| {
            if at <= now {
                true
            } else {
                next = Some(next.map_or(at, |before| before.min(at)));
                false
            }
        };
        let mut work = Work::default();
        if online {
            for b in &plan.quotes {
                let last = self
                    .quotes
                    .get(&quote_key(b))
                    .filter(|a| epoch && self.quote_retry == plan.quote_retry && a.at <= now);
                let at = last.map_or(now, |a| {
                    let cadence = if plan.detail.as_ref() == Some(&b.security) {
                        QUOTE_DETAIL
                    } else if plan.quote_visible {
                        QUOTE_VISIBLE
                    } else {
                        QUOTE_QUIET
                    };
                    let next = next_quote_at(&b.market, a.at, cadence);
                    if a.failed {
                        // Retry a failed close within an hour even when the
                        // regular closed-session cadence has slowed to 6h.
                        next.clamp(a.at.saturating_add(15 * MINUTE), a.at.saturating_add(HOUR))
                    } else {
                        next
                    }
                });
                if ready(at) {
                    work.quotes.push(b.clone());
                }
            }
            for c in &plan.currencies {
                let last = self.fx.get(c).filter(|a| epoch && a.at <= now);
                let at = last.map_or(now, |a| {
                    if a.failed {
                        a.at.saturating_add(HOUR)
                    } else {
                        next_fx_at(a.at)
                    }
                });
                if ready(at) {
                    work.currencies.push(*c);
                }
            }
            if !epoch
                || self.history != plan.history
                || self.history_deadline.is_some_and(&mut ready)
            {
                work.history = plan.history.clone();
            }
        }
        if plan.has_records {
            work.valuation = match self
                .valuation
                .filter(|(day, a)| epoch && *day == plan.day && a.at <= now)
            {
                Some((_, attempt)) if !attempt.failed => false,
                Some((_, attempt)) => ready(attempt.at.saturating_add(HOUR)),
                None => true,
            };
        }
        (work, next)
    }

    fn begin(&mut self, plan: &Plan, work: &Work, now: i64) {
        if self.epoch != plan.epoch {
            *self = Self {
                epoch: plan.epoch,
                ..Default::default()
            };
        }
        if self.quote_retry != plan.quote_retry {
            self.quotes.clear();
            self.quote_retry = plan.quote_retry;
        }
        self.quotes
            .retain(|k, _| plan.quotes.iter().any(|b| quote_key(b) == *k));
        self.fx.retain(|c, _| plan.currencies.contains(c));
        for b in &work.quotes {
            self.quotes.insert(
                quote_key(b),
                Attempt {
                    at: now,
                    failed: false,
                },
            );
        }
        for c in &work.currencies {
            self.fx.insert(
                *c,
                Attempt {
                    at: now,
                    failed: false,
                },
            );
        }
    }
}

pub fn start(view: fn() -> MarketView) {
    start_with(view, super::fetch_fx);
}

fn start_with(view: fn() -> MarketView, fetch_rates: super::FetchRates) {
    // Navigating or editing an expense does not change security positions.
    let view = computed(view);
    let has_transactions = computed(|| !finance::transactions_snapshot().is_empty());
    let active_quotes = computed(|| {
        let day = clock::today().0;
        let book = finance::holdings_snapshot();
        let watched = catalog::watched();
        catalog::bindings()
            .into_iter()
            .filter(|binding| {
                watched.contains(&binding.security)
                    || book
                        .securities
                        .iter()
                        .find(|s| s.id == binding.security)
                        .is_some_and(|s| book.position(s, day).is_ok_and(|p| p.quantity > 0))
            })
            .collect::<Vec<_>>()
    });
    let plan =
        computed(move || Plan::current(view.get(), active_quotes.get(), has_transactions.get()));
    let running = signal(false);
    let attempts = signal(Attempts::default());
    history::observe_retries();
    let launch = move || {
        running.set(true);
        tasks::spawn_app(async move {
            let _permit = tasks::automatic(tasks::AutomaticTask::Market).await;
            if _permit.is_some() && lifecycle() == Lifecycle::Active {
                // Plan changes while waiting for admission; evaluate only the
                // latest plan and current network/time when admitted.
                let current = plan.get_untracked();
                let now = clock::now_ms();
                let (work, _) =
                    attempts.with_untracked(|cache| cache.due(&current, now, network().online()));
                attempts.update(|cache| cache.begin(&current, &work, now));
                super::update(
                    fetch_rates,
                    work.quotes.clone(),
                    work.currencies.clone(),
                    current.day,
                    current.epoch,
                )
                .await;
                if generation() == current.epoch {
                    let quotes_failed =
                        untracked(super::quote_refresh) == super::QuoteRefresh::Failed;
                    attempts.update(|cache| {
                        for b in &work.quotes {
                            cache
                                .quotes
                                .get_mut(&quote_key(b))
                                .expect("admitted quote")
                                .failed = quotes_failed;
                        }
                        for c in &work.currencies {
                            cache.fx.get_mut(c).expect("admitted rate").failed = matches!(
                                untracked(|| super::rate_status(*c, None)),
                                Some(super::RateStatus::Failed(_) | super::RateStatus::Empty)
                            );
                        }
                    });
                }
                // A holding can be sold or unlinked while its request is in flight.
                // Do not leave a refresh failure visible when no quote is needed.
                if plan.get_untracked().quotes.is_empty() {
                    super::set_quote_refresh(super::QuoteRefresh::Idle);
                }
                if generation() == current.epoch && lifecycle() == Lifecycle::Active {
                    if work.valuation && clock::today().0 == current.day {
                        let failed = valuation::capture()
                            .inspect_err(|e| log::warn!("daily valuation: {e}"))
                            .is_err();
                        attempts.update(|cache| {
                            cache.valuation = Some((
                                current.day,
                                Attempt {
                                    at: clock::now_ms(),
                                    failed,
                                },
                            ))
                        });
                    }
                    if let Some(history_plan) = work.history
                        && super::live_enabled()
                        && network().online()
                        && plan.get_untracked().history.as_ref() == Some(&history_plan)
                    {
                        let from = current
                            .day
                            .checked_sub(jiff::Span::new().days(30))
                            .unwrap_or(current.day);
                        history::request_default(from, current.day, &history_plan.currencies);
                        attempts.update(|cache| {
                            cache.history_deadline = history_plan.next_close(now);
                            cache.history = Some(history_plan);
                        });
                    } else if !super::live_enabled() {
                        attempts.update(|cache| cache.history = current.history);
                    }
                }
            }
            // Drop the admission slot before an effect can launch its next work.
            drop(_permit);
            running.set(false);
        });
    };
    effect(move || {
        if lifecycle() != Lifecycle::Active {
            return;
        }
        let current = plan.get();
        if current.quotes.is_empty() {
            super::set_quote_refresh(super::QuoteRefresh::Idle);
        }
        let online = network().online();
        if running.get() {
            return;
        }
        let now = clock::now_ms();
        let (work, next) = attempts.with(|cache| cache.due(&current, now, online));
        if !work.empty() {
            launch();
        } else if let Some(next) = next {
            // The effect owns the only market timer: a change in lifecycle,
            // plan or connectivity cancels it instead of waking in background.
            let timeout = set_timeout(
                Duration::from_millis(next.saturating_sub(now) as u64),
                launch,
            );
            cleanup(move || timeout.cancel());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::nav;
    use std::sync::{Mutex, mpsc};

    struct FetchGate {
        started: mpsc::Sender<Vec<Currency>>,
        release: mpsc::Receiver<()>,
    }
    static FETCH_GATE: Mutex<Option<FetchGate>> = Mutex::new(None);

    #[component]
    fn ForeignAccountProbe() -> impl IntoElement {
        use crate::{features::finance::market, infrastructure::database as db};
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
        market::disable_live();
        crate::extension_host::load();
        start_with(nav::market_view, |currencies, day| {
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
            .child(text("View rates").on_press(|| nav::push(nav::Route::ExchangeRates)))
            .child(text(|| {
                use crate::extension_host::registry::{providers, providers::ProviderKey};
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
            day: jiff::civil::date(2026, 11, 23),
            quote_visible: true,
            detail: None,
            quotes: vec![SecurityBinding {
                security: "fund".into(),
                market: "cn_a".into(),
                symbol: "510300".into(),
                currency: "CNY".into(),
            }],
            currencies: vec![Currency::USD],
            history: None,
            has_records: false,
        };
        let now = local_ms("2026-11-23T10:00:00", "Asia/Shanghai");
        let work = cache.due(&plan, now, true).0;
        cache.begin(&plan, &work, now);
        plan.detail = Some("fund".into());
        assert!(cache.due(&plan, now + 29_999, true).0.quotes.is_empty());
        assert_eq!(cache.due(&plan, now + 30_000, true).0.quotes, plan.quotes);
        plan.detail = None;
        assert!(cache.due(&plan, now + 30_000, true).0.quotes.is_empty());
        assert_eq!(cache.due(&plan, now + MINUTE, true).0.quotes, plan.quotes);
        plan.quotes[0].symbol = "510500".into();
        plan.currencies.push(Currency::HKD);
        let next = cache.due(&plan, now + 100, true).0;
        cache.begin(&plan, &next, now + 100);
        assert_eq!(next.quotes, plan.quotes);
        assert_eq!(next.currencies, [Currency::HKD]);
        let mut retry = plan.clone();
        retry.quote_retry += 1;
        let work = cache.due(&retry, now + 101, true).0;
        cache.begin(&retry, &work, now + 101);
        assert_eq!(
            work.quotes, plan.quotes,
            "manual retry bypasses quote pacing"
        );
        assert!(
            work.currencies.is_empty(),
            "manual quote retry leaves FX pacing intact"
        );
        plan.quote_retry += 1;
        let (next, deadline) = cache.due(&plan, now + QUOTE_VISIBLE, true);
        assert!(next.empty());
        assert_eq!(deadline, Some(now + QUOTE_VISIBLE + 101));
        let next = cache.due(&plan, now + QUOTE_VISIBLE + 101, true).0;
        assert_eq!(next.quotes, plan.quotes);
        assert!(
            next.currencies.is_empty(),
            "daily FX does not follow quote cadence"
        );
        plan.epoch += 1;
        let next = cache.due(&plan, now + QUOTE_VISIBLE + 101, true).0;
        assert_eq!(next.quotes, plan.quotes);
        assert_eq!(next.currencies, plan.currencies);
    }

    fn local_ms(datetime: &str, zone: &str) -> i64 {
        datetime
            .parse::<jiff::civil::DateTime>()
            .unwrap()
            .to_zoned_datetime(TimeZone::get(zone).unwrap())
            .unwrap()
            .timestamp()
            .as_millisecond()
    }

    #[test]
    fn quote_deadlines_follow_visible_sessions_and_post_close_observation() {
        let cn = |time| local_ms(time, "Asia/Shanghai");
        let during = cn("2026-11-23T10:00:00");
        assert_eq!(
            next_quote_at("cn_a", during, QUOTE_VISIBLE),
            during + QUOTE_VISIBLE
        );
        assert_eq!(
            next_quote_at("cn_a", during, QUOTE_QUIET),
            during + QUOTE_QUIET
        );
        let close = cn("2026-11-23T15:05:00");
        assert_eq!(
            next_quote_at("cn_a", cn("2026-11-23T14:59:00"), QUOTE_QUIET),
            close
        );
        assert_eq!(
            next_quote_at("cn_a", close, QUOTE_VISIBLE),
            close + QUOTE_CLOSED
        );
        let lunch = cn("2026-11-23T11:35:00");
        assert_eq!(
            next_quote_at("cn_a", lunch, QUOTE_VISIBLE),
            cn("2026-11-23T13:00:00")
        );
        let weekend = cn("2026-11-21T10:00:00");
        assert_eq!(
            next_quote_at("cn_a", weekend, QUOTE_VISIBLE),
            weekend + QUOTE_CLOSED
        );
        let ny = |time: &str| local_ms(time, "America/New_York");
        for day in ["2026-03-06", "2026-03-09"] {
            // Regular local session remains correct across the US DST transition.
            let before = ny(&format!("{day}T09:29:00"));
            assert_eq!(
                next_quote_at("us_stock", before, QUOTE_VISIBLE),
                before + MINUTE
            );
        }
    }

    #[test]
    fn rates_use_hours_scale_freshness_and_local_publication_window() {
        let ecb = |time| local_ms(time, "Europe/Brussels");
        let morning = ecb("2026-11-23T06:00:00");
        assert_eq!(next_fx_at(morning), morning + FX_INTERVAL);
        let afternoon = ecb("2026-11-23T15:00:00");
        assert_eq!(next_fx_at(afternoon), ecb("2026-11-23T17:00:00"));
    }

    #[test]
    fn idle_and_offline_work_has_no_timer_after_daily_valuation() {
        let mut cache = Attempts::default();
        let now = local_ms("2026-11-23T10:00:00", "Asia/Shanghai");
        let mut plan = Plan {
            epoch: 0,
            quote_retry: 0,
            day: jiff::civil::date(2026, 11, 23),
            quote_visible: false,
            detail: None,
            quotes: vec![],
            currencies: vec![],
            history: None,
            has_records: false,
        };
        let (work, next) = cache.due(&plan, now, true);
        assert!(work.empty() && next.is_none());
        plan.has_records = true;
        plan.currencies.push(Currency::USD);
        let (work, next) = cache.due(&plan, now, false);
        assert!(work.valuation && work.currencies.is_empty() && next.is_none());
        cache.valuation = Some((
            plan.day,
            Attempt {
                at: now,
                failed: false,
            },
        ));
        let (work, next) = cache.due(&plan, now + MINUTE, false);
        assert!(work.empty() && next.is_none());
        plan.day = plan.day.tomorrow().unwrap();
        assert!(cache.due(&plan, now + 24 * HOUR, false).0.valuation);
    }
}
