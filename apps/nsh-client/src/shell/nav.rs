//! Navigation state: the home's chosen tab, and the pages open over the
//! home, bottom to top. Putting a route in pushes its page; taking it out
//! pops it.

use nsh_core::prelude::*;

use navi_health::meal::Day;

#[derive(Debug, Clone, PartialEq)]
pub enum ModelEditor {
    New,
    Edit(String),
    Copy(String),
    Advanced(Option<String>),
}

/// A page over Today.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// The saved meal with this id.
    EditMeal(String),
    /// Snapshot of the records committed together, in their reviewed order.
    SavedBatch {
        id: String,
        records: std::rc::Rc<[crate::features::capture::model::Record]>,
    },
    SavedObservation {
        id: String,
        record: std::rc::Rc<crate::features::capture::model::Record>,
    },
    /// Persistent general assistant conversations.
    Assistant,
    /// Settings.
    Settings,
    /// Height, age and sex used for health calculations.
    BodyProfile,
    /// Stored model profiles and their global default.
    ModelSettings,
    ModelProfileEdit(ModelEditor),
    AppearanceSettings,
    UpdateSettings,
    AssistantStudio,
    /// Confirmed local assistant memories.
    SavedMemories,
    /// Credentials for a current authorized external integration.
    IntegrationCredentials(crate::extension_host::capabilities::integrations::Owner),
    /// Backup and restore, from Settings.
    BackupSettings,
    BackupCloud,
    BackupHistory(Signal<Option<String>>),
    BackupEncryption,
    BackupWebDav,
    ManageStorage,
    PhotoLibrary {
        archived: bool,
    },
    /// Local Android Accessibility auto-capture, from Settings.
    AutoCaptureSettings,
    PaymentRules {
        merchants: bool,
    },
    PaymentRule {
        provider: Option<String>,
        name: String,
    },
    /// Local, payload-free operational diagnostics and individual traces.
    Diagnostics(Option<String>),
    DiagnosticTrace(String),
    /// Installed extensions and their permissions, from Settings.
    Extensions,
    ExtensionDetail(String),
    ExtensionPage(String),
    ExtensionFeature {
        extension: String,
        route: String,
        params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
    },
    ProviderUnavailable {
        kind: navi_extensions::EntryPointKind,
        params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
    },
    ExtensionProposal {
        session_id: String,
        proposal_id: String,
    },
    /// Native recovery for a semantic Records day entry.
    RecordsDay {
        day: Day,
        filter: RecordsFocus,
    },
    /// Exact-day native note editor opened by a Review extension.
    ReviewNoteDay(Day),
    /// An own financial account.
    Account(String),
    ArchivedAccounts,
    Holding(String),
    AssetHistory {
        comparison: Option<(Day, Day)>,
    },
    AssetSnapshots,
    ClosedHoldings,
    StatementImport,
    ReceiptReview,
    FocusedReceipt(usize),
    PricesAndRates(Option<String>),
    HistoricalRate {
        currency: navi_finance::currency::Currency,
        from: Day,
        to: Day,
    },
}

/// Native editor workflow opened from a selected account detail provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountTask {
    CheckBalance,
    BackfillOpening,
    EditAccount,
}

/// Native holding task; the security identity belongs to the outer route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldingTask {
    EditHolding,
    UpdatePrice { day: Day },
    BindListing,
    OpenTrade { trade: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetDetail {
    Account,
    Holding,
}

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
}

pub use crate::app::Tab;

/// The semantic day entry used by Today spending and Review calendars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsFocus {
    All,
    Transactions,
    Meal,
    Body,
    Weight,
    Garmin,
    Event,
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

/// Store the threshold crossing, never a stream of pixel offsets.
#[derive(Clone, Copy, Default, PartialEq)]
struct Reading([bool; 4]);

pub(super) fn set_reading(tab: Tab, scrolled: bool) {
    let state = global::<Reading>();
    let index = tab_slot(tab);
    if state.get_untracked().0[index] != scrolled {
        state.update(|value| value.0[index] = scrolled);
    }
}

pub(crate) fn compact_heading(tab: Tab) -> bool {
    global::<Reading>().get().0[tab_slot(tab)]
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
            open_semantic_or_recovery(navi_extensions::EntryPointKind::AssetHistory, params);
            return;
        }
        Route::ArchivedAccounts => {
            open_semantic_or_recovery(
                navi_extensions::EntryPointKind::ArchivedAccounts,
                Default::default(),
            );
            return;
        }
        Route::ClosedHoldings => {
            open_semantic_or_recovery(
                navi_extensions::EntryPointKind::ClosedHoldings,
                Default::default(),
            );
            return;
        }
        Route::AssetSnapshots => {
            open_semantic_or_recovery(
                navi_extensions::EntryPointKind::NetWorthSnapshots,
                Default::default(),
            );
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

const MAX_EXTENSION_PAGE_FRAMES: usize = 8;

fn ready_extension(id: &str) -> Result<crate::extension_host::Extension, String> {
    use crate::{extension_host as extensions, i18n::catalog::copy};
    extensions::get(id)
        .filter(|ext| {
            ext.enabled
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
pub fn extension_feature_available(
    extension: &str,
    route: &str,
    params: &std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) -> bool {
    ready_extension(extension).is_ok_and(|ext| ext.manifest().route(route, params).is_ok())
}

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
pub fn open_extension_root(id: &str) -> Result<(), String> {
    ready_extension(id)?;
    push_extension_page(Route::ExtensionPage(id.into()))
}

/// A script can only name one of its own package's declared pages. Validate
/// the live declaration again before pushing the exact data-only route.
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

/// Open the selected Records provider's declared day entry. Keep the narrow
/// native day inspector only for dates outside its declared read window.
/// This pushes over the invoking page; callers choose whether to switch tabs.
pub fn open_records_day(day: Day, filter: RecordsFocus) {
    use crate::{extension_host as extensions, infrastructure::clock};
    use navi_extensions::{EntryPointKind, RouteParam};
    use std::collections::BTreeMap;

    let provider = extensions::registry::providers::available_entry(EntryPointKind::RecordsDay)
        .and_then(|id| extensions::get(&id));
    let in_window = provider.as_ref().is_none_or(|extension| {
        extension
            .manifest()
            .inputs
            .records
            .as_ref()
            .is_some_and(|spec| {
                let today = clock::today();
                spec.day_index && (today.plus_days(1 - i32::from(spec.days))..=today).contains(&day)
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
                        RecordsFocus::Meal => "meal",
                        RecordsFocus::Body => "body",
                        RecordsFocus::Weight => "weight",
                        RecordsFocus::Garmin => "garmin",
                        RecordsFocus::Event => "event",
                    }
                    .into(),
                ),
            ),
        ]);
        open_semantic_or_recovery(EntryPointKind::RecordsDay, params);
        return;
    }
    push(Route::RecordsDay { day, filter });
}

/// Resolve the selected Assets provider's exact object entry. System
/// editors and explicit native recovery bypass this semantic dispatch.
fn open_asset_detail(kind: AssetDetail, id: String) {
    let params = std::collections::BTreeMap::from([(
        "id".into(),
        navi_extensions::RouteParam::Text(id.clone()),
    )]);
    open_semantic_or_recovery(kind.entry(), params);
}

/// Prices & rates is an independent feature selection, not a dependency on
/// the selected Assets tab package. Both entry paths retain their scope.
pub(crate) fn open_valuation(security: Option<String>, selection: Option<(&str, Option<&str>)>) {
    use navi_extensions::{EntryPointKind, RouteParam};
    let section = crate::features::finance::ui::prices_and_rates::initial_archive_section(
        security.as_deref(),
    );
    let mut params = std::collections::BTreeMap::from([
        (
            "security".into(),
            RouteParam::Text(security.clone().unwrap_or_default()),
        ),
        ("currency".into(), RouteParam::Text(String::new())),
        ("section".into(), RouteParam::Text(section.into())),
    ]);
    if let Some((period, cursor)) = selection {
        params.insert("period".into(), RouteParam::Text(period.into()));
        params.insert(
            "cursor".into(),
            RouteParam::Text(cursor.unwrap_or_default().into()),
        );
    }
    open_semantic_or_recovery(EntryPointKind::ValuationMaintenance, params);
}

/// A recorded Garmin day is always readable, even without the optional
/// feature or outside its granted history window. Only a ready provider owns
/// the richer day page; the native receipt keeps metrics read-only and owns photos.
pub(crate) fn open_wearable_day(day: Day) {
    {
        use crate::{extension_host as extensions, infrastructure::clock};
        use navi_extensions::{EntryPointKind, RouteParam};
        let kind = EntryPointKind::GarminDay;
        let in_window = extensions::registry::providers::available_entry(kind)
            .and_then(|id| extensions::get(&id))
            .is_some_and(|extension| {
                extension
                    .manifest()
                    .inputs
                    .health
                    .as_ref()
                    .is_some_and(|spec| {
                        let today = clock::today();
                        (today.plus_days(1 - i32::from(spec.days))..=today).contains(&day)
                    })
            });
        if in_window
            && open_semantic_feature(
                kind,
                std::collections::BTreeMap::from([(
                    "day".into(),
                    RouteParam::Text(day.to_string()),
                )]),
            )
        {
            return;
        }
    }
    crate::shell::home::health_sheets().garmin.set(Some(day));
}

/// Resolve independently selected features through the same declaration,
/// grant, dependency and stack checks, regardless of the invoking page.
fn open_semantic_feature(
    kind: navi_extensions::EntryPointKind,
    params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) -> bool {
    use crate::extension_host as extensions;
    let Some(id) = extensions::registry::providers::available_entry(kind) else {
        return false;
    };
    let Some(extension) = extensions::get(&id) else {
        return false;
    };
    let Some(route) = extension.manifest().entry_point(kind) else {
        return false;
    };
    // Earlier valuation providers declare just security, currency and section.
    // Deliver chart focus only to a provider that declares both optional hints.
    let mut params = params;
    if kind == navi_extensions::EntryPointKind::ValuationMaintenance {
        let accepts_focus = extension
            .manifest()
            .routes
            .iter()
            .any(|r| r.id == route && r.params.contains_key("period"));
        for key in ["period", "cursor"] {
            if accepts_focus {
                params
                    .entry(key.into())
                    .or_insert_with(|| navi_extensions::RouteParam::Text(String::new()));
            } else {
                params.remove(key);
            }
        }
    }
    let feature = Route::ExtensionFeature {
        extension: id.clone(),
        route: route.to_owned(),
        params: params.clone(),
    };
    open().contains(&feature) || open_extension_page(&id, route, &params).is_ok()
}

pub(crate) fn open_semantic_or_recovery(
    kind: navi_extensions::EntryPointKind,
    params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) {
    if !open_semantic_feature(kind, params.clone()) {
        push_native(Route::ProviderUnavailable { kind, params });
    } else if kind == navi_extensions::EntryPointKind::HistoricalRate {
        // This exact owner-initiated route starts the same bounded backfill
        // after initial navigation or a successful provider recovery.
        let text = |key| match params.get(key) {
            Some(navi_extensions::RouteParam::Text(value)) => value.as_str(),
            _ => unreachable!("validated historical-rate entry"),
        };
        let currency =
            navi_finance::currency::Currency::parse(text("currency")).expect("validated currency");
        let from: Day = text("from").parse().expect("validated from day");
        let to: Day = text("to").parse().expect("validated to day");
        crate::features::finance::history::request_gap(currency, from.0, to.0);
    }
}

/// The owner opened an exact missing-rate span. Selecting the provider is
/// navigation, not an extension query; the existing native backfill starts
/// for that span after a provider is available.
fn open_historical_rate(currency: navi_finance::currency::Currency, from: Day, to: Day) {
    use navi_extensions::{EntryPointKind, RouteParam};
    if currency != navi_finance::currency::Currency::CNY
        && from <= to
        && to <= crate::infrastructure::clock::today()
    {
        let params = std::collections::BTreeMap::from([
            ("currency".into(), RouteParam::Text(currency.code().into())),
            ("from".into(), RouteParam::Text(from.to_string())),
            ("to".into(), RouteParam::Text(to.to_string())),
        ]);
        open_semantic_or_recovery(EntryPointKind::HistoricalRate, params);
        return;
    }
    crate::ui::toast::show_toast(
        crate::i18n::catalog::copy("Invalid historical rate range.", "历史汇率区间无效。"),
        None,
    );
}

/// The existing native editor can rename the account. Retarget the exact
/// originating semantic page only after its saved identity changes.
pub(crate) fn retarget_account_detail(old: &str, new: &str) {
    use navi_extensions::{EntryPointKind, RouteParam};
    let stack = open();
    let replacement = if old != new {
        match stack.last() {
            Some(Route::ExtensionFeature {
                extension,
                route,
                params,
            }) if params.get("id") == Some(&RouteParam::Text(old.into()))
                && crate::extension_host::get(extension).is_some_and(|ext| {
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
        if let Some(replacement) = replacement
            && let Some(parent) = routes.0.last_mut()
        {
            *parent = replacement;
        }
    });
}

/// Leave the detail stack for all dates, including on a retained Records tab.
pub(crate) fn all_records() {
    batch(|| {
        crate::shell::records_jump::clear_dates();
        truncate(0);
        select(Tab::Records);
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

/// Only the shell knows which extension routes expose quote and FX data.
pub(crate) fn market_view() -> crate::features::finance::market::MarketView {
    let routes = open();
    let show_rates = match routes.last() {
        Some(Route::PricesAndRates(None)) => true,
        Some(Route::ExtensionFeature {
            extension,
            route,
            params,
        }) => crate::extension_host::get(extension).is_some_and(|ext| {
            ext.manifest()
                .entry_point(navi_extensions::EntryPointKind::ValuationMaintenance)
                == Some(route.as_str())
                && params.get("security") == Some(&navi_extensions::RouteParam::Text(String::new()))
        }),
        _ => false,
    };
    let quote_visible = match routes.last() {
        None => matches!(tab(), Tab::Assets | Tab::Review),
        Some(
            Route::Account(_)
            | Route::Holding(_)
            | Route::PricesAndRates(_)
            | Route::AssetHistory { .. }
            | Route::AssetSnapshots,
        ) => true,
        Some(Route::ExtensionFeature {
            extension, route, ..
        }) => {
            use navi_extensions::EntryPointKind::*;
            crate::extension_host::get(extension).is_some_and(|ext| {
                [
                    AccountDetail,
                    HoldingDetail,
                    ValuationMaintenance,
                    AssetHistory,
                    NetWorthSnapshots,
                ]
                .into_iter()
                .any(|kind| ext.manifest().entry_point(kind) == Some(route.as_str()))
            })
        }
        _ => false,
    };

    crate::features::finance::market::MarketView {
        show_rates,
        quote_visible,
    }
}
