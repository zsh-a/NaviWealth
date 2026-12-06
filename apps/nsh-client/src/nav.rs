//! Navigation state: the home's chosen tab, and the pages open over the
//! home, bottom to top. Putting a route in pushes its page; taking it out
//! pops it.

use nsh_core::prelude::*;

use crate::domain::meal::Day;

/// A page over Today.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// The saved meal with this id.
    EditMeal(String),
    /// Snapshot of the records committed together, in their reviewed order.
    SavedBatch {
        id: String,
        records: std::rc::Rc<[crate::domain::capture::Record]>,
    },
    SavedObservation {
        id: String,
        record: std::rc::Rc<crate::domain::capture::Record>,
    },
    SavedTrade {
        security: String,
        trade: String,
    },
    /// Persistent general assistant conversations.
    Assistant,
    /// Settings.
    Settings,
    /// Height, age and sex used for health calculations.
    BodyProfile,
    /// The vision model account, from Settings.
    ModelSettings,
    /// Public web search configuration.
    SearchSettings,
    /// Confirmed local assistant memories.
    SavedMemories,
    /// Read-only Garmin Personal API.
    GarminSettings,
    /// The local Bluetooth scale.
    ScaleSettings,
    /// Backup and restore, from Settings.
    BackupSettings,
    /// What each connection sends and receives, from Settings.
    DataFlow,
    /// The daily intake goal, from Today's goal line.
    EditGoal,
    /// The monthly budget, from Review's budget line.
    EditBudget,
    /// Installed extensions and their permissions, from Settings.
    #[cfg(feature = "extensions")]
    Extensions,
    #[cfg(feature = "extensions")]
    ExtensionDetail(String),
    #[cfg(feature = "extensions")]
    ExtensionPage(String),
    #[cfg(feature = "extensions")]
    ExtensionFeature {
        extension: String,
        route: String,
        params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
    },
    #[cfg(feature = "extensions")]
    ExtensionProposal {
        session_id: String,
        proposal_id: String,
    },
    /// Review's Finance and Body pages, for the period chosen on the tab.
    ReviewFinance,
    ReviewBody,
    /// Native Review workflow opened by an explicitly selected extension period.
    #[cfg(feature = "extensions")]
    ExtensionReview {
        selection: navi_extensions::ReviewSelection,
        area: navi_extensions::ReviewArea,
    },
    /// Native recovery for a semantic Records day entry.
    #[cfg(feature = "extensions")]
    RecordsDay {
        day: Day,
        filter: RecordsFocus,
    },
    /// Exact-day native note editor opened by a Review extension.
    #[cfg(feature = "extensions")]
    ReviewNoteDay(Day),
    /// An own financial account.
    Account(String),
    AccountCheck(String),
    #[cfg(feature = "extensions")]
    AccountTask {
        id: String,
        task: AccountTask,
    },
    ArchivedAccounts,
    Holding(String),
    #[cfg(feature = "extensions")]
    HoldingTask {
        id: String,
        task: HoldingTask,
    },
    AssetHistory {
        comparison: Option<(Day, Day)>,
    },
    #[cfg(feature = "extensions")]
    NativeAssetHistory {
        comparison: Option<(Day, Day)>,
        window: crate::ui::trend::Window,
    },
    AssetSnapshots,
    AssetAllocation,
    ClosedHoldings,
    StatementImport,
    PricesAndRates(Option<String>),
    ExchangeRate(navi_finance::currency::Currency),
    #[cfg(feature = "extensions")]
    FxRateTask {
        currency: navi_finance::currency::Currency,
        day: Day,
        range: Option<(Day, Day)>,
    },
    HistoricalRate {
        currency: navi_finance::currency::Currency,
        from: Day,
        to: Day,
    },
    Spending {
        from: Day,
        to: Day,
        category: Option<String>,
        currency: navi_finance::currency::Currency,
    },
}

/// Native editor workflow opened from a selected account detail provider.
#[cfg(feature = "extensions")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountTask {
    CheckBalance,
    BackfillOpening,
    EditAccount,
}

/// Native holding task; the security identity belongs to the outer route.
#[cfg(feature = "extensions")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldingTask {
    EditHolding,
    UpdatePrice,
    BindListing,
    OpenTrade { trade: String },
}

#[cfg(feature = "extensions")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetDetail {
    Account,
    Holding,
}

#[cfg(feature = "extensions")]
impl AssetDetail {
    pub(crate) fn entry(self) -> navi_extensions::EntryPointKind {
        match self {
            Self::Account => navi_extensions::EntryPointKind::AccountDetail,
            Self::Holding => navi_extensions::EntryPointKind::HoldingDetail,
        }
    }

    pub(crate) fn grant(self) -> navi_extensions::Permission {
        match self {
            Self::Account => navi_extensions::Permission::ReadAccountDetails,
            Self::Holding => navi_extensions::Permission::ReadHoldingDetails,
        }
    }

    pub(crate) fn scope(self, id: String) -> navi_extensions::Scope {
        match self {
            Self::Account => navi_extensions::Scope::Account { id },
            Self::Holding => navi_extensions::Scope::Holding { id },
        }
    }

    fn native(self, id: String) -> Route {
        match self {
            Self::Account => Route::Account(id),
            Self::Holding => Route::Holding(id),
        }
    }
}

/// The home's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Today,
    Records,
    Assets,
    Review,
}

/// The semantic day entry used by Today spending and Review calendars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsFocus {
    All,
    Transactions,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Today, Tab::Records, Tab::Assets, Tab::Review];
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Chosen(Tab);

/// Re-tapping the active tab increments its counter so its scroll view can
/// smoothly return to the top.
#[derive(Clone, Copy, Default, PartialEq)]
struct Retaps([u64; 4]);

fn tab_slot(tab: Tab) -> usize {
    match tab {
        Tab::Today => 0,
        Tab::Records => 1,
        Tab::Assets => 2,
        Tab::Review => 3,
    }
}

/// The chosen tab (tracked).
pub fn tab() -> Tab {
    global::<Chosen>().get().0
}

/// Shows `tab`.
pub fn select(tab: Tab) {
    global::<Chosen>().set(Chosen(tab));
}

/// Signals that the already-selected `tab` was tapped again.
pub fn retap(tab: Tab) {
    global::<Retaps>().update(|r| r.0[tab_slot(tab)] += 1);
}

/// How many times `tab` has been re-tapped while active (tracked).
pub fn retap_count(tab: Tab) -> u64 {
    global::<Retaps>().get().0[tab_slot(tab)]
}

impl Route {
    /// Its identity in the stack.
    pub fn key(&self) -> String {
        match self {
            Self::SavedBatch { id, .. } => format!("saved-batch:{id}"),
            Self::SavedObservation { id, .. } => format!("saved-observation:{id}"),
            #[cfg(feature = "extensions")]
            Self::ExtensionProposal {
                session_id,
                proposal_id,
            } => format!("extension-proposal:{session_id}:{proposal_id}"),
            _ => format!("{self:?}"),
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct Routes(Vec<Route>);

fn routes() -> Signal<Routes> {
    global::<Routes>()
}

/// The open routes (tracked).
pub fn open() -> Vec<Route> {
    routes().with(|routes| routes.0.clone())
}

/// Opens `route`; a second press while it is open opens nothing more.
pub fn push(route: Route) {
    #[cfg(feature = "extensions")]
    let route = match route {
        Route::Account(id) => {
            open_asset_detail(AssetDetail::Account, id);
            return;
        }
        Route::Holding(id) => {
            open_asset_detail(AssetDetail::Holding, id);
            return;
        }
        Route::PricesAndRates(security) => {
            open_valuation(security, None);
            return;
        }
        Route::ExchangeRate(currency) => {
            open_valuation(None, Some(currency));
            return;
        }
        Route::HistoricalRate { currency, from, to } => {
            open_historical_rate(currency, from, to);
            return;
        }
        Route::AssetHistory { comparison } => {
            let params = std::collections::BTreeMap::from([
                (
                    "from".into(),
                    navi_extensions::RouteParam::Text(
                        comparison.map_or(String::new(), |(from, _)| from.to_string()),
                    ),
                ),
                (
                    "to".into(),
                    navi_extensions::RouteParam::Text(
                        comparison.map_or(String::new(), |(_, to)| to.to_string()),
                    ),
                ),
            ]);
            if !open_semantic_feature(navi_extensions::EntryPointKind::AssetHistory, params) {
                open_native_asset_history(comparison);
            }
            return;
        }
        Route::ArchivedAccounts => {
            if !open_semantic_feature(
                navi_extensions::EntryPointKind::ArchivedAccounts,
                Default::default(),
            ) {
                push_native(Route::ArchivedAccounts);
            }
            return;
        }
        Route::ClosedHoldings => {
            if !open_semantic_feature(
                navi_extensions::EntryPointKind::ClosedHoldings,
                Default::default(),
            ) {
                push_native(Route::ClosedHoldings);
            }
            return;
        }
        Route::AssetSnapshots => {
            if !open_semantic_feature(
                navi_extensions::EntryPointKind::NetWorthSnapshots,
                Default::default(),
            ) {
                open_native_snapshots();
            }
            return;
        }
        other => other,
    };
    push_native(route);
}

fn push_native(route: Route) {
    routes().update(|routes| {
        if !routes.0.contains(&route) {
            routes.0.push(route);
        }
    });
}

#[cfg(feature = "extensions")]
const MAX_EXTENSION_PAGE_FRAMES: usize = 8;

#[cfg(feature = "extensions")]
fn ready_extension(id: &str) -> Result<crate::data::extensions::Extension, String> {
    use crate::{data::extensions, i18n::catalog::copy};
    extensions::get(id)
        .filter(|ext| {
            ext.enabled
                && ext.ready
                && ext
                    .manifest()
                    .slots
                    .contains(&navi_extensions::Slot::ExtensionPage)
                && extensions::dependencies_available(id)
        })
        .ok_or_else(|| {
            copy(
                "This extension page is no longer available.",
                "此扩展页面已不可用。",
            )
            .into()
        })
}

/// A route is available only while its current package still declares this
/// exact parameter contract. Used by mounted feature pages after updates too.
#[cfg(feature = "extensions")]
pub fn extension_feature_available(
    extension: &str,
    route: &str,
    params: &std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) -> bool {
    ready_extension(extension).is_ok_and(|ext| ext.manifest().route(route, params).is_ok())
}

#[cfg(feature = "extensions")]
fn push_extension_page(route: Route) -> Result<(), String> {
    use crate::i18n::catalog::copy;
    let stack = open();
    if stack.contains(&route) {
        return Err(copy("This extension page is already open.", "此扩展页面已打开。").into());
    }
    if stack
        .iter()
        .filter(|frame| {
            matches!(
                frame,
                Route::ExtensionPage(_) | Route::ExtensionFeature { .. }
            )
        })
        .count()
        >= MAX_EXTENSION_PAGE_FRAMES
    {
        return Err(copy(
            "Too many extension pages are open. Go back before opening another.",
            "已打开太多扩展页面，请返回后再打开。",
        )
        .into());
    }
    push(route);
    Ok(())
}

/// Opens the package's root page from a native UI link. Root and declared
/// feature pages share one stack bound and native Back behavior.
#[cfg(feature = "extensions")]
pub fn open_extension_root(id: &str) -> Result<(), String> {
    ready_extension(id)?;
    push_extension_page(Route::ExtensionPage(id.into()))
}

/// A script can only name one of its own package's declared pages. Validate
/// the live declaration again before pushing the exact data-only route.
#[cfg(feature = "extensions")]
pub fn open_extension_page(
    extension: &str,
    route: &str,
    params: &std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) -> Result<(), String> {
    let ext = ready_extension(extension)?;
    ext.manifest().route(route, params)?;
    push_extension_page(Route::ExtensionFeature {
        extension: extension.into(),
        route: route.into(),
        params: params.clone(),
    })
}

/// Open the selected Records provider's declared day entry, with native
/// recovery when it lacks the capability, grant or exact date window.
/// This pushes over the invoking page; callers choose whether to switch tabs.
#[cfg(feature = "extensions")]
pub fn open_records_day(day: Day, filter: RecordsFocus) {
    use crate::data::{clock, extensions};
    use navi_extensions::{EntryPointKind, RouteParam};
    use std::collections::BTreeMap;

    let in_window = extensions::providers::available_entry(EntryPointKind::RecordsDay)
        .and_then(|id| extensions::get(&id))
        .is_some_and(|extension| {
            extension
                .manifest()
                .inputs
                .records
                .as_ref()
                .is_some_and(|spec| {
                    let today = clock::today();
                    spec.day_index
                        && (today.plus_days(1 - i32::from(spec.days))..=today).contains(&day)
                })
        });
    if in_window {
        let params = BTreeMap::from([
            ("day".into(), RouteParam::Text(day.to_string())),
            (
                "filter".into(),
                RouteParam::Text(
                    match filter {
                        RecordsFocus::All => "all",
                        RecordsFocus::Transactions => "transaction",
                    }
                    .into(),
                ),
            ),
        ]);
        if open_semantic_feature(EntryPointKind::RecordsDay, params) {
            return;
        }
    }
    push(Route::RecordsDay { day, filter });
}

/// Resolve the selected Assets provider's exact object entry. System
/// editors and explicit native recovery bypass this semantic dispatch.
#[cfg(feature = "extensions")]
fn open_asset_detail(kind: AssetDetail, id: String) {
    let params = std::collections::BTreeMap::from([(
        "id".into(),
        navi_extensions::RouteParam::Text(id.clone()),
    )]);
    if !open_semantic_feature(kind.entry(), params) {
        push_native(kind.native(id));
    }
}

#[cfg(feature = "extensions")]
pub fn open_native_account(id: String) {
    push_native(Route::Account(id));
}

#[cfg(feature = "extensions")]
pub fn open_native_holding(id: String) {
    push_native(Route::Holding(id));
}

#[cfg(feature = "extensions")]
pub(crate) fn finish_holding_task(id: &str) {
    if matches!(open().last(), Some(Route::HoldingTask { id: current, .. }) if current == id) {
        pop();
    }
}

/// Prices & rates is an independent feature selection, not a dependency on
/// the selected Assets tab package. Both native entry paths retain their scope.
#[cfg(feature = "extensions")]
fn open_valuation(security: Option<String>, currency: Option<navi_finance::currency::Currency>) {
    use navi_extensions::{EntryPointKind, RouteParam};
    if currency != Some(navi_finance::currency::Currency::CNY) {
        let section = crate::pages::prices_and_rates::initial_archive_section(security.as_deref());
        let params = std::collections::BTreeMap::from([
            (
                "security".into(),
                RouteParam::Text(security.clone().unwrap_or_default()),
            ),
            (
                "currency".into(),
                RouteParam::Text(currency.map_or(String::new(), |value| value.code().into())),
            ),
            ("section".into(), RouteParam::Text(section.into())),
        ]);
        if open_semantic_feature(EntryPointKind::ValuationMaintenance, params) {
            return;
        }
    }
    open_native_valuation(security, currency);
}

/// Resolve independently selected features through the same declaration,
/// grant, dependency and stack checks, regardless of the invoking page.
#[cfg(feature = "extensions")]
fn open_semantic_feature(
    kind: navi_extensions::EntryPointKind,
    params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) -> bool {
    use crate::data::extensions;
    let Some(id) = extensions::providers::available_entry(kind) else {
        return false;
    };
    let Some(extension) = extensions::get(&id) else {
        return false;
    };
    let Some(route) = extension.manifest().entry_point(kind) else {
        return false;
    };
    let feature = Route::ExtensionFeature {
        extension: id.clone(),
        route: route.to_owned(),
        params: params.clone(),
    };
    open().contains(&feature) || open_extension_page(&id, route, &params).is_ok()
}

#[cfg(feature = "extensions")]
pub(crate) fn open_native_asset_history(comparison: Option<(Day, Day)>) {
    push_native(Route::AssetHistory { comparison });
}
#[cfg(feature = "extensions")]
pub(crate) fn open_native_asset_history_period(
    comparison: Option<(Day, Day)>,
    period: navi_extensions::AssetHistoryPeriod,
) {
    use crate::ui::trend::Window;
    use navi_extensions::AssetHistoryPeriod as P;
    let window = match period {
        P::Week => Window::Week,
        P::Month => Window::Month,
        P::Quarter => Window::Quarter,
        P::YearToDate => Window::YearToDate,
        P::Year => Window::Year,
        P::All => Window::All,
        P::Comparison => {
            let (from, to) = comparison.expect("validated comparison");
            Window::Comparison {
                from: from.0,
                to: to.0,
            }
        }
    };
    push_native(Route::NativeAssetHistory { comparison, window });
}
#[cfg(feature = "extensions")]
pub(crate) fn open_native_asset_archive(kind: navi_extensions::AssetArchiveKind) {
    push_native(match kind {
        navi_extensions::AssetArchiveKind::ArchivedAccounts => Route::ArchivedAccounts,
        navi_extensions::AssetArchiveKind::ClosedHoldings => Route::ClosedHoldings,
    });
}

#[cfg(feature = "extensions")]
pub(crate) fn open_native_snapshots() {
    push_native(Route::AssetSnapshots);
}

#[cfg(feature = "extensions")]
pub fn open_native_valuation(
    security: Option<String>,
    currency: Option<navi_finance::currency::Currency>,
) {
    push_native(match currency {
        Some(currency) => Route::ExchangeRate(currency),
        None => Route::PricesAndRates(security),
    });
}

/// The owner opened an exact missing-rate span. Selecting the provider is
/// navigation, not an extension query; the existing native backfill starts
/// for that span, just as on the native fallback page.
#[cfg(feature = "extensions")]
fn open_historical_rate(currency: navi_finance::currency::Currency, from: Day, to: Day) {
    use navi_extensions::{EntryPointKind, RouteParam};
    if currency != navi_finance::currency::Currency::CNY
        && from <= to
        && to <= crate::data::clock::today()
    {
        let params = std::collections::BTreeMap::from([
            ("currency".into(), RouteParam::Text(currency.code().into())),
            ("from".into(), RouteParam::Text(from.to_string())),
            ("to".into(), RouteParam::Text(to.to_string())),
        ]);
        if open_semantic_feature(EntryPointKind::HistoricalRate, params) {
            crate::data::history::request_gap(currency, from.0, to.0);
            return;
        }
    }
    open_native_historical_rate(currency, from, to);
}

#[cfg(feature = "extensions")]
pub(crate) fn open_native_historical_rate(
    currency: navi_finance::currency::Currency,
    from: Day,
    to: Day,
) {
    push_native(Route::HistoricalRate { currency, from, to });
}

#[cfg(feature = "extensions")]
pub(crate) fn finish_rate_task(
    currency: navi_finance::currency::Currency,
    day: Day,
    range: Option<(Day, Day)>,
) {
    if matches!(open().last(), Some(Route::FxRateTask { currency: active, day: selected, range: selected_range }) if *active == currency && *selected == day && *selected_range == range)
    {
        pop();
    }
}

/// The existing native editor can rename the account. Retarget the exact
/// originating semantic page only after its saved identity changes.
#[cfg(feature = "extensions")]
pub(crate) fn finish_account_task(old: &str, new: &str) {
    use navi_extensions::{EntryPointKind, RouteParam};
    let stack = open();
    if !matches!(stack.last(), Some(Route::AccountTask { id, .. }) if id == old) {
        return;
    }
    let replacement = if old != new {
        match stack.iter().rev().nth(1) {
            Some(Route::ExtensionFeature {
                extension,
                route,
                params,
            }) if params.get("id") == Some(&RouteParam::Text(old.into()))
                && crate::data::extensions::get(extension).is_some_and(|ext| {
                    ext.manifest().entry_point(EntryPointKind::AccountDetail)
                        == Some(route.as_str())
                }) =>
            {
                let mut params = params.clone();
                params.insert("id".into(), RouteParam::Text(new.into()));
                Some(Route::ExtensionFeature {
                    extension: extension.clone(),
                    route: route.clone(),
                    params,
                })
            }
            _ => None,
        }
    } else {
        None
    };
    routes().update(|routes| {
        routes.0.pop();
        if let Some(replacement) = replacement
            && let Some(parent) = routes.0.last_mut()
        {
            *parent = replacement;
        }
    });
}

/// Closes the top page.
pub fn pop() {
    routes().update(|routes| {
        routes.0.pop();
    });
}

/// Keeps `depth` pages: the user went back natively.
pub fn truncate(depth: usize) {
    routes().update(|routes| routes.0.truncate(depth));
}
