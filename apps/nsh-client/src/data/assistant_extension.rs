//! AI authoring uses the same checked package review as a picked .nwx file.
//! The model can create an inert proposal or inspect package code, never grant,
//! install, enable, update or execute it on live data.

use navi_assistant::ToolSpec;
use navi_extensions::Package;
use serde_json::{Value, json};

use super::extensions;
use crate::domain::extension_proposal::ExtensionDraft;

pub(super) const AUTHORING_GUIDE: &str = "\nExtension authoring: when asked to build or revise an app extension, use inspect_extensions for installed IDs/versions or for a pending proposal in this conversation, and propose_extension for one complete .nwx package. To revise a pending extension card, use its proposal_id with both tools; the local context editing_extension names an owner-selected card and cannot be replaced by another target. This replaces only that card after a successful sample check. Keep the package ID. Revisions to an installed version need a distinct version. Do not execute on real data, request credentials, or claim installation. Installation/update and permissions are a separate explicit app review. Use only the declared capabilities needed for this task. Never put the owner's records, secrets or memories into package code or sample data.\n";

pub(super) fn specs() -> [ToolSpec; 2] {
    [
        ToolSpec {
            name: "inspect_extensions".into(),
            description: "List installed extensions, inspect one installed extension by id, or inspect a pending extension in this conversation by proposal_id (mutually exclusive). Returns manifest and code for revision, never private storage, event records, sample contents or credentials.".into(),
            parameters: json!({"type":"object","properties":{"id":{"type":"string","maxLength":40},"proposal_id":{"type":"string","maxLength":200}},"additionalProperties":false}),
        },
        ToolSpec {
            name: "propose_extension".into(),
            description: concat!(
                "Prepare one sample-checked extension package for explicit owner review. Optional proposal_id revises a pending extension in this conversation with the same package ID; never installs it. package_json is a UTF-8 JSON .nwx object {manifest,script,samples,import_samples?,hook_samples?,enrichment_samples?,tool_samples?}. Manifest fields: id (lowercase a-z, digits and hyphens), name, version, api:\"2\", slots, permissions; optional inputs, record_kinds, owner_defined_kinds, importer, dependencies, event_review, import_committed, statement_enricher, tools, page_tab, routes, draft_kinds. Record kinds have id,name,value,pinned; value is {type:\"occurrence\"}, {type:\"quantity\",unit,step}, {type:\"scale\"}, or {type:\"duration\",step_minutes}. Declare write-events for kinds. Record-only: slots:[], script:\"\", no samples. The host renders quick logs and Review. ",
                "Every executable script defines exactly one host handler: function handle(request). For {type:\"view\",slot,api}, slot is today-cards|today-suggestions|review-sections|account-details|holding-details|record-details|settings|extension-page. Dispatch by request.type and request.slot inside the handler; named slot entry functions are not recognized. Return {views:[{slot:<current declared slot>,view:{type:\"card\",title,children:[...]}}],facts:[],storage:...}; never return views for a different slot. Today suggestions may return suggestions:[{key,title,subtitle}], host owns dismissal. View types: card, stack, metric (value,caption), list (items with title,sub,value), text, bars, progress, dots-head, dots. Charts: {type:\"sparkline\",label,unit?,points:[{day,value:number|null}]}, {type:\"calendar-heatmap\",label,unit?,start,values:[number|null],max}, {type:\"sankey\",label,unit,columns:[[{key,label,value:integer}]],links:[{from,to,value:integer}]}; Sankey uses exact conserved totals across adjacent columns only. Settings/page only: {type:\"control\",control:{key,label,value,spec,binding?}}. Each key unique (ASCII letters/digits/-/_, <=40), value primitive; spec {type:\"stepper\",min,max,step,unit?} with bounded integers, {type:\"chips\",options:[{value,label}]} (1–8), {type:\"toggle\"}, {type:\"date\",min,max} (YYYY-MM-DD 1900–2100), or {type:\"text\",max_chars,allow_empty?} (<=160). Owner control edits only its declared binding: storage (default, persisted preference, read api.storage.get(key)) or state (transient current page, read api.state[key]); use a bounded default only if missing; no callbacks. Sample previews read-only. ",
                "api.today, api.scope, api.can, api.query.transactions(), api.query.events(), api.storage.get(key) are bounded. Declare inputs.transactions_days (1..366) + read-finance to receive dated CNY transactions {day,payee,minor,account?,id?}; account/record scopes filter to the single current object. inputs.events_days reads only own events. For another provider declare dependencies:[{provider,record_kinds:[exact IDs],events_days:1..366,facts:[exact IDs]}]; events_days required with records, 1 means today inclusive. Owner explicitly grants each pair (default off); dependent slots disappear if unavailable. api.query.sharedEvents(provider,kind_id), sharedKind(provider,kind_id), sharedFacts(provider) return only declared data. Each sample includes shared:[{provider,version,facts:[Fact],records:[{kind:RecordKind,events:[EventInput]}]}], matching declarations. No private storage from another provider. Review uses selected dates. holding-details may declare read-holdings and call api.query.holding() for only the selected position: id/name/currency/quote_day plus quantity_scaled and price_scaled (millionths) and cost_minor/value_minor (native minor units), all exact numeric strings; value_minor, price_scaled and quote_day may be null when no quote is available. Include a matching holding sample. Published slot facts require publish-facts and only Today/Review slots; fact shape {id,label,value,unit:\"count\"|\"cny_minor\"|\"milligrams\"|\"milligrams_per_cup\"}. read-health is only for host-computed sleep observations, not a generic script query. A declared event_review:{kind_id,same_day_kinds:[own IDs],sleep_days?:1..30} requires model-calls (and read-health if sleep included). The owner sees the exact selected event, own companion-kind totals before that event and measured sleep facts, confirms one configured model request, with no JS model or provider response access. No DOM/network/filesystem or ambient host callbacks. ",
                "API 2 interaction: declare {type:\"button\",label,action,payload?} (unique lowercase alphanumeric-hyphen ID, max 40; optional JSON payload <=1024 bytes) in Today cards, Review, Settings or page views. The same handler is invoked with api.event:null on render, {type:\"action\",id,payload?} on a current owner tap (payload from the accepted button), or {type:\"query-result\",id,query,value} for an effect reply. Output may request one effect: {type:\"query\",id,query:{type:\"spending\",from,to}} with read-finance and declared transaction days (inclusive bounded civil dates, Review intersection). The host returns complete CNY spending total and bounded category detail {currency,from,to,total_minor,category_count,categories:[{name,minor}]} (up to 64 largest categories; category_count counts all categories), exact signed integer strings. Or query:{type:\"portfolio\",accounts:{offset,limit},holdings:{offset,limit}} with read-portfolio (default-off) for the CURRENT day, not historical Review scope. Each page request uses nonnegative u32 offset and limit 1..16; reply {day,currency,net_minor,assets_minor,debt_minor,missing_currencies,accounts,holdings,archived_account_count,closed_holding_count}; accounts and holdings each have {offset,limit,total,items}. Totals cover all assets, never just the page; page items are in stable identity order. Account row {id,name,currency,balance_minor,kind,archived,checked_day,fx_day,fx_source}; null balance means no recorded balance or check, not zero. Account kind asset/liability, liability balance positive debt, negative credit. Holding row {id,name,currency,quantity_scaled,cost_minor,value_minor,quote_day,price_scaled,quote_source,basis,fx_day,fx_source}. Exact money/quantity/price strings; quote/cost basis, nullable dated source fields. Missing currency totals excluded, explicitly disclose incompleteness. Or query:{type:\"portfolio-history\",from,to} with independent default-off read-portfolio-history and inputs.portfolio_history_days (1..366). Inclusive date window at most 90 days, intersect Review dates; reply {from,to,currency,basis:\"estimated\",points:[{day,net_minor,missing_currencies,status}]} contiguous dates, complete with exact string amount or missing-fx/unavailable with null, never fill gaps with zeros. Estimates are not immutable recorded snapshots. Or query:{type:\"health\",from,to} with read-health-series and declared inputs.health; request only dates within the granted inclusive civil-date window, intersect historical Review dates. The reply is {from,to,series:HealthInput} for only declared categories. Or query:{type:\"records\",from,to,kinds:[...],search?,page:{offset,limit}} with independent default-off read-records and inputs.records:{days:1..3660,kinds:[\"transaction\"|\"meal\"|\"weight\"|\"garmin\"|\"event\"|\"draft\"]}. Inclusive at most 366 days per request, within grant/Review window, kinds subset of declaration, search <=120 characters, page limit 1..16. Reply {from,to,kinds,page:{offset,limit,total,items:[RecordRow]}} sorted newest day/time then kind/id. RecordRow {record:{kind,id,day},time,title,summary,actions}; time civil HH:MM:SS or null, summary tagged type matching kind. Transactions {type,postings:[{account,currency,minor}],posting_count,source} first 8 own postings of complete count, signed exact integer strings; meal {type,slot,kcal,food_count,source}; weight {type,kg}; Garmin {type,summary:GarminDayInput}; event {type,owner,kind:RecordKind,value:EventValue}; draft {type,status,record_count} only metadata, no text/images/transcript. Source {kind,detail,version} optional values null, source kind manual|statement|recognition|extension|balance-check|investment|unknown. Event category explicitly grants visible event timeline records (including other extensions), never private storage or published fact pair bypass. Query:{type:\"record\",record:{kind,id,day}} returns exact RecordRow in authorized date window; weight/Garmin id is its day. Continue on the matching query-result event with query='spending'|'portfolio'|'portfolio-history'|'health'|'records'|'record'|'private-rows'|'service-call'. For extension-owned typed data, manifest.private_data:{version:1,tables:[{name,fields:[{name,type:\"text\"|\"integer\"|\"boolean\"|\"day\"|\"decimal\",optional?}],indexes:[{name,fields:[fieldNames]}]}],migrations?:[{from:<prior schema version>,steps:[{type:\"rename-table\",from,to}|{type:\"rename-field\",table,from,to}|{type:\"add-field\",table,field,value}]}]}. No additional permission; only the current package namespace is accessible. Rows {id,values:{field:value}} are schema-validated; text <=256 chars, safe integers, civil day, exact decimal strings, absent/null only for optional fields. Query:{type:\"private-rows\",table,index:<declared index name or null>,equals:{<prefix fields>:value},page:{offset,limit},descending:boolean}; returns {table,index,equals,descending,page:{offset,limit,total,items:[PrivateRow]}}. Use index:null and equals:{} for identity order. Command:{type:\"private-transaction\",operations:[{type:\"insert\"|\"update\",table,row}|{type:\"delete\",table,id}]} only from direct current owner tap, 1..32 ops, full-row updates; no upsert, all or nothing. Host refreshes views after commit. Private namespace quota 2048 rows and 1 MiB; row 3 KiB. Private tables are not core business records. Migration must preserve data; incompatible schema downgrade rejected. Each invocation supports at most four query requests. Commands require a direct owner button action, effect {type:\"command\",command:{type:\"propose-records\",records:[...]}} with propose-records permission (default-off) and manifest.draft_kinds listing only permitted money|meal|weight|trade|balance|price|note|account|budget. One to ten records; each record uses the ordinary propose_record structured payload: {kind,day,<the relevant payload>}. Examples {kind:\"weight\",day,weight_kg:65.5}, {kind:\"note\",day,note:\"text\"}, {kind:\"budget\",day,budget:{monthly:\"3000.00\"}} (monthly positive decimal CNY major units <=100000000, or null to clear). Other record payloads follow the propose_record tool schema; use exact decimal strings for money and trade quantities/prices, known account/security identities, valid meal nutrients and slot (no source image; null or omitted). The host creates ordinary editable confirmation drafts without a model request or business write. With read-portfolio, command:{type:\"open-account\"|\"open-holding\",id} opens the exact current native object after host validation; attach its ID as a button payload. With read-portfolio, command:{type:\"open-asset-tool\",tool:\"statement-import\"|\"archived-accounts\"|\"closed-holdings\"|\"prices-and-rates\"|\"asset-history\"|\"asset-snapshots\"} opens an existing native workflow on owner tap, never runs a write. With read-records command:{type:\"record-action\",record:{kind,id,day},action:\"open\"|\"edit\"|\"delete\"|\"review\"} only from accepted owner button, choose one of the row actions. Native verifies current record identity and date, opens read/edit/confirmation/ordinary draft review; no script may commit a mutation. Commands cannot co-return storage or state. Settings and extension-page views receive api.state (plain object, initially empty); return state:{...api.state,key:value} to replace transient state (max 16 KiB), staged across query replies and accepted only on a successful terminal view. State belongs to the mount, never backup or storage; reset on disposal, scope or revision change. Declare routes:[{id,title,params:{key:\"text\"|\"integer\"|\"boolean\"|\"day\"}}] (max 16 routes, 8 parameters, exact keys; text <=256 characters, safe integers, civil dates). Owner button command:{type:\"open-page\",route,params:{...}} opens a declared same-package page only; handler receives scope:{type:\"feature\",route,params}. Native Back returns to origin; no independent stack. Declare page_tab:\"today\"|\"records\"|\"assets\"|\"review\" with extension-page slot to offer a selectable primary tab implementation. The page handler may receive scope {type:\"tab\",tab:<declared tab>}; selection is an explicit owner action. Include render and interaction sample contracts; each sample can include event (the same tagged action or query-result) with a literal expected effect or view. Never treat a sample or script-proposed action as user confirmation. ",
                "For date-bounded daily health series, request read-health-series (explicit default-off) and inputs.health:{days:1..366,series:[\"nutrition\"|\"weight\"|\"body\"|\"garmin\"]}. api.query.health() returns exactly the declared optional arrays: nutrition:{day,meals,kcal,protein_g,carbs_g,fat_g}, weight:{day,kg}, body:{day,body_fat_percent,muscle_percent,water_percent}, garmin:{day,sleep_seconds?,sleep_score?,resting_hr?,hrv_ms?,body_battery_high?,steps?,stress_avg?,burned_kcal?}. 1 means today, Review intersects its selected dates; no data filled with zeros, no health series in object details. For selected health records, request read-health-records (explicit default-off) and inputs.health_records:{days:1..366,kinds:[\"meal\"|\"body\"|\"garmin\"]} plus record-details slot. api.query.record() returns a tagged selected record: {type:meal,id,day,logged_at_ms,slot,title?,foods:[{name,grams,kcal,protein_g,carbs_g,fat_g}]}, {type:body,day,kg,logged_at_ms,composition?:BodyDay}, {type:garmin,summary:GarminDayInput}, or {type:event,id,owner,day,at_ms,kind:RecordKind,value:EventValue} only for a declared own event or exactly granted pair. No photos, credentials, raw provider data or unrelated record history. Scope types meal{id}, body{day}, garmin{day}, event{owner,id}; identifying fields absent when ungranted. Use try/catch or api.can for unavailable inputs. Include synthetic health/record samples matching every declared category. ",
                "For each scripted slot include a sample {slot,inputs:{today,scope,storage,state?,...declared synthetic inputs},expected:{views,facts,suggestions,storage,state?}}; scope is {type:\"today\"}, {type:\"review\",from,to}, {type:\"account\"|\"record\"|\"holding\",id}, {type:\"settings\"}, or {type:\"page\"}, or {type:\"tab\",tab:<declared page_tab>}, or {type:\"feature\",route,params}; meal/body/garmin/event as above. Only supply fields actually produced. Host checks exact typed results. ",
                "Optional read-only assistant tools: declare tools:[{id,label,description}] with assistant-tools permission (explicitly off until granted). id is lowercase letters, digits and hyphens, max 19 characters; label <=40, description <=240. Handle {type:\"assistant-tool\",id,api} using only ordinary Today grant-filtered inputs and own storage. Return {text,facts:[{id,label,value,unit}]} with text <=500 and <=8 unique exact-integer facts; no views, storage writes, proposal or callback. Each tool requires synthetic tool_samples:[{tool_id,inputs,expected}] with inputs.scope:{type:\"today\"}. The host checks exact sample results. ",
                "Statement importers declare importer:{extensions:[\"csv\"|\"txt\"]} and import-file. Handle {type:\"statement-import\",file:{name,text}}; only the picked file is supplied. Return {rows:[{line,date,kind,amount_minor,currency,payee?,item?,payment_method?,reference?,category_hint?}],issues:[{line,code}],candidate_count}. Date YYYY-MM-DD or YYYY-MM-DDTHH:MM:SS, currency CNY|HKD|USD, amount_minor canonical signed nonzero integer STRING (negative expense/transfer-out; positive income/refund/transfer-in), kinds expense|income|refund|transfer-in|transfer-out|needs-direction, issues invalid-date|ignored-status|unsupported-direction|invalid-amount|zero-amount|malformed-row. Every candidate has one unique physical line, rows+issues=candidate_count. import_samples:[{file:{name,text},expected:<report>}] is required. No parser may write the ledger or receive another input. ",
                "Import-committed hook: import_committed:true requires import-hook, read-finance and inputs.transactions_days. Handle {type:\"import-committed\",input:{today,receipt_id,rows:[Txn],transactions:[Txn],storage}}; receipt_id is 32 lowercase hex, rows are newly committed nonzero CNY entries with unique id and account, transactions is the granted preceding baseline. Returns {suggestions:[{key,title,subtitle,patch:[{key,expected,value}]}]} (max 12 suggestions, eight unique own storage keys per patch). expected is the exact previous scalar, null or absent means missing key; value is boolean, safe integer or text <=1024. No writes before owner Update; no ledger mutation. hook_samples:[{input,expected}] requires one to four synthetic exact results. Statement enricher: statement_enricher:true plus enrich-statement. Handle {type:\"statement-enrichment\",input:{row:ImportRow}} (only the owner-selected row), returns {suggestions:[{payee?,category_hint?,reason}]} (max 3, at least one suggested field). Owner explicitly applies a suggestion; no amount, direction, identity or ledger changes. enrichment_samples:[{input,expected}] requires one to four synthetic exact results. ",
                "Foreground subscriptions: declare subscriptions:[\"app-foreground\"|\"page-opened\"|\"record-confirmed\"|\"import-committed\"|\"holding-updated\"|\"period-closed\"] and observe-events permission (off until granted). Handle {type:\"foreground-event\",event:{id,day,payload}} with id 32 lowercase hex, day occurrence civil day; payload tagged type as declared: app-foreground no fields, page-opened {page:today|records|assets|review|extension|settings|assistant|detail}, record-confirmed {kinds:[transaction|meal|weight|event|trade|balance|price|note|account|budget],count}, import-committed {count}, holding-updated {action:add|edit|delete}, period-closed {period:week|month,from,to} exact previous calendar period. Metadata only, no api, record contents or query access. Return {suggestions:[{key,title,subtitle,operations?:PrivateOperation[]}]} up to four inert suggestions; private operations require declared schema and explicit native review. No direct writes, no background scheduling, no replay on restart/restore. Required event_samples:[{event,expected}] covers every declared event, max 12 synthetic samples. ",
                "Service composition: provider declares services:[{id,version:exact semver,label,input:[{name,type,optional?}],output:[...],source?}] with publish-services (default-off). Scalar types text|integer|boolean|day|decimal as private fields. source optional {table,index:null or name,bind:{tableField:inputField},fields:[projected columns],limit:1..16,descending:boolean,day_field?:name}; use declared own private schema, equality index prefix, matching field types, dated table requires date field bound to required day input. Handler {type:\"service\",id,version,input,source} where source null or {total,items:[projected field maps]} (no ids or unprojected fields), return EXACT output object, no api/storage/effects. service_samples:[{id,version,input,source,expected}] for each service. Reader dependency includes provider and services:[the exact full ServiceSpec], separately owner-granted pair; provider grant and exact contract required. Query:{type:\"service-call\",provider,service,version,input} returns {provider,service,version,input,value:<typed output object>}; same query-result continuation. Date inputs constrained to selected Review interval; no nested service calls, no ambient provider data access. ",
                "Model tasks: model-tasks is a separate default-off grant. Declare model_tasks:[{id,label,instructions,input:[{name,type,optional?,max_chars?}],output:[...],max_output_tokens}] (1..4 tasks; input/output at most 16 exact scalar fields each, text default 256 and max 2000 characters, object max 16 KiB; instructions <=2000 characters, output tokens 64..2000). Output must be nonempty. A direct owner button action may return only effect:{type:\"model\",id,task:<declared task id>,input:{...}}; no preceding query, command, writes, facts, suggestions or state in the same chain. Include an action sample for every task and matching synthetic event:{type:\"model-result\",id,task,value:{...}} sample; model-result returns terminal views and optional transient state only. The host shows prompt, exact input, response schema and actual model destination; owner explicitly sends or cancels each request. No provider credentials or raw reply; cancellation, stale inputs, invalid result or revoked grant drops the result. A successful checked result is saved in the local conversation before the view resumes. A later separate owner action can propose a record normally. ",
                "Never use private user data as sample. Prefer a record-only package for simple habit tracking. Summary is a plain explanation in the owner's language. No business write or installation is performed."
            ).into(),
            parameters: json!({"type":"object","required":["summary","package_json"],"properties":{"summary":{"type":"string","maxLength":400},"package_json":{"type":"string","maxLength":150000},"proposal_id":{"type":"string","maxLength":200}},"additionalProperties":false}),
        },
    ]
}

pub(super) fn inspect(session_id: &str, args: &Value) -> Result<Value, String> {
    if args.as_object().is_none_or(|object| {
        object.len() > 1 || object.keys().any(|key| key != "id" && key != "proposal_id")
    }) {
        return Err("invalid_tool_arguments".into());
    }
    if args.get("proposal_id").is_some() {
        let id = super::assistant_tools::string(args, "proposal_id", 200)?;
        let draft = super::assistant::pending_extension(session_id, id)?;
        return inspect_package(&draft.package);
    }
    if let Some(id) = args.get("id") {
        let id = id
            .as_str()
            .filter(|id| navi_extensions::valid_extension_id(id))
            .ok_or("extension_invalid_id")?;
        let package = extensions::package_for_review(id).ok_or("extension_not_installed")?;
        return inspect_package(&package);
    }
    let installed = extensions::installed();
    Ok(
        json!({"extensions":installed.iter().take(40).map(|ext| json!({
        "id":ext.manifest().id,"name":ext.manifest().name,"version":ext.manifest().version,
        "enabled":ext.enabled,"slots":ext.manifest().slots,"page_tab":ext.manifest().page_tab,"routes":ext.manifest().routes,"permissions":ext.manifest().permissions,"draft_kinds":ext.manifest().draft_kinds,"private_data":ext.manifest().private_data,"subscriptions":ext.manifest().subscriptions,"services":ext.manifest().services,"model_tasks":ext.manifest().model_tasks,"dependencies":ext.manifest().dependencies,"tools":ext.manifest().tools
    })).collect::<Vec<_>>(),"truncated":installed.len()>40}),
    )
}

fn inspect_package(package: &Package) -> Result<Value, String> {
    if package.script.len() > 40_000 {
        return Err("extension_code_too_large".into());
    }
    // Sample contents and private storage are never sent; revisions supply
    // their own bounded synthetic contracts.
    Ok(json!({"manifest":package.manifest,"script":package.script}))
}

pub(super) fn revision_target(
    session_id: &str,
    args: &Value,
) -> Result<Option<(String, ExtensionDraft)>, String> {
    let supplied = args
        .get("proposal_id")
        .map(|_| super::assistant_tools::string(args, "proposal_id", 200).map(str::to_owned))
        .transpose()?;
    let selected = super::assistant::requested_extension_revision(session_id);
    if selected
        .as_ref()
        .zip(supplied.as_ref())
        .is_some_and(|(owner, model)| owner != model)
    {
        return Err("extension_revision_target_mismatch".into());
    }
    selected
        .or(supplied)
        .map(|id| {
            let draft = super::assistant::pending_extension(session_id, &id)?;
            Ok((id, draft))
        })
        .transpose()
}

pub(super) async fn prepare(args: &Value) -> Result<ExtensionDraft, String> {
    if args.as_object().is_none_or(|object| {
        !(2..=3).contains(&object.len())
            || object
                .keys()
                .any(|key| !matches!(key.as_str(), "summary" | "package_json" | "proposal_id"))
    }) {
        return Err("invalid_tool_arguments".into());
    }
    let summary = super::assistant_tools::string(args, "summary", 400)?.to_owned();
    let bytes = super::assistant_tools::string(args, "package_json", 150_000)?.as_bytes();
    let package = Package::parse(bytes).map_err(|_| "extension_invalid_package")?;
    let mut draft = ExtensionDraft {
        summary,
        package,
        preview: None,
        suggestion_preview: None,
    };
    draft.check()?;
    // prepare checks a candidate without activating it and without supplying
    // a live snapshot, even when this is a revision of an installed package.
    let checked = extensions::prepare(bytes)
        .await
        .map_err(|_| "extension_contract_or_revision_failed")?;
    draft.preview = checked
        .previews()
        .iter()
        .flat_map(|output| output.views.iter())
        .next()
        .cloned();
    draft.suggestion_preview = checked
        .previews()
        .iter()
        .flat_map(|output| output.suggestions.iter())
        .next()
        .cloned();
    draft.check()?;
    Ok(draft)
}
