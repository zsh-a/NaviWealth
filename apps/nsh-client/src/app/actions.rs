//! App action discovery, inert review plans and links into native workflows.
//! Only a foreground tap may present a task. Resolution also runs on that tap.
pub(crate) mod plan;
use crate::{
    extension_host as extensions,
    features::{assistant::copy, finance::ledger},
    shell::{
        actions,
        nav::{self, Route},
        presentation::{self, Task},
        record_actions,
    },
};
use navi_extensions::{
    AccountAction, HoldingAction, RecordAction, RecordRef, RecordType, TodayAction,
};
use navi_finance::{currency::Currency, holdings::Kind as TradeKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

enum Destination {
    Page(fn() -> Route),
    Tab(nav::Tab),
    Sheet(Task),
    Today(TodayAction),
    Rename,
    Account(Option<AccountAction>),
    Holding(Option<HoldingAction>),
    Record(RecordAction),
    ExtensionPage,
    ExtensionSettings,
    ExtensionRoute,
    IntegrationCredentials,
    TrackerLibrary,
    CreateAccount,
    NewAsset,
    TradeForm(TradeKind),
    TradeDetail,
    Price,
    Rate,
    QuickExpense,
    Day,
    Note,
}

use Destination::*;
type Definition = (&'static str, &'static str, &'static str, Destination);

const CATALOG: &[Definition] = &[
    ("asset.create", "Add asset", "新增资产", NewAsset),
    (
        "account.record",
        "Record or repay",
        "记账或还款",
        Account(Some(AccountAction::Record {})),
    ),
    (
        "holding.alert",
        "Price alert",
        "价格提醒",
        Holding(Some(HoldingAction::Alert {})),
    ),
    (
        "trade.buy",
        "Open buy form",
        "打开买入表单",
        TradeForm(TradeKind::Buy),
    ),
    (
        "trade.sell",
        "Open sell form",
        "打开卖出表单",
        TradeForm(TradeKind::Sell),
    ),
    (
        "trade.dividend",
        "Open dividend form",
        "打开分红表单",
        TradeForm(TradeKind::Dividend),
    ),
    (
        "trade.opening",
        "Open initial position form",
        "打开期初持仓表单",
        TradeForm(TradeKind::Opening),
    ),
    (
        "trade.open",
        "Open trade details",
        "投资交易详情",
        TradeDetail,
    ),
    ("quote.edit", "Open price editor", "编辑价格", Price),
    ("fx.edit", "Open FX editor", "编辑汇率", Rate),
    (
        "capture.review",
        "Review pending capture",
        "核对待确认记录",
        Today(TodayAction::ReviewDraft),
    ),
    (
        "capture.photo",
        "Add a photo",
        "添加照片",
        Today(TodayAction::NewPhoto),
    ),
    (
        "today.spending",
        "Today's spending",
        "今日支出",
        Today(TodayAction::Spending),
    ),
    ("today", "Today", "今天", Tab(nav::Tab::Today)),
    (
        "capture.new",
        "Start a new entry",
        "新建记录",
        Today(TodayAction::NewEntry),
    ),
    (
        "today.records",
        "Today’s records",
        "今日记录",
        Today(TodayAction::DayRecords),
    ),
    (
        "health.latest",
        "Latest body measurement",
        "最近身体测量",
        Today(TodayAction::Body),
    ),
    ("records", "Records", "记录", Today(TodayAction::Records)),
    ("assets", "Assets", "资产", Tab(nav::Tab::Assets)),
    ("review", "Review", "复盘", Today(TodayAction::Review)),
    (
        "tracking",
        "Manage daily trackers",
        "管理日常追踪",
        TrackerLibrary,
    ),
    (
        "account.create",
        "Open new account form",
        "打开新建账户表单",
        CreateAccount,
    ),
    (
        "today.expense",
        "Quick expense today",
        "今天快速记账",
        Today(TodayAction::QuickExpense),
    ),
    ("expense.quick", "Quick expense", "快速记账", QuickExpense),
    (
        "assistant.model",
        "Choose model",
        "切换模型",
        Sheet(Task::ModelPicker),
    ),
    (
        "extension.route",
        "Open extension page",
        "打开扩展功能页",
        ExtensionRoute,
    ),
    (
        "extension.connection",
        "Integration connection",
        "设置扩展连接",
        IntegrationCredentials,
    ),
    ("records.day", "Records for date", "指定日期的记录", Day),
    ("review.note", "Edit daily note", "编辑每日笔记", Note),
    (
        "record.open",
        "View record",
        "查看记录",
        Record(RecordAction::Open),
    ),
    (
        "record.edit",
        "Edit record",
        "编辑记录",
        Record(RecordAction::Edit),
    ),
    (
        "record.delete",
        "Review deletion",
        "确认删除记录",
        Record(RecordAction::Delete),
    ),
    (
        "record.photos",
        "Record photos",
        "记录照片",
        Record(RecordAction::Photos),
    ),
    (
        "draft.review",
        "Review pending draft",
        "核对指定草稿",
        Record(RecordAction::Review),
    ),
    (
        "draft.discard",
        "Confirm draft discard",
        "确认放弃指定草稿",
        Record(RecordAction::Discard),
    ),
    ("account.open", "View account", "查看账户", Account(None)),
    ("account.rename", "Rename account", "重命名账户", Rename),
    (
        "account.edit",
        "Edit or archive account",
        "修改或归档账户",
        Account(Some(AccountAction::EditAccount {})),
    ),
    (
        "account.balance",
        "Check balance",
        "核对账户余额",
        Account(Some(AccountAction::CheckBalance {})),
    ),
    (
        "account.opening",
        "Add opening balance",
        "补录期初余额",
        Account(Some(AccountAction::BackfillOpening {})),
    ),
    ("holding.open", "View holding", "查看持仓", Holding(None)),
    (
        "holding.edit",
        "Edit holding",
        "修改持仓",
        Holding(Some(HoldingAction::EditHolding {})),
    ),
    (
        "holding.bind",
        "Bind listing",
        "绑定行情标的",
        Holding(Some(HoldingAction::BindListing {})),
    ),
    (
        "holding.journal",
        "Investment journal",
        "投资笔记",
        Holding(Some(HoldingAction::Journal {})),
    ),
    (
        "assets.history",
        "Asset history and snapshots",
        "资产历史与快照",
        Page(|| Route::AssetHistory { comparison: None }),
    ),
    (
        "assets.watchlist",
        "Search and watch securities",
        "搜索证券与自选",
        Page(|| Route::SecuritySearch),
    ),
    (
        "assets.fx",
        "Exchange rates",
        "汇率维护",
        Page(|| Route::ExchangeRates),
    ),
    ("budget", "Monthly budget", "月度预算", Sheet(Task::Budget)),
    (
        "import.statement",
        "Import statement",
        "导入账单",
        Today(TodayAction::StatementFile),
    ),
    (
        "import.review",
        "Review payments",
        "核对待处理支付",
        Today(TodayAction::StatementImport),
    ),
    (
        "import.capture",
        "Automatic payment capture",
        "自动记账与支付识别",
        Page(|| Route::AutoCaptureSettings),
    ),
    (
        "import.merchants",
        "Merchant rules",
        "商家分类规则",
        Page(|| Route::PaymentRules { merchants: true }),
    ),
    (
        "import.accounts",
        "Payment account rules",
        "支付账户规则",
        Page(|| Route::PaymentRules { merchants: false }),
    ),
    (
        "health.profile",
        "Body profile and goals",
        "身体资料与健康目标",
        Page(|| Route::BodyProfile),
    ),
    (
        "health.weight",
        "Log weight",
        "记录体重",
        Today(TodayAction::LogWeight),
    ),
    (
        "health.weight_goal",
        "Weight goal",
        "体重目标",
        Sheet(Task::WeightGoal),
    ),
    (
        "health.calories",
        "Calorie goal",
        "热量目标",
        Today(TodayAction::CalorieGoal),
    ),
    (
        "health.favorites",
        "Favorite meals",
        "常用餐食收藏",
        Today(TodayAction::FavoriteMeals),
    ),
    (
        "reminders",
        "Manage reminders",
        "管理提醒",
        Today(TodayAction::Alerts),
    ),
    (
        "assistant.analysis",
        "Local analysis",
        "本地分析",
        Page(|| Route::LocalAnalysis),
    ),
    (
        "assistant.plans",
        "Saved commands",
        "常用指令",
        Page(|| Route::Commands),
    ),
    (
        "assistant.memories",
        "Saved memories",
        "管理记忆",
        Page(|| Route::SavedMemories(None)),
    ),
    (
        "review.goals",
        "My goals",
        "我的目标",
        Page(|| Route::Goals(None)),
    ),
    (
        "review.views",
        "Saved views",
        "已存视图",
        Page(|| Route::SavedViews(None)),
    ),
    (
        "review.insights",
        "Insights",
        "洞察",
        Page(|| Route::Insights),
    ),
    ("settings", "Settings", "设置", Today(TodayAction::Settings)),
    (
        "settings.model",
        "Model settings",
        "模型设置",
        Today(TodayAction::ModelSettings),
    ),
    (
        "settings.search",
        "Web search settings",
        "联网搜索设置",
        Sheet(Task::SearchSettings),
    ),
    (
        "settings.appearance",
        "Appearance",
        "外观主题",
        Page(|| Route::AppearanceSettings),
    ),
    (
        "settings.updates",
        "App updates",
        "应用更新",
        Page(|| Route::UpdateSettings),
    ),
    (
        "settings.diagnostics",
        "Diagnostics",
        "诊断日志",
        Page(|| Route::Diagnostics(None)),
    ),
    (
        "storage",
        "Manage storage",
        "存储管理",
        Page(|| Route::ManageStorage),
    ),
    (
        "storage.photos",
        "Photo library",
        "照片图库",
        Page(|| Route::PhotoLibrary { archived: false }),
    ),
    (
        "storage.archive",
        "Archived photos",
        "已归档照片",
        Page(|| Route::PhotoLibrary { archived: true }),
    ),
    (
        "backup",
        "Backup and restore",
        "备份与恢复",
        Page(|| Route::BackupSettings),
    ),
    (
        "backup.cloud",
        "Cloud backups",
        "云端备份",
        Page(|| Route::BackupCloud),
    ),
    (
        "backup.encryption",
        "Backup encryption",
        "备份加密",
        Page(|| Route::BackupEncryption),
    ),
    (
        "backup.webdav",
        "WebDAV settings",
        "WebDAV 设置",
        Page(|| Route::BackupWebDav),
    ),
    (
        "extensions",
        "Manage extensions",
        "扩展管理与安装",
        Page(|| Route::Extensions),
    ),
    (
        "extension.open",
        "Open extension",
        "打开扩展",
        ExtensionPage,
    ),
    (
        "extension.settings",
        "Extension permissions",
        "扩展权限",
        ExtensionSettings,
    ),
];

impl Destination {
    fn fields(&self) -> &'static str {
        match self {
            Rename => "id = accounts.account, new_name = display name only",
            Account(_) => "id = accounts.account",
            Holding(_) | TradeForm(_) => "id = holdings.security",
            TradeDetail => "id = trades.id",
            Price => "id = holdings.security, day (YYYY-MM-DD)",
            Rate => "id = USD or HKD, day (YYYY-MM-DD)",
            ExtensionRoute => {
                "id = enabled extension id, route and params exactly as declared by inspect_extensions"
            }
            IntegrationCredentials | ExtensionSettings | ExtensionPage => {
                "id = installed extension id"
            }
            Record(RecordAction::Review | RecordAction::Discard) => {
                "kind = draft, id = pending_record_drafts.capture_id, day = created_day"
            }
            Record(_) => "kind, id, day (YYYY-MM-DD; weight/garmin id = day)",
            Day | Note | QuickExpense => "day (YYYY-MM-DD)",
            _ => "",
        }
    }
}

pub(crate) fn routes(args: &Value, offset: usize) -> Result<Value, String> {
    let query = keyword(args)?;
    let mut installed = extensions::installed();
    installed.sort_by(|a, b| a.manifest().id.cmp(&b.manifest().id));
    let mut matches = Vec::new();
    for ext in installed {
        let m = ext.manifest();
        if nav::ready_extension(&m.id).is_err() {
            continue;
        }
        for route in &m.routes {
            let item = json!({"name":"extension.route","mode":"open","id":m.id,"extension":m.name,
                "route":route.id,"title":route.title,"title_en":route.title_en,"params":route.params});
            let keywords = item.to_string().to_lowercase();
            if query.split_whitespace().all(|term| keywords.contains(term)) {
                matches.push(item);
            }
        }
    }
    let count = matches.len();
    let routes = matches
        .into_iter()
        .skip(offset)
        .take(16)
        .collect::<Vec<_>>();
    let next = offset + routes.len();
    Ok(json!({"routes":routes,"next_offset":(next<count).then_some(next)}))
}

fn keyword(args: &Value) -> Result<String, String> {
    Ok(args
        .get("query")
        .map_or(Ok(""), |q| q.as_str().ok_or("invalid_query"))?
        .trim()
        .to_lowercase())
}

pub(crate) fn find(args: &Value) -> Result<Value, String> {
    let query = keyword(args)?;
    let mut matches = Vec::new();
    let mut others = Vec::new();
    for item in plan::definitions() {
        let keywords = item.to_string().to_lowercase();
        if query.split_whitespace().all(|term| keywords.contains(term)) {
            matches.push(item);
        } else {
            others.push(item);
        }
    }
    for (name, en, zh, target) in CATALOG {
        let item = json!({"name":name,"mode":"open","label":format!("{en} / {zh}"),"fields":target.fields()});
        let keywords = format!("{name} {en} {zh}").to_lowercase();
        if *name == "account.rename" && matches!(query.as_str(), "改名" | "账户改名" | "账号改名")
        {
            // Keep the established first result for the unqualified shortcut.
            matches.insert(0, item);
        } else if query.split_whitespace().all(|term| keywords.contains(term)) {
            matches.push(item);
        } else {
            others.push(item);
        }
    }
    Ok(Value::Array(if matches.is_empty() {
        others
    } else {
        matches
    }))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shortcut {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    new_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    route: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    params: BTreeMap<String, navi_extensions::RouteParam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<RecordType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    day: Option<String>,
}

pub(crate) fn valid(items: &[Shortcut]) -> bool {
    (1..=6).contains(&items.len())
        && items
            .iter()
            .enumerate()
            .all(|(i, item)| !items[..i].contains(item) && item.resolve().is_ok())
}

pub(crate) enum Prepared {
    Review(plan::Edit),
    Open(Vec<Shortcut>),
}

pub(crate) fn prepare(args: &Value) -> Result<Prepared, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Batch {
        actions: Vec<Value>,
    }
    let Batch { actions } = serde_json::from_value(args.clone()).map_err(|_| "invalid_actions")?;
    if !(1..=plan::MAX_EDITS).contains(&actions.len()) {
        return Err("invalid_actions".into());
    }
    let (requests, links): (Vec<_>, Vec<_>) = actions
        .into_iter()
        .partition(|item| item.get("args").is_some());
    let items: Vec<Shortcut> =
        serde_json::from_value(Value::Array(links)).map_err(|_| "invalid_actions")?;
    if !items.is_empty() && !valid(&items) {
        return Err("Use distinct names and exact fields from find_actions".into());
    }
    for item in &items {
        item.check_live()?;
    }
    if requests.is_empty() {
        Ok(Prepared::Open(items))
    } else {
        plan::actions(&requests, items).map(Prepared::Review)
    }
}

impl Shortcut {
    fn resolve(&self) -> Result<&'static Definition, String> {
        let def = CATALOG
            .iter()
            .find(|d| d.0 == self.name)
            .ok_or("unknown_action")?;
        if self.new_name.is_some() != matches!(def.3, Rename) {
            return Err("invalid_action_fields".into());
        }
        if matches!(def.3, ExtensionRoute) {
            let invalid_param = |(key, value): (&String, &navi_extensions::RouteParam)| {
                key.len() > 128
                    || key.chars().any(char::is_control)
                    || matches!(value, navi_extensions::RouteParam::Text(s)
                        if s.chars().count() > 256 || s.chars().any(char::is_control))
            };
            if self
                .route
                .as_ref()
                .is_none_or(|v| v.is_empty() || v.len() > 128 || v.chars().any(char::is_control))
                || self.params.len() > 8
                || self.params.iter().any(invalid_param)
            {
                return Err("invalid_extension_route".into());
            }
        } else if self.route.is_some() || !self.params.is_empty() {
            return Err("invalid_action_fields".into());
        }
        let fields = (self.id.is_some(), self.kind.is_some(), self.day.is_some());
        if self.id.as_ref().is_some_and(|v| {
            v.trim().is_empty() || v.len() > 512 || v.chars().any(char::is_control)
        }) {
            return Err("invalid_id".into());
        }
        match (&def.3, fields) {
            (Record(action), (true, true, true)) => {
                let record = self.record()?;
                record.check()?;
                if !record.kind.allows_action(*action) {
                    return Err("invalid_record_action".into());
                }
            }
            (Day | Note | QuickExpense, (false, false, true)) => {
                self.date()?;
            }
            (Price | Rate, (true, false, true)) => {
                self.date()?;
                if matches!(def.3, Rate) {
                    self.currency()?;
                }
            }
            (Rename, (true, false, false)) => {
                use navi_finance::account::Account;
                let old = Account::parse(self.id.as_deref().ok_or("missing_id")?)
                    .map_err(|_| "invalid_account")?;
                let new = Account::new_in(
                    old.kind(),
                    self.new_name.as_deref().ok_or("missing_name")?,
                    old.currency(),
                )
                .map_err(|_| "invalid_account")?;
                if old == new || !new.is_cash() {
                    return Err("invalid_account".into());
                }
            }
            (
                Account(_)
                | TradeForm(_)
                | TradeDetail
                | Holding(_)
                | ExtensionSettings
                | ExtensionPage
                | ExtensionRoute
                | IntegrationCredentials,
                (true, false, false),
            ) => (),
            (
                Page(_) | Sheet(_) | Today(_) | Tab(_) | TrackerLibrary | NewAsset | CreateAccount,
                (false, false, false),
            ) => (),
            _ => return Err("invalid_action_fields".into()),
        }
        Ok(def)
    }

    fn currency(&self) -> Result<Currency, String> {
        self.id
            .as_deref()
            .and_then(Currency::parse)
            .filter(|c| *c != Currency::CNY)
            .ok_or_else(|| "invalid_currency".into())
    }
    fn trade_security(&self) -> Result<String, String> {
        ledger::holdings_snapshot()
            .trades
            .iter()
            .find(|trade| Some(&trade.id) == self.id.as_ref())
            .map(|trade| trade.security.clone())
            .ok_or_else(|| copy("Trade not found.", "交易不存在。"))
    }

    fn date(&self) -> Result<navi_health::meal::Day, String> {
        self.day
            .as_deref()
            .ok_or("missing_day")?
            .parse()
            .map_err(|_| "invalid_day".into())
    }

    fn record(&self) -> Result<RecordRef, String> {
        Ok(RecordRef {
            kind: self.kind.ok_or("missing_kind")?,
            id: self.id.clone().ok_or("missing_id")?,
            day: self.day.clone().ok_or("missing_day")?,
        })
    }

    fn check_live(&self) -> Result<&'static Destination, String> {
        let target = &self.resolve()?.3;
        let id = self.id.as_deref().unwrap_or_default();
        let available = match target {
            Rename | Account(_) => ledger::accounts_snapshot()
                .iter()
                .any(|a| a.is_cash() && a.as_str() == id),
            TradeDetail => self.trade_security().is_ok(),
            Price | TradeForm(_) | Holding(_) => ledger::holdings_snapshot()
                .securities
                .iter()
                .any(|s| s.id == id),
            ExtensionSettings => extensions::get(id).is_some(),
            ExtensionPage => nav::ready_extension(id).is_ok(),
            ExtensionRoute => nav::extension_feature_available(
                id,
                self.route.as_deref().ok_or("missing_route")?,
                &self.params,
            ),
            IntegrationCredentials => extensions::capabilities::integrations::owner(id).is_ok(),
            Record(action) => record_actions::available(&self.record()?).contains(action),
            _ => true,
        };
        available.then_some(target).ok_or_else(|| {
            copy(
                "This action is unavailable for this item.",
                "此项目不支持该操作或已不存在。",
            )
        })
    }

    pub(crate) fn label(&self) -> String {
        let Ok((_, en, zh, _)) = self.resolve() else {
            return copy("Unavailable", "不可用");
        };
        let title = copy(en, zh);
        if let (Some(id), Some(route)) = (&self.id, &self.route) {
            let mut label = format!("{title} · {id} / {route}");
            for (key, value) in &self.params {
                use navi_extensions::RouteParam;
                let display = match value {
                    RouteParam::Text(v) => v.clone(),
                    RouteParam::Integer(v) => v.to_string(),
                    RouteParam::Boolean(v) => v.to_string(),
                };
                label.push_str(&format!("\n{key}: {display}"));
            }
            return label;
        }
        if let (Some(id), Some(name)) = (&self.id, &self.new_name) {
            format!("{title} · {id} → {name}")
        } else if let Some(day) = &self.day {
            if self.kind.is_none()
                && let Some(id) = &self.id
            {
                format!("{title} · {day} · {id}")
            } else if let Ok(record) = self.record()
                && let Some(name) = record_actions::title(&record)
            {
                format!("{title} · {day} · {name}")
            } else {
                format!("{title} · {day}")
            }
        } else if let Some(id) = &self.id {
            format!("{title} · {id}")
        } else {
            title
        }
    }

    pub(crate) fn open(&self) -> Result<(), String> {
        if record_actions::overlay_open() {
            return Err(copy("Close the current panel first.", "请先关闭当前面板。"));
        }
        let id = self.id.as_deref().unwrap_or_default();
        match self.check_live()? {
            Page(route) => nav::push(route()),
            Sheet(task) => presentation::present(task.clone()),
            Today(action) => actions::today_action(*action)?,
            Tab(tab) => {
                nav::truncate(0);
                nav::select(*tab);
            }
            Rename => presentation::present(Task::Account {
                id: id.into(),
                task: nav::AccountTask::EditAccount {
                    proposed_name: self.new_name.clone(),
                },
            }),
            Account(None) => nav::push(Route::Account(id.into())),
            Account(Some(action)) => extensions::account_action(id, action)?,
            Holding(None) => nav::push(Route::Holding(id.into())),
            Holding(Some(action)) => extensions::holding_action(id, action)?,
            TrackerLibrary => crate::features::extensions::ui::extension_surfaces::open_library(),
            NewAsset => actions::Open::NewAsset.present(),
            TradeForm(kind) => actions::Open::Trade(id.into(), *kind).present(),
            TradeDetail => presentation::present(Task::Holding {
                id: self.trade_security()?,
                task: nav::HoldingTask::OpenTrade { trade: id.into() },
            }),
            Price => presentation::present(Task::Holding {
                id: id.into(),
                task: nav::HoldingTask::UpdatePrice { day: self.date()? },
            }),
            Rate => presentation::present(Task::FxRate {
                currency: self.currency()?,
                day: self.date()?,
                range: None,
            }),
            CreateAccount => actions::Open::NewAccount.present(),
            QuickExpense => presentation::present(Task::QuickExpense(self.date()?)),
            IntegrationCredentials => nav::push(Route::IntegrationCredentials(
                extensions::capabilities::integrations::owner(id)?,
            )),
            ExtensionRoute => nav::open_extension_page(
                id,
                self.route.as_deref().ok_or("missing_route")?,
                &self.params,
            )?,
            ExtensionSettings => nav::push(Route::ExtensionDetail(id.into())),
            ExtensionPage => nav::open_extension_root(id)?,
            Day => nav::open_records_day(self.date()?, nav::RecordFocus::All),
            Note => nav::push(Route::ReviewNoteDay(self.date()?)),
            Record(action) => record_actions::perform(&self.record()?, *action)?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The exhaustive match makes a new SDK action a compile-time decision.
    // The test also catches a link silently removed from the live catalog.
    #[test]
    fn native_record_and_today_actions_have_agent_links() {
        macro_rules! covered {
            ($kind:ident,$target:ident,$($case:ident),+)=>{{
                let all=[$($kind::$case),+];
                for action in all{
                    match action { $($kind::$case=>(),)+ }
                    assert!(CATALOG.iter().any(|def| matches!(&def.3,$target(v) if *v==action)),
                        "Missing Agent link for {action:?}");
                }
            }}
        }
        covered!(
            RecordAction,
            Record,
            Open,
            Photos,
            Edit,
            Delete,
            Review,
            Discard
        );
        covered!(
            TodayAction,
            Today,
            QuickExpense,
            NewEntry,
            ReviewDraft,
            Records,
            DayRecords,
            Spending,
            StatementImport,
            StatementFile,
            Alerts,
            ModelSettings,
            CalorieGoal,
            Body,
            LogWeight,
            FavoriteMeals,
            Review,
            Settings,
            NewPhoto
        );
    }

    #[test]
    fn catalog_names_are_unique_and_links_cannot_embed_commands() {
        for (i, (name, _, _, _)) in CATALOG.iter().enumerate() {
            assert!(!CATALOG[..i].iter().any(|d| d.0 == *name));
        }
        let mut names = CATALOG
            .iter()
            .map(|d| d.0.to_owned())
            .collect::<std::collections::HashSet<_>>();
        for item in plan::definitions() {
            assert!(names.insert(item["name"].as_str().unwrap().to_owned()));
        }
        let catalog = find(&json!({})).unwrap();
        assert_eq!(catalog.as_array().unwrap().len(), names.len());
        assert!(catalog.to_string().len() <= navi_assistant::MAX_TOOL_RESULT_BYTES);
        for action in [
            json!({"name":"trade.open","id":"entry"}),
            json!({"name":"quote.edit","id":"abc","day":"2026-12-22"}),
            json!({"name":"fx.edit","id":"USD","day":"2026-12-22"}),
        ] {
            serde_json::from_value::<Shortcut>(action)
                .unwrap()
                .resolve()
                .unwrap();
        }
        assert!(plan::read_settings(&json!({"keys":["api_key"]})).is_err());
        let found = find(&json!({"query":"改名"})).unwrap();
        assert_eq!(found[0]["name"], "account.rename");
        assert_eq!(found[1]["name"], "favorite.rename");
        let favorites = find(&json!({"query":"常用餐改名"})).unwrap();
        assert_eq!(favorites.as_array().unwrap().len(), 1);
        assert_eq!(favorites[0]["name"], "favorite.rename");
        for bad in [
            json!({"name":"trade.open","id":"entry","day":"2026-12-22"}),
            json!({"name":"quote.edit","id":"abc"}),
            json!({"name":"fx.edit","id":"CNY","day":"2026-12-22"}),
            json!({"name":"settings.set","args":{"key":"appearance","value":"dark"},"approved":true}),
            json!({"name":"record.update","args":{"kind":"setting","key":"appearance","value":"dark"}}),
            json!({"name":"settings.set","args":{"key":"api_key","value":"example"}}),
            json!({"name":"settings.set","args":{"kind":"delete","id":"coffee"}}),
            json!({"name":"install_extension"}),
            json!({"name":"backup","id":"file"}),
            json!({"name":"account.rename","id":"资产:Cash"}),
            json!({"name":"record.delete","id":"a","kind":"transaction"}),
            json!({"name":"settings","approved":true}),
        ] {
            assert!(prepare(&json!({"actions":[bad]})).is_err());
        }
    }
}
