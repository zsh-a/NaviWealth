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
    ExtensionProposal {
        session_id: String,
        proposal_id: String,
    },
    /// Review's Finance and Body pages, for the period chosen on the tab.
    ReviewFinance,
    ReviewBody,
    /// An own financial account.
    Account(String),
    AccountCheck(String),
    ArchivedAccounts,
    Holding(String),
    AssetHistory {
        comparison: Option<(Day, Day)>,
    },
    AssetSnapshots,
    AssetAllocation,
    ClosedHoldings,
    StatementImport,
    PricesAndRates(Option<String>),
    ExchangeRate(navi_finance::currency::Currency),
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

/// The home's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Today,
    Records,
    Assets,
    Review,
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
    routes().update(|routes| {
        if !routes.0.contains(&route) {
            routes.0.push(route);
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
