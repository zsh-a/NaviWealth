//! The extension manifest: identity, the host API version it targets, the slots it contributes
//! to, the inputs it needs and the permissions those inputs require.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{RecordKind, Slot};

/// The host API version this crate implements.
pub const API_VERSION: &str = "4";

/// Storage namespaces have the same identity contract as installed manifests.
pub fn valid_extension_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A capability the owner grants per extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// Read CNY transactions (date-bounded, read-only snapshot).
    ReadFinance,
    /// Propose declared record kinds through the normal owner review.
    ProposeRecords,
    /// Read the owner's current portfolio and open its native object details.
    ReadPortfolio,
    /// Read the exact selected account, including native transaction/check history.
    ReadAccountDetails,
    /// Read the exact selected holding and its local price/trade history.
    ReadHoldingDetails,
    /// Read local valuation archive, rate observations and provenance.
    ReadValuationRecords,
    /// Read immutable recorded net-worth snapshots and copied observations.
    ReadValuationSnapshots,
    /// Read bounded estimated portfolio history on civil dates.
    ReadPortfolioHistory,
    /// Read all estimated native asset history and attribution, with explicit separate grant.
    ReadAssetHistory,
    /// Read explicitly declared native record kinds within the granted dates.
    ReadRecords,
    /// Read the declared aggregate native Review sections.
    ReadReview,
    /// Read the fixed aggregate Today summary, without historical rows.
    ReadToday,
    /// Publish facts the Review reading may cite.
    PublishFacts,
    /// Publish explicitly declared, read-only extension services.
    PublishServices,
    /// Add a record declared by this extension, only on the owner's action.
    WriteEvents,
    /// Read the locally stored, date-bounded sleep summary for event observations.
    ReadHealth,
    /// Read explicitly selected aggregate local health series.
    ReadHealthSeries,
    /// Execute an explicitly declared integration; credentials remain native.
    RunIntegration,
    /// Persist provider-owned daily health observations through a current task.
    WriteHealthObservations,
    /// Use a declared Bluetooth profile during an active foreground page.
    UseBle,
    /// Offer measurements to the ordinary native confirmation workflow.
    WriteMeasurementDrafts,
    /// Read the exact opened meal or body record, never a history of raw records.
    ReadHealthRecords,
    /// Parse a file explicitly picked by the owner into a statement draft.
    ImportFile,
    /// Read the selected holding's current position, not other holdings.
    ReadHoldings,
    /// Owner-tapped event-detail model review through host consent.
    ModelCalls,
    /// Run a declared structured model task after direct owner consent.
    ModelTasks,
    /// Read a bounded UTF-8 file explicitly picked by the owner.
    FileTasks,
    /// Ask a fixed, read-only host source after owner consent.
    SourceTasks,
    /// Observe just-confirmed statement rows within the granted finance window.
    ImportHook,
    /// Observe declared foreground occurrence metadata and offer inert suggestions.
    ObserveEvents,
    /// Suggest a merchant/category for the current statement review row.
    EnrichStatement,
    /// Expose fixed read-only tools to the owner's assistant conversation.
    AssistantTools,
}

impl Permission {
    pub const fn key(self) -> &'static str {
        match self {
            Self::ReadFinance => "read-finance",
            Self::ProposeRecords => "propose-records",
            Self::ReadPortfolio => "read-portfolio",
            Self::ReadAccountDetails => "read-account-details",
            Self::ReadHoldingDetails => "read-holding-details",
            Self::ReadValuationRecords => "read-valuation-records",
            Self::ReadValuationSnapshots => "read-valuation-snapshots",
            Self::ReadPortfolioHistory => "read-portfolio-history",
            Self::ReadAssetHistory => "read-asset-history",
            Self::ReadRecords => "read-records",
            Self::ReadReview => "read-review",
            Self::ReadToday => "read-today",
            Self::PublishFacts => "publish-facts",
            Self::PublishServices => "publish-services",
            Self::WriteEvents => "write-events",
            Self::ReadHealth => "read-health",
            Self::ReadHealthSeries => "read-health-series",
            Self::RunIntegration => "run-integration",
            Self::WriteHealthObservations => "write-health-observations",
            Self::UseBle => "use-ble",
            Self::WriteMeasurementDrafts => "write-measurement-drafts",
            Self::ReadHealthRecords => "read-health-records",
            Self::ImportFile => "import-file",
            Self::ReadHoldings => "read-holdings",
            Self::ModelCalls => "model-calls",
            Self::ModelTasks => "model-tasks",
            Self::FileTasks => "file-tasks",
            Self::SourceTasks => "source-tasks",
            Self::ImportHook => "import-hook",
            Self::ObserveEvents => "observe-events",
            Self::EnrichStatement => "enrich-statement",
            Self::AssistantTools => "assistant-tools",
        }
    }
}

/// Domain draft kinds that executable packages may ask the owner to confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DraftKind {
    Money,
    Meal,
    Weight,
    Trade,
    Balance,
    Price,
    Note,
    Account,
    Budget,
}

/// Inputs an extension asks the host to prepare for each run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputSpec {
    /// Days of transactions before today (needs [`Permission::ReadFinance`]).
    #[serde(default)]
    pub transactions_days: Option<u16>,
    /// Inclusive history window ending today; requires ReadPortfolioHistory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portfolio_history_days: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<crate::ReviewSpec>,
    /// Owner-granted record query kinds and inclusive civil-day window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<crate::RecordReadSpec>,
    /// Days of this package's own event records; never another namespace.
    #[serde(default)]
    pub events_days: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<crate::HealthSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_records: Option<crate::HealthRecordSpec>,
}

/// A required, independently owner-granted reader/provider pair. Every
/// named fact and record kind is exact; there is no wildcard access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub provider: String,
    #[serde(default)]
    pub facts: Vec<String>,
    #[serde(default)]
    pub record_kinds: Vec<String>,
    #[serde(default)]
    pub events_days: Option<u16>,
    /// Exact expected service contracts, independently reviewed with this pair.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<crate::ServiceSpec>,
}
/// Validate the installed graph without requiring missing providers to be
/// installed. Missing providers suspend the reader; cycles are not valid.
pub fn check_dependency_graph<'a>(
    manifests: impl IntoIterator<Item = &'a Manifest>,
) -> Result<(), String> {
    use std::collections::{HashMap, HashSet};
    let graph = manifests
        .into_iter()
        .map(|m| (m.id.as_str(), m))
        .collect::<HashMap<_, _>>();
    fn visit<'a>(
        id: &'a str,
        graph: &HashMap<&'a str, &'a Manifest>,
        active: &mut HashSet<&'a str>,
        done: &mut HashSet<&'a str>,
    ) -> Result<(), String> {
        if done.contains(id) {
            return Ok(());
        }
        let Some(manifest) = graph.get(id) else {
            return Ok(());
        };
        if active.len() >= 32 || !active.insert(id) {
            return Err("cyclic or too deep extension dependency".into());
        }
        for dep in &manifest.dependencies {
            visit(&dep.provider, graph, active, done)?;
        }
        active.remove(id);
        done.insert(id);
        Ok(())
    }
    let mut active = HashSet::new();
    let mut done = HashSet::new();
    for id in graph.keys() {
        visit(id, &graph, &mut active, &mut done)?;
    }
    Ok(())
}
impl Dependency {
    pub fn check(&self, reader: &str) -> Result<(), String> {
        let unique = |ids: &[String], max: usize| {
            ids.iter()
                .enumerate()
                .all(|(i, id)| valid_extension_id(id) && id.len() <= max && !ids[..i].contains(id))
        };
        if !valid_extension_id(&self.provider)
            || self.provider == reader
            || (self.facts.is_empty() && self.record_kinds.is_empty() && self.services.is_empty())
            || self.facts.len() > 24
            || self.record_kinds.len() > 12
            || !unique(&self.facts, 40)
            || !unique(&self.record_kinds, 32)
            || (self.record_kinds.is_empty() != self.events_days.is_none())
            || self
                .events_days
                .is_some_and(|days| !(1..=366).contains(&days))
        {
            return Err("invalid extension dependency scope".into());
        }
        crate::service::check_services(&self.services)?;
        Ok(())
    }
}

/// One of the stable shell tabs that can be owned by a selected extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PageTab {
    Today,
    Records,
    Assets,
    Review,
}

/// A declared primitive parameter of an extension-owned page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteParamKind {
    Text,
    Integer,
    Boolean,
    Day,
}

/// Route arguments are bounded primitives, never arbitrary app handles.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RouteParam {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

impl RouteParamKind {
    fn accepts(self, value: &RouteParam) -> bool {
        match (self, value) {
            (Self::Text, RouteParam::Text(text)) => {
                text.chars().count() <= 256 && !text.chars().any(char::is_control)
            }
            (Self::Integer, RouteParam::Integer(n)) => {
                (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(n)
            }
            (Self::Boolean, RouteParam::Boolean(_)) => true,
            (Self::Day, RouteParam::Text(day)) => day
                .parse::<jiff::civil::Date>()
                .is_ok_and(|parsed| parsed.to_string() == *day),
            _ => false,
        }
    }
}

/// Shell-drawn affordances. These only notify the active feature; they never
/// grant access, run a command or intercept navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolbarAction {
    Search,
    More,
}

/// Stable identity, native header title, and exact argument contract for
/// one page of this extension. A route cannot target a different package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteSpec {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_en: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub toolbar: Vec<ToolbarAction>,
    pub params: BTreeMap<String, RouteParamKind>,
}

impl RouteSpec {
    fn check(&self) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || std::iter::once(&self.title)
                .chain(&self.title_en)
                .any(|title| {
                    title.trim().is_empty()
                        || title.chars().count() > 80
                        || title.chars().any(char::is_control)
                })
            || self.toolbar.len() > 2
            || self.toolbar.windows(2).any(|pair| pair[0] == pair[1])
            || self.params.len() > 8
            || !self.params.keys().all(|key| valid_extension_id(key))
        {
            return Err("invalid extension route declaration".into());
        }
        Ok(())
    }

    fn check_params(&self, params: &BTreeMap<String, RouteParam>) -> Result<(), String> {
        if params.len() != self.params.len()
            || self
                .params
                .iter()
                .any(|(key, kind)| params.get(key).is_none_or(|param| !kind.accepts(param)))
        {
            return Err("extension route arguments do not match the declared parameters".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EntryPointKind {
    GarminDay,
    RecordsDay,
    AccountDetail,
    HoldingDetail,
    ValuationMaintenance,
    ValuationRecords,
    CloseVersions,
    HistoricalRate,
    NetWorthSnapshots,
    SnapshotDetail,
    AssetHistory,
    AssetHistoryAt,
    AssetChanges,
    ArchivedAccounts,
    ClosedHoldings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageEntry {
    pub kind: EntryPointKind,
    pub route: String,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtensionIcon {
    Calendar,
    Watch,
    Scale,
    Wallet,
    Heart,
    Receipt,
    Chart,
    Chip,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<ExtensionIcon>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
}

impl DisplayMetadata {
    pub fn valid(&self) -> bool {
        self.keywords.len() <= 16
            && self.keywords.iter().all(|word| {
                !word.trim().is_empty()
                    && word.chars().count() <= 32
                    && !word.chars().any(char::is_control)
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplayMetadata>,
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: String,
    pub slots: Vec<Slot>,
    /// Optional claim to own this tab when explicitly selected by the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_tab: Option<PageTab>,
    /// Additional full pages that owner actions in this extension can open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<RouteSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry_points: Vec<PageEntry>,
    /// Versioned, isolated structured private tables owned by this extension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_data: Option<crate::PrivateSchema>,
    /// Exact foreground event kinds this package asks the owner to observe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscriptions: Vec<crate::ForegroundEventKind>,
    /// Versioned, strictly read-only capability contracts this package publishes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<crate::ServiceSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_tasks: Vec<crate::ModelTask>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_tasks: Vec<crate::FileTask>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_tasks: Vec<crate::SourceTask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration: Option<crate::IntegrationSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ble: Option<crate::BleSpec>,
    #[serde(default)]
    pub inputs: InputSpec,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// Exact record kinds the owner is asked to grant for draft proposals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub draft_kinds: Vec<DraftKind>,
    #[serde(default)]
    pub record_kinds: Vec<RecordKind>,
    /// The owner can maintain additional kinds and pin or archive package kinds.
    #[serde(default)]
    pub owner_defined_kinds: bool,
    #[serde(default)]
    pub importer: Option<crate::ImporterSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<Dependency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_review: Option<crate::EventReviewSpec>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub import_committed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub statement_enricher: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<crate::ToolSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_contexts: Vec<crate::AgentContext>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("manifest is not valid: {0}")]
    Invalid(String),
    #[error("extension targets host API {found}; this app implements {API_VERSION}")]
    Incompatible { found: String },
}

impl Manifest {
    /// A tracking library exposes a root list and an addressable detail per kind.
    pub fn has_tracker_page(&self) -> bool {
        self.owner_defined_kinds
            && self.inputs.events_days.is_some()
            && self.routes.iter().any(|route| {
                route.id == "tracker"
                    && route.params.len() == 1
                    && route.params.get("kind") == Some(&RouteParamKind::Text)
            })
    }

    pub fn entry_point(&self, kind: EntryPointKind) -> Option<&str> {
        self.entry_points
            .iter()
            .find(|entry| entry.kind == kind)
            .map(|entry| entry.route.as_str())
    }

    pub fn source_task(&self, id: &str) -> Option<&crate::SourceTask> {
        self.source_tasks.iter().find(|task| task.id == id)
    }
    pub fn file_task(&self, id: &str) -> Option<&crate::FileTask> {
        self.file_tasks.iter().find(|task| task.id == id)
    }
    pub fn model_task(&self, id: &str) -> Option<&crate::ModelTask> {
        self.model_tasks.iter().find(|task| task.id == id)
    }

    /// Resolves an extension-owned page only when its complete parameter
    /// map exactly satisfies the declared contract.
    pub fn route(
        &self,
        route: &str,
        params: &BTreeMap<String, RouteParam>,
    ) -> Result<&RouteSpec, String> {
        let spec = self
            .routes
            .iter()
            .find(|spec| spec.id == route)
            .filter(|_| self.slots.contains(&Slot::ExtensionPage))
            .ok_or("unknown extension route")?;
        spec.check_params(params)?;
        if self.entry_point(EntryPointKind::ValuationMaintenance) == Some(route)
            && crate::valuation::valuation_route_security(params).is_none()
        {
            return Err("invalid valuation-maintenance route parameters".into());
        }
        if self.entry_point(EntryPointKind::ValuationRecords) == Some(route)
            || self.entry_point(EntryPointKind::CloseVersions) == Some(route)
        {
            crate::valuation::archive_params(params)
                .ok_or("invalid valuation archive parameters")?;
        }
        if self.entry_point(EntryPointKind::HistoricalRate) == Some(route)
            && crate::valuation::historical_rate_route_params(params).is_none()
        {
            return Err("invalid historical-rate route parameters".into());
        }
        if self.entry_point(EntryPointKind::AssetHistory) == Some(route)
            && crate::asset_history::asset_history_route_params(params).is_none()
        {
            return Err("invalid asset history route parameters".into());
        }
        if self.entry_point(EntryPointKind::AssetChanges) == Some(route)
            && !matches!(crate::asset_history::asset_history_route_params(params), Some(Some((from, to))) if from < to)
        {
            return Err("asset changes require two distinct ordered dates".into());
        }
        if self.entry_point(EntryPointKind::SnapshotDetail) == Some(route) {
            let Some(RouteParam::Text(id)) = params.get("id") else {
                return Err("missing snapshot identity".into());
            };
            crate::snapshot::check_snapshot_id(id)?;
        }
        Ok(spec)
    }

    /// Parses and validates a manifest.
    pub fn parse(json: &str) -> Result<Self, ManifestError> {
        let m: Manifest =
            serde_json::from_str(json).map_err(|e| ManifestError::Invalid(e.to_string()))?;
        m.check()?;
        Ok(m)
    }

    pub fn check(&self) -> Result<(), ManifestError> {
        let m = self;
        if m.api != API_VERSION {
            return Err(ManifestError::Incompatible {
                found: m.api.clone(),
            });
        }
        if !valid_extension_id(&m.id) {
            return Err(ManifestError::Invalid(
                "id must be 1–40 of a–z, 0–9 and '-'".into(),
            ));
        }
        if m.display.as_ref().is_some_and(|display| !display.valid()) {
            return Err(ManifestError::Invalid(
                "invalid extension search keywords".into(),
            ));
        }
        if m.name.trim().is_empty()
            || m.name.chars().count() > 40
            || m.name.chars().any(char::is_control)
        {
            return Err(ManifestError::Invalid(
                "name must be 1–40 characters".into(),
            ));
        }
        crate::package_version(&m.version).map_err(ManifestError::Invalid)?;
        if m.slots.is_empty()
            && m.record_kinds.is_empty()
            && !m.owner_defined_kinds
            && m.importer.is_none()
            && !m.import_committed
            && !m.statement_enricher
            && m.tools.is_empty()
            && m.agent_contexts.is_empty()
            && !m.model_tasks.iter().any(|task| task.agent)
            && m.subscriptions.is_empty()
            && m.services.is_empty()
        {
            return Err(ManifestError::Invalid(
                "an extension contributes to at least one slot".into(),
            ));
        }
        if m.page_tab.is_some() && !m.slots.contains(&Slot::ExtensionPage) {
            return Err(ManifestError::Invalid(
                "page_tab requires an extension-page slot".into(),
            ));
        }
        if m.importer.is_some() != m.permissions.contains(&Permission::ImportFile) {
            return Err(ManifestError::Invalid(
                "an importer requires import-file and vice versa".into(),
            ));
        }
        if let Some(importer) = &m.importer {
            importer.check().map_err(ManifestError::Invalid)?;
        }
        if m.import_committed != m.permissions.contains(&Permission::ImportHook)
            || (m.import_committed
                && (!m.permissions.contains(&Permission::ReadFinance)
                    || m.inputs.transactions_days.is_none()))
        {
            return Err(ManifestError::Invalid(
                "import-committed requires import-hook, read-finance and transactions_days".into(),
            ));
        }
        if m.statement_enricher != m.permissions.contains(&Permission::EnrichStatement) {
            return Err(ManifestError::Invalid(
                "statement enricher requires enrich-statement and vice versa".into(),
            ));
        }
        let has_agent_capabilities = !m.tools.is_empty()
            || !m.agent_contexts.is_empty()
            || m.model_tasks.iter().any(|task| task.agent);
        if has_agent_capabilities != m.permissions.contains(&Permission::AssistantTools)
            || m.tools.len() > 8
            || m.tools
                .iter()
                .enumerate()
                .any(|(i, tool)| m.tools[..i].iter().any(|old| old.id == tool.id))
        {
            return Err(ManifestError::Invalid(
                "assistant-tools requires declared read/context or agent model tasks, with at most eight unique read tools".into(),
            ));
        }
        for tool in &m.tools {
            tool.check().map_err(ManifestError::Invalid)?;
        }
        if m.agent_contexts.len() > crate::MAX_AGENT_CONTEXTS
            || m.agent_contexts
                .iter()
                .enumerate()
                .any(|(i, context)| m.agent_contexts[..i].iter().any(|old| old.id == context.id))
        {
            return Err(ManifestError::Invalid(
                "agent contexts must have unique bounded declarations".into(),
            ));
        }
        for context in &m.agent_contexts {
            context.check(m).map_err(ManifestError::Invalid)?;
        }
        if m.dependencies.len() > 8
            || (!m.dependencies.is_empty() && m.slots.is_empty() && !has_agent_capabilities)
            || m.dependencies.iter().enumerate().any(|(i, d)| {
                m.dependencies[..i]
                    .iter()
                    .any(|old| old.provider == d.provider)
            })
        {
            return Err(ManifestError::Invalid(
                "dependencies require script slots and up to eight unique providers".into(),
            ));
        }
        for dep in &m.dependencies {
            dep.check(&m.id).map_err(ManifestError::Invalid)?;
        }
        if m.event_review.is_some() != m.permissions.contains(&Permission::ModelCalls) {
            return Err(ManifestError::Invalid(
                "event review requires model-calls and vice versa".into(),
            ));
        }
        if let Some(review) = &m.event_review {
            review
                .check(&m.record_kinds, &m.permissions)
                .map_err(ManifestError::Invalid)?;
        }
        if m.permissions.contains(&Permission::ReadHoldings)
            && !m.slots.contains(&Slot::HoldingDetails)
        {
            return Err(ManifestError::Invalid(
                "read-holdings requires a holding-details slot".into(),
            ));
        }
        if m.record_kinds.len() > 12
            || m.record_kinds
                .iter()
                .enumerate()
                .any(|(i, k)| m.record_kinds[..i].iter().any(|old| old.id == k.id))
        {
            return Err(ManifestError::Invalid(
                "at most twelve unique record kinds".into(),
            ));
        }
        let records = !m.record_kinds.is_empty() || m.owner_defined_kinds;
        if m.permissions.contains(&Permission::WriteEvents) != records {
            return Err(ManifestError::Invalid(
                "record kinds require write-events and vice versa".into(),
            ));
        }
        for kind in &m.record_kinds {
            kind.check().map_err(ManifestError::Invalid)?;
            if crate::records::is_owner_kind_id(&kind.id) {
                return Err(ManifestError::Invalid(
                    "record kind id is reserved for the owner".into(),
                ));
            }
        }
        if let Some(days) = m.inputs.transactions_days {
            if days == 0 || days > 366 {
                return Err(ManifestError::Invalid(
                    "transactions_days must be 1–366".into(),
                ));
            }
            if !m.permissions.contains(&Permission::ReadFinance) {
                return Err(ManifestError::Invalid(
                    "transactions need the read-finance permission".into(),
                ));
            }
        }
        if m.inputs.portfolio_history_days.is_some()
            != m.permissions.contains(&Permission::ReadPortfolioHistory)
            || m.inputs
                .portfolio_history_days
                .is_some_and(|days| !(1..=366).contains(&days))
        {
            return Err(ManifestError::Invalid(
                "portfolio_history_days requires read-portfolio-history and 1–366 inclusive days"
                    .into(),
            ));
        }
        if m.inputs.review.is_some() != m.permissions.contains(&Permission::ReadReview) {
            return Err(ManifestError::Invalid(
                "review input requires read-review and vice versa".into(),
            ));
        }
        if let Some(spec) = &m.inputs.review {
            spec.check().map_err(ManifestError::Invalid)?;
            if !m.slots.contains(&Slot::ExtensionPage) {
                return Err(ManifestError::Invalid(
                    "Review summary requires extension-page".into(),
                ));
            }
        }
        if m.inputs.records.is_some() != m.permissions.contains(&Permission::ReadRecords) {
            return Err(ManifestError::Invalid(
                "records input requires read-records and vice versa".into(),
            ));
        }
        if let Some(spec) = &m.inputs.records {
            spec.check().map_err(ManifestError::Invalid)?;
        }
        if m.inputs.health.is_some() != m.permissions.contains(&Permission::ReadHealthSeries) {
            return Err(ManifestError::Invalid(
                "health input requires read-health-series and vice versa".into(),
            ));
        }
        if let Some(spec) = &m.inputs.health {
            spec.check().map_err(ManifestError::Invalid)?;
            if m.tools.is_empty()
                && m.agent_contexts.is_empty()
                && !m.slots.iter().any(|slot| {
                    matches!(
                        slot,
                        Slot::TodayCards
                            | Slot::TodaySuggestions
                            | Slot::ReviewSections
                            | Slot::Settings
                            | Slot::ExtensionPage
                    )
                })
            {
                return Err(ManifestError::Invalid(
                    "health series require a non-object contribution or assistant tool".into(),
                ));
            }
        }
        if m.integration.is_some() != m.permissions.contains(&Permission::RunIntegration) {
            return Err(ManifestError::Invalid(
                "integration requires run-integration and vice versa".into(),
            ));
        }
        if let Some(spec) = &m.integration {
            spec.check().map_err(ManifestError::Invalid)?;
            if !m.slots.iter().any(|slot| slot.allows_actions()) {
                return Err(ManifestError::Invalid(
                    "integration requires an owner-facing action scope".into(),
                ));
            }
        }
        if m.integration
            .as_ref()
            .is_some_and(|spec| spec.health_observations)
            != m.permissions.contains(&Permission::WriteHealthObservations)
        {
            return Err(ManifestError::Invalid(
                "health observation integration requires write-health-observations and vice versa"
                    .into(),
            ));
        }
        if m.ble.is_some() != m.permissions.contains(&Permission::UseBle) {
            return Err(ManifestError::Invalid(
                "Bluetooth profiles require use-ble and vice versa".into(),
            ));
        }
        if let Some(spec) = &m.ble {
            spec.check().map_err(ManifestError::Invalid)?;
            if !m.slots.iter().any(|slot| slot.allows_actions()) {
                return Err(ManifestError::Invalid(
                    "Bluetooth requires an owner-facing action scope".into(),
                ));
            }
        }
        if m.permissions.contains(&Permission::WriteMeasurementDrafts)
            && !m.slots.iter().any(|slot| slot.allows_actions())
        {
            return Err(ManifestError::Invalid(
                "measurement drafts require an owner-facing action scope".into(),
            ));
        }
        if m.inputs.health_records.is_some()
            != m.permissions.contains(&Permission::ReadHealthRecords)
        {
            return Err(ManifestError::Invalid(
                "health_records requires read-health-records and vice versa".into(),
            ));
        }
        if let Some(spec) = &m.inputs.health_records {
            spec.check().map_err(ManifestError::Invalid)?;
            if !m.slots.contains(&Slot::RecordDetails) {
                return Err(ManifestError::Invalid(
                    "selected health records require record-details".into(),
                ));
            }
        }
        if let Some(days) = m.inputs.events_days
            && (!(1..=366).contains(&days) || !records)
        {
            return Err(ManifestError::Invalid(
                "events_days requires own record kinds and 1–366 days".into(),
            ));
        }
        if m.model_tasks.is_empty() == m.permissions.contains(&Permission::ModelTasks)
            || m.model_tasks.len() > crate::MAX_MODEL_TASKS
            || (m.model_tasks.iter().any(|task| !task.agent)
                && !m.slots.iter().any(|slot| slot.allows_actions()))
            || m.model_tasks
                .iter()
                .enumerate()
                .any(|(i, task)| m.model_tasks[..i].iter().any(|old| old.id == task.id))
        {
            return Err(ManifestError::Invalid(
                "model-tasks requires up to four unique tasks; standalone tasks need an interactive slot".into(),
            ));
        }
        for task in &m.model_tasks {
            task.check().map_err(ManifestError::Invalid)?;
        }
        if m.file_tasks.is_empty() == m.permissions.contains(&Permission::FileTasks)
            || m.file_tasks.len() > crate::MAX_FILE_TASKS
            || (!m.file_tasks.is_empty() && !m.slots.iter().any(|slot| slot.allows_actions()))
            || m.file_tasks
                .iter()
                .enumerate()
                .any(|(i, task)| m.file_tasks[..i].iter().any(|old| old.id == task.id))
        {
            return Err(ManifestError::Invalid(
                "file-tasks requires up to four unique tasks and an interactive slot".into(),
            ));
        }
        for task in &m.file_tasks {
            task.check().map_err(ManifestError::Invalid)?;
        }
        if m.source_tasks.is_empty() == m.permissions.contains(&Permission::SourceTasks)
            || m.source_tasks.len() > crate::MAX_SOURCE_TASKS
            || (!m.source_tasks.is_empty() && !m.slots.iter().any(|slot| slot.allows_actions()))
            || m.source_tasks
                .iter()
                .enumerate()
                .any(|(i, task)| m.source_tasks[..i].iter().any(|old| old.id == task.id))
        {
            return Err(ManifestError::Invalid(
                "source-tasks requires up to four unique tasks and an interactive slot".into(),
            ));
        }
        for task in &m.source_tasks {
            task.check().map_err(ManifestError::Invalid)?;
        }
        if m.services.is_empty() == m.permissions.contains(&Permission::PublishServices) {
            return Err(ManifestError::Invalid(
                "publish-services requires declared services and vice versa".into(),
            ));
        }
        crate::service::check_services(&m.services).map_err(ManifestError::Invalid)?;
        for spec in &m.services {
            spec.check_source(m.private_data.as_ref())
                .map_err(ManifestError::Invalid)?;
        }
        if m.subscriptions.is_empty() == m.permissions.contains(&Permission::ObserveEvents)
            || m.subscriptions.len() > 6
            || m.subscriptions
                .iter()
                .enumerate()
                .any(|(i, kind)| m.subscriptions[..i].contains(kind))
        {
            return Err(ManifestError::Invalid(
                "observe-events requires unique declared subscriptions and vice versa".into(),
            ));
        }
        if let Some(schema) = &m.private_data {
            schema.check().map_err(ManifestError::Invalid)?;
        }
        if m.routes.len() > 16
            || (!m.routes.is_empty() && !m.slots.contains(&Slot::ExtensionPage))
            || m.routes
                .iter()
                .enumerate()
                .any(|(i, route)| m.routes[..i].iter().any(|previous| previous.id == route.id))
        {
            return Err(ManifestError::Invalid(
                "routes require extension-page and at most sixteen unique IDs".into(),
            ));
        }
        for route in &m.routes {
            route.check().map_err(ManifestError::Invalid)?;
        }
        for (index, entry) in m.entry_points.iter().enumerate() {
            if m.entry_points[..index]
                .iter()
                .any(|previous| previous.kind == entry.kind || previous.route == entry.route)
            {
                return Err(ManifestError::Invalid(
                    "duplicate semantic entry kind or route".into(),
                ));
            }
            match entry.kind {
                EntryPointKind::GarminDay => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    if !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&Permission::ReadHealthSeries)
                        || !m.inputs.health.as_ref().is_some_and(|spec| {
                            spec.series.contains(&crate::HealthSeriesKind::Garmin)
                        })
                        || !route.is_some_and(|route| {
                            route.params.len() == 1
                                && route.params.get("day") == Some(&RouteParamKind::Day)
                        })
                    {
                        return Err(ManifestError::Invalid("Garmin day entry requires the Garmin health series and exact day route".into()));
                    }
                }
                EntryPointKind::AssetHistoryAt
                | EntryPointKind::AssetChanges
                | EntryPointKind::SnapshotDetail => {
                    let (permission, params) = match entry.kind {
                        EntryPointKind::AssetHistoryAt => (
                            Permission::ReadAssetHistory,
                            BTreeMap::from([("day".into(), RouteParamKind::Day)]),
                        ),
                        EntryPointKind::AssetChanges => (
                            Permission::ReadAssetHistory,
                            BTreeMap::from([
                                ("from".into(), RouteParamKind::Day),
                                ("to".into(), RouteParamKind::Day),
                            ]),
                        ),
                        _ => (
                            Permission::ReadValuationSnapshots,
                            BTreeMap::from([("id".into(), RouteParamKind::Text)]),
                        ),
                    };
                    if !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&permission)
                        || !m
                            .routes
                            .iter()
                            .any(|route| route.id == entry.route && route.params == params)
                    {
                        return Err(ManifestError::Invalid(
                            "history drill-down requires its matching grant and exact route".into(),
                        ));
                    }
                }
                EntryPointKind::AssetHistory => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    if !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&Permission::ReadAssetHistory)
                        || !route.is_some_and(|route| {
                            route.params.len() == 2
                                && ["from", "to"].iter().all(|field| {
                                    route.params.get(*field) == Some(&RouteParamKind::Text)
                                })
                        })
                    {
                        return Err(ManifestError::Invalid(
                            "asset-history requires separate history grant and exact from/to route"
                                .into(),
                        ));
                    }
                }
                EntryPointKind::ArchivedAccounts | EntryPointKind::ClosedHoldings => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    if m.page_tab != Some(PageTab::Assets)
                        || !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&Permission::ReadPortfolio)
                        || !route.is_some_and(|route| route.params.is_empty())
                    {
                        return Err(ManifestError::Invalid("asset archive entry requires Assets tab, portfolio grant and exact zero-parameter route".into()));
                    }
                }
                EntryPointKind::NetWorthSnapshots => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    if !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&Permission::ReadValuationSnapshots)
                        || !route.is_some_and(|route| route.params.is_empty())
                    {
                        return Err(ManifestError::Invalid("net-worth-snapshots entry requires valuation snapshot grant and exact zero-parameter route".into()));
                    }
                }
                EntryPointKind::ValuationMaintenance => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    if !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&Permission::ReadValuationRecords)
                        || !route.is_some_and(|route| {
                            (route.params.len() == 3
                                || (route.params.len() == 5
                                    && ["period", "cursor"].iter().all(|key| {
                                        route.params.get(*key) == Some(&RouteParamKind::Text)
                                    })))
                                && ["security", "currency", "section"].iter().all(|field| {
                                    route.params.get(*field) == Some(&RouteParamKind::Text)
                                })
                        })
                    {
                        return Err(ManifestError::Invalid("valuation-maintenance entry requires valuation read grant and security/currency/section route with optional period/cursor pair".into()));
                    }
                }
                EntryPointKind::ValuationRecords | EntryPointKind::CloseVersions => {
                    let versions = entry.kind == EntryPointKind::CloseVersions;
                    let fields: &[&str] = if versions {
                        &["security", "market", "symbol", "currency"]
                    } else {
                        &["security", "section"]
                    };
                    let route = m.routes.iter().find(|r| r.id == entry.route);
                    if m.entry_point(EntryPointKind::ValuationMaintenance)
                        .is_none()
                        || !route.is_some_and(|r| {
                            r.params.len() == fields.len() + usize::from(versions)
                                && fields
                                    .iter()
                                    .all(|k| r.params.get(*k) == Some(&RouteParamKind::Text))
                                && (!versions || r.params.get("day") == Some(&RouteParamKind::Day))
                        })
                    {
                        return Err(ManifestError::Invalid("valuation archive requires valuation-maintenance and exact archive parameters".into()));
                    }
                }
                EntryPointKind::HistoricalRate => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    if !m.slots.contains(&Slot::ExtensionPage)
                        || !m.permissions.contains(&Permission::ReadValuationRecords)
                        || m.entry_point(EntryPointKind::ValuationMaintenance)
                            .is_none()
                        || !route.is_some_and(|route| {
                            route.params.len() == 3
                                && route.params.get("currency") == Some(&RouteParamKind::Text)
                                && route.params.get("from") == Some(&RouteParamKind::Day)
                                && route.params.get("to") == Some(&RouteParamKind::Day)
                        })
                    {
                        return Err(ManifestError::Invalid("historical-rate entry requires valuation-maintenance, valuation read grant and exact currency/from/to route".into()));
                    }
                }
                EntryPointKind::HoldingDetail => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    let valid = m.page_tab == Some(PageTab::Assets)
                        && m.slots.contains(&Slot::ExtensionPage)
                        && m.permissions.contains(&Permission::ReadPortfolio)
                        && m.permissions.contains(&Permission::ReadHoldingDetails)
                        && route.is_some_and(|route| {
                            route.params.len() == 1
                                && route.params.get("id") == Some(&RouteParamKind::Text)
                        });
                    if !valid {
                        return Err(ManifestError::Invalid("holding-detail entry requires Assets tab, both holding read grants and exact id route".into()));
                    }
                }
                EntryPointKind::AccountDetail => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    let valid = m.page_tab == Some(PageTab::Assets)
                        && m.slots.contains(&Slot::ExtensionPage)
                        && m.permissions.contains(&Permission::ReadPortfolio)
                        && m.permissions.contains(&Permission::ReadAccountDetails)
                        && route.is_some_and(|route| {
                            route.params.len() == 1
                                && route.params.get("id") == Some(&RouteParamKind::Text)
                        });
                    if !valid {
                        return Err(ManifestError::Invalid("account-detail entry requires Assets tab, both account read grants and exact id route".into()));
                    }
                }
                EntryPointKind::RecordsDay => {
                    let route = m.routes.iter().find(|route| route.id == entry.route);
                    let valid = m.page_tab == Some(PageTab::Records)
                        && m.slots.contains(&Slot::ExtensionPage)
                        && m.permissions.contains(&Permission::ReadRecords)
                        && m.inputs.records.as_ref().is_some_and(|spec| {
                            spec.day_index
                                && crate::CONFIRMED_RECORD_KINDS
                                    .iter()
                                    .all(|kind| spec.kinds.contains(kind))
                        })
                        && route.is_some_and(|route| {
                            route.params.len() == 2
                                && route.params.get("day") == Some(&RouteParamKind::Day)
                                && route.params.get("filter") == Some(&RouteParamKind::Text)
                        });
                    if !valid {
                        return Err(ManifestError::Invalid("records-day entry requires Records tab, confirmed day index and exact day/filter route".into()));
                    }
                }
            }
        }
        if m.permissions.contains(&Permission::ReadAssetHistory)
            && m.entry_point(EntryPointKind::AssetHistory).is_none()
        {
            return Err(ManifestError::Invalid(
                "read-asset-history requires asset-history semantic entry".into(),
            ));
        }
        if m.permissions.contains(&Permission::ReadValuationSnapshots)
            && m.entry_point(EntryPointKind::NetWorthSnapshots).is_none()
        {
            return Err(ManifestError::Invalid(
                "read-valuation-snapshots requires a net-worth-snapshots semantic entry".into(),
            ));
        }
        if m.permissions.contains(&Permission::ReadValuationRecords)
            && m.entry_point(EntryPointKind::ValuationMaintenance)
                .is_none()
        {
            return Err(ManifestError::Invalid(
                "read-valuation-records requires a valuation-maintenance semantic entry".into(),
            ));
        }
        if m.permissions.contains(&Permission::ReadHoldingDetails)
            && (!m.permissions.contains(&Permission::ReadPortfolio)
                || (!m.slots.contains(&Slot::HoldingDetails)
                    && m.entry_point(EntryPointKind::HoldingDetail).is_none()))
        {
            return Err(ManifestError::Invalid("read-holding-details requires read-portfolio and exact holding detail contribution or semantic entry".into()));
        }
        if m.permissions.contains(&Permission::ReadAccountDetails)
            && (!m.permissions.contains(&Permission::ReadPortfolio)
                || (!m.slots.contains(&Slot::AccountDetails)
                    && m.entry_point(EntryPointKind::AccountDetail).is_none()))
        {
            return Err(ManifestError::Invalid("read-account-details requires read-portfolio and an exact account detail contribution or semantic entry".into()));
        }
        if m.permissions.contains(&Permission::ProposeRecords) == m.draft_kinds.is_empty()
            || m.draft_kinds
                .iter()
                .enumerate()
                .any(|(i, kind)| m.draft_kinds[..i].contains(kind))
        {
            return Err(ManifestError::Invalid(
                "propose-records requires a nonempty list of unique draft kinds and vice versa"
                    .into(),
            ));
        }
        if m.slots
            .iter()
            .enumerate()
            .any(|(i, s)| m.slots[..i].contains(s))
            || m.permissions
                .iter()
                .enumerate()
                .any(|(i, p)| m.permissions[..i].contains(p))
        {
            return Err(ManifestError::Invalid(
                "duplicate slots or permissions".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"{"id":"subs","name":"固定支出管理","version":"1.0.0","api":"4","slots":["today-cards"],
        "inputs":{"transactions_days":90},"permissions":["read-finance","publish-facts"]}"#;

    #[test]
    fn integration_contract_requires_exact_independent_permissions() {
        use serde_json::json;
        let manifest = json!({
            "id":"health-provider", "name":"Health provider", "version":"1.0.0", "api":"4",
            "slots":["settings"],
            "permissions":["run-integration","write-health-observations"],
            "integration": {
                "origins":["https://service.example"], "credential":{"label":"Key", "placeholder":"Your key", "hint":"Owner API access"},
                "foreground":true,"tasks":["sync"],"health_observations":true
            }
        });
        assert!(Manifest::parse(&manifest.to_string()).is_ok());
        for permissions in [
            json!([]),
            json!(["run-integration"]),
            json!(["write-health-observations"]),
        ] {
            let mut missing = manifest.clone();
            missing["permissions"] = permissions;
            assert!(Manifest::parse(&missing.to_string()).is_err());
        }
        let mut missing = manifest.clone();
        missing["integration"] = json!(null);
        assert!(Manifest::parse(&missing.to_string()).is_err());
        let mut read_only = manifest;
        read_only["integration"]["health_observations"] = json!(false);
        read_only["permissions"] = json!(["run-integration"]);
        assert!(Manifest::parse(&read_only.to_string()).is_ok());
    }

    #[test]
    fn semantic_holding_entry_requires_assets_route_and_both_permissions() {
        use serde_json::json;
        let wire = json!({"api":"4","id":"holdings","name":"Holdings","version":"1.0.0","slots":["extension-page"],"page_tab":"assets","permissions":["read-portfolio","read-holding-details"],
          "routes":[{"id":"holding","title":"Holding","params":{"id":"text"}}],"entry_points":[{"kind":"holding-detail","route":"holding"}]});
        let manifest = Manifest::parse(&wire.to_string()).unwrap();
        assert_eq!(
            manifest.entry_point(EntryPointKind::HoldingDetail),
            Some("holding")
        );
        for (pointer, bad) in [
            ("/page_tab", json!("records")),
            ("/permissions", json!(["read-portfolio"])),
            ("/permissions", json!(["read-holding-details"])),
            ("/routes/0/params", json!({"id":"day"})),
            ("/entry_points/0/route", json!("unknown")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(Manifest::parse(&changed.to_string()).is_err(), "{pointer}");
        }
        let mut independent = wire;
        independent["entry_points"] = json!([]);
        assert!(Manifest::parse(&independent.to_string()).is_err());
        independent["slots"] = json!(["holding-details"]);
        independent["page_tab"] = json!(null);
        independent["routes"] = json!([]);
        assert!(Manifest::parse(&independent.to_string()).is_ok());
    }

    #[test]
    fn semantic_account_entry_requires_assets_route_and_both_permissions() {
        use serde_json::{Value, json};
        let wire = json!({"api":"4","id":"accounts","name":"Accounts","version":"1.0.0","slots":["extension-page"],"page_tab":"assets","permissions":["read-portfolio","read-account-details"],
            "routes":[{"id":"account","title":"Account","params":{"id":"text"}}],"entry_points":[{"kind":"account-detail","route":"account"}]});
        let manifest = Manifest::parse(&wire.to_string()).unwrap();
        assert_eq!(
            manifest.entry_point(EntryPointKind::AccountDetail),
            Some("account")
        );
        for (pointer, bad) in [
            ("/page_tab", json!("records")),
            ("/page_tab", Value::Null),
            ("/permissions", json!(["read-portfolio"])),
            ("/permissions", json!(["read-account-details"])),
            ("/routes/0/params", json!({"id":"day"})),
            ("/routes/0/params", json!({"id":"text","extra":"text"})),
            ("/entry_points/0/route", json!("unknown")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(Manifest::parse(&changed.to_string()).is_err(), "{pointer}");
        }
        let mut no_entry = wire;
        no_entry["entry_points"] = json!([]);
        assert!(Manifest::parse(&no_entry.to_string()).is_err());
        no_entry["slots"] = json!(["account-details", "extension-page"]);
        assert!(Manifest::parse(&no_entry.to_string()).is_ok());
    }

    #[test]
    fn semantic_records_day_entry_requires_exact_tab_route_and_confirmed_grant() {
        use serde_json::{Value, json};
        let wire = json!({"api":"4","id":"records","name":"Records","version":"1.0.0","slots":["extension-page"],"page_tab":"records","permissions":["read-records"],
            "inputs":{"records":{"days":3660,"day_index":true,"kinds":["transaction","meal","weight","garmin","event"]}},
            "routes":[{"id":"day","title":"单日记录","title_en":"Day","toolbar":["search","more"],"params":{"day":"day","filter":"text"}}],
            "entry_points":[{"kind":"records-day","route":"day"}]});
        let manifest = Manifest::parse(&wire.to_string()).unwrap();
        assert_eq!(
            manifest.entry_point(EntryPointKind::RecordsDay),
            Some("day")
        );
        let params = BTreeMap::from([
            ("day".into(), RouteParam::Text("2026-12-06".into())),
            ("filter".into(), RouteParam::Text("all".into())),
        ]);
        assert!(
            manifest
                .route(
                    manifest.entry_point(EntryPointKind::RecordsDay).unwrap(),
                    &params
                )
                .is_ok()
        );
        for (pointer, bad) in [
            ("/page_tab", json!("assets")),
            ("/page_tab", Value::Null),
            ("/inputs/records/day_index", json!(false)),
            (
                "/inputs/records/kinds",
                json!(["transaction", "meal", "weight", "garmin"]),
            ),
            ("/routes/0/title_en", json!("  ")),
            ("/routes/0/toolbar", json!(["more", "more"])),
            ("/routes/0/toolbar", json!(["back"])),
            ("/routes/0/params", json!({"day":"day","filter":"boolean"})),
            (
                "/routes/0/params",
                json!({"day":"day","filter":"text","extra":"text"}),
            ),
            ("/entry_points/0/route", json!("unknown")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(Manifest::parse(&changed.to_string()).is_err(), "{pointer}");
        }
        let mut duplicate = wire;
        duplicate["entry_points"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"records-day","route":"day"}));
        assert!(Manifest::parse(&duplicate.to_string()).is_err());
    }

    #[test]
    fn route_declarations_and_values_are_bounded_and_exact() {
        use serde_json::json;
        let source = json!({
            "api":"4","id":"route-test","name":"Routes","version":"1.0.0","slots":["extension-page"],
            "routes":[{"id":"detail","title":"Details","params":{
                "label":"text","count":"integer","active":"boolean","day":"day"
            }},{"id":"empty","title":"Empty","params":{}}]
        });
        let parse = |value: &serde_json::Value| Manifest::parse(&value.to_string());
        let manifest = parse(&source).unwrap();
        let params = |value: serde_json::Value| {
            serde_json::from_value::<BTreeMap<String, RouteParam>>(value).unwrap()
        };
        let valid = json!({"label":"字".repeat(256),"count":9_007_199_254_740_991i64,"active":true,"day":"2026-02-28"});
        let spec = manifest.route("detail", &params(valid.clone())).unwrap();
        assert_eq!(spec.title, "Details");
        assert!(manifest.route("empty", &BTreeMap::new()).is_ok());
        assert!(
            manifest
                .route("foreign:detail", &params(valid.clone()))
                .is_err()
        );
        for (key, bad) in [
            ("label", json!("字".repeat(257))),
            ("label", json!("x\n")),
            ("count", json!(9_007_199_254_740_992i64)),
            ("count", json!("1")),
            ("active", json!(0)),
            ("day", json!("2026-02-29")),
            ("day", json!("2026-2-28")),
        ] {
            let mut value = valid.clone();
            value[key] = bad;
            assert!(manifest.route("detail", &params(value)).is_err());
        }
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove("day");
        assert!(manifest.route("detail", &params(missing)).is_err());
        let mut extra = valid;
        extra["admin"] = json!(true);
        assert!(manifest.route("detail", &params(extra)).is_err());
        assert!(serde_json::from_value::<RouteParam>(json!(1.5)).is_err());
        assert!(serde_json::from_value::<RouteParam>(json!(null)).is_err());
        let mut invalid = source.clone();
        invalid["slots"] = json!(["settings"]);
        assert!(parse(&invalid).is_err());
        invalid = source.clone();
        invalid["routes"][0]["id"] = json!("empty");
        assert!(parse(&invalid).is_err());
        invalid = source.clone();
        invalid["routes"][0]["title"] = json!(" ");
        assert!(parse(&invalid).is_err());
        invalid = source.clone();
        invalid["routes"][0]["id"] = json!("other/detail");
        assert!(parse(&invalid).is_err());
        invalid = source.clone();
        invalid["routes"][0]["params"] = json!(
            (0..9)
                .map(|n| (format!("p{n}"), "text"))
                .collect::<BTreeMap<_, _>>()
        );
        assert!(parse(&invalid).is_err());
        invalid = source;
        invalid["routes"] = json!(
            (0..17)
                .map(|n| json!({"id":format!("page-{n}"),"title":"Page","params":{}}))
                .collect::<Vec<_>>()
        );
        assert!(parse(&invalid).is_err());
    }

    #[test]
    fn parses_a_valid_manifest() {
        let m = Manifest::parse(OK).unwrap();
        assert_eq!(m.slots, vec![Slot::TodayCards]);
        assert_eq!(m.inputs.transactions_days, Some(90));
    }

    #[test]
    fn dependency_declarations_are_exact_bounded_and_acyclic() {
        let parse = |id: &str, provider: &str, days: u16| {
            Manifest::parse(&serde_json::json!({"id":id,"name":"Reader","version":"1.0.0","api":"4","slots":["today-cards"],"dependencies":[{"provider":provider,"record_kinds":["coffee"],"events_days":days}]}).to_string())
        };
        assert!(parse("a", "a", 1).is_err());
        assert!(parse("a", "b", 0).is_err());
        assert!(parse("a", "b", 367).is_err());
        let a = parse("a", "b", 1).unwrap();
        let b = parse("b", "a", 1).unwrap();
        assert!(
            check_dependency_graph([&a]).is_ok(),
            "missing provider is a suspended declaration"
        );
        assert!(check_dependency_graph([&a, &b]).is_err());
        let mut duplicate = a.clone();
        duplicate.dependencies.push(a.dependencies[0].clone());
        assert!(duplicate.check().is_err());
        let mut wildcard = a.clone();
        wildcard.dependencies[0].record_kinds = vec!["*".into()];
        assert!(wildcard.check().is_err());
    }

    #[test]
    fn rejects_other_api_versions_unknown_fields_and_missing_permissions() {
        assert!(matches!(
            Manifest::parse(&OK.replace(r#""api":"4""#, r#""api":"1""#)),
            Err(ManifestError::Incompatible { .. })
        ));
        assert!(Manifest::parse(&OK.replace(r#""slots""#, r#""shell":true,"slots""#)).is_err());
        assert!(Manifest::parse(&OK.replace(r#""read-finance","#, "")).is_err());
        assert!(Manifest::parse(&OK.replace(r#""id":"subs""#, r#""id":"../etc""#)).is_err());
        assert!(
            Manifest::parse(&OK.replace(r#""slots":["today-cards"]"#, r#""slots":[]"#)).is_err()
        );
    }

    #[test]
    fn tracking_page_and_declarative_kinds_require_the_owner_write_grant() {
        let manifest = crate::Package::parse(crate::examples::GENERAL_EVENTS)
            .unwrap()
            .manifest;
        let raw = serde_json::to_string_pretty(&manifest).unwrap();
        assert_eq!(manifest.record_kinds.len(), 3);
        assert_eq!(manifest.slots, [Slot::TodayCards, Slot::ExtensionPage]);
        assert!(Manifest::parse(&raw.replace("\"write-events\",", "")).is_err());
        assert!(
            Manifest::parse(&raw.replace("\"id\": \"headache\"", "\"id\": \"coffee\"")).is_err()
        );
        assert!(manifest.owner_defined_kinds);
        assert!(manifest.permissions.contains(&Permission::ReadHealth));
        assert!(
            Manifest::parse(&raw.replace(
                "\"id\": \"headache\"",
                "\"id\": \"owner-1234567890abcdef12345678\""
            ))
            .is_err()
        );
        let empty = r#"{"id":"tracking","name":"Tracking","version":"1.0.0","api":"4","slots":[],"permissions":["write-events"],"owner_defined_kinds":true}"#;
        assert!(Manifest::parse(empty).is_ok());
        assert!(Manifest::parse(&empty.replace("\"write-events\"", "")).is_err());
    }
}
