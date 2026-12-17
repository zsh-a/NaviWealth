//! AI authoring uses the same native package review as a picked .nshpkg file.
//! The model can create an inert proposal or inspect package code, never grant,
//! install, enable, update or execute it on live data.

use navi_assistant::ToolSpec;
use navi_extensions::Package;
use serde_json::{Value, json};

use crate::{
    extension_host as extensions, features::extensions::extension_proposal::ExtensionDraft,
};

pub(crate) const AUTHORING_GUIDE: &str = "\nExtension authoring: use inspect_extensions to inspect installed IDs and versions or pending proposals in this conversation, then propose_extension to save one native extension source proposal for owner review. The host signs it as an NSH package; the model never provides signing keys. To revise a pending card use its proposal_id with both tools; editing_extension names the owner-selected card and cannot be replaced by another target. Keep its package ID. Use exact SemVer (e.g. 1.0.0). Updates must outrank the installed version; build metadata alone does not count. Never execute code before owner consent, request credentials, or claim installation. The app reviews the manifest and code before a separate explicit installation action. Never embed the owner's records, secrets, or memories in package code.\n";

const NATIVE_PACKAGE_GUIDE: &str = r#"Prepare one metadata-checked extension proposal for explicit owner review. Optional proposal_id revises a pending extension in this conversation with the same package ID. This tool never installs or executes a package.

source_json is UTF-8 JSON containing exactly {manifest,script}. The host validates the source metadata and signs an inert .nshpkg for review. Both fields are required. Manifest fields: id (lowercase ASCII letters, digits and hyphens), name, version (exact SemVer, strictly newer for updates), api:"4", slots, permissions; optional inputs, record_kinds, owner_defined_kinds, dependencies, event_review, import_committed, tools, agent_contexts, model_tasks, page_tab, routes, entry_points, draft_kinds.
For ordinary habit tracking use record-only packages: slots:[], script:"", permissions:["write-events"], record_kinds:[{id,name,value,pinned}]. Value is {type:"occurrence"}, {type:"quantity",unit,step}, {type:"scale"}, or {type:"duration",step_minutes}. Native quick logs and Review display these records.

Executable packages supply standalone ES module JavaScript, not JSX or TypeScript (there is no on-device compiler). Import built-in modules via "nsh", "nsh:rt", "nsh/base", "naviwealth/native". Export Page({extension,scope}) for extension-page / tab / feature routes and Contribution({extension,scope}) for today-cards, review-sections, account-details, holding-details, record-details or settings. Return native NSH elements, not JSON view trees. Example:

import { element, append, text, prop } from "nsh:rt";
export function Contribution({extension,scope}) {
  const root = element("view");
  prop(root,"style",{gap:12});
  const title = element("text");
  append(title,text("Daily summary"));
  append(root,title);
  return root;
}

Use signal, effect and cleanup from "nsh" for local reactive state; use insert from "nsh:rt" with a reactive getter to render dynamic text/children. For native components use component from "nsh:rt" with Button imported from "nsh/base", for example component(Button,{onPress:()=>{...},get children(){const label=element("text");append(label,text("Open"));return label}}). Use normal owner-triggered native interactions.

NativePages from "naviwealth/native" is asynchronous. await NativePages.data(extension,scope) resolves to a reactive accessor returning {data?,error?}; read the accessor inside a reactive getter. For example, create const source=signal(null); then NativePages.data(extension,scope).then(memo=>source.set(memo),error=>{...}); then insert(label,()=>source()?.().data?.today ?? "…"). Data contains today, scope, permissions, transactions, shared and storage as authorized by the manifest and the owner's grants. Do not assume absent data is zero. await NativePages.setPreference(extension,scope,key,value,expected) persists an owner preference using an expected previous value (null if absent); owner tap only on the active extension page or Settings. await NativePages.openExtension(extension) opens the extension page. NativePages.query(extension,scope,query) reads declared resource projections; NativePages.command(extension,scope,intent) opens native owner workflows or submits a supported intent. Inspect installed native implementations for exact query and intent schemas before using them. Do not invent APIs.

Declare only necessary permissions and exact scopes: read-finance with inputs.transactions_days (1..366) for dated transactions; dependencies with provider, exact record_kinds and events_days (1..366) for granted cross-extension record access; dependencies.facts for exact published facts. Use read-portfolio for holdings/portfolio and read-portfolio-history for dated estimates. Financial truth remains in the host; retain exact money and quantity numeric strings, distinguish missing values and estimates from actual observations.

For Personal Agent capabilities, declare assistant-tools and the exact domain read grant. agent_contexts contains {id,label,kind} entries, with kind today-summary, spending, health, review-summary, or portfolio. These use the host's bounded canonical queries, not package-defined SQL or unrestricted scope. Model tasks may opt into active-agent structured completion with model_tasks:[{id,label,instructions,input:[{name,type}],output:[{name,type}],max_output_tokens,agent:true}], requiring model-tasks and assistant-tools. The active model supplies typed input and output; the host validates and saves a receipt. This never starts a separate model request or authorizes a business write. Use capability IDs up to 18 characters.

Native logic uses named exports where the corresponding contribution is declared: readFacts(data), readSuggestions(data), onImportCommitted(input), assistantTool({id,data}), onForegroundEvent(event), callService({id,version,input,source}), parseStatement, enrichStatement. Inspect existing registered implementations for their signatures and return shapes before proposing one. Use these named exports and native NSH elements only. Do not automatically write business records, send model requests, access credentials, or request network/file access outside the declared host workflow. Provide a concise summary in the owner's language. Metadata validation is not execution or a runtime test; the owner inspects the manifest and code before separately authorizing installation."#;

pub(crate) fn specs() -> [ToolSpec; 2] {
    [
        ToolSpec {
            name: "inspect_extensions".into(),
            description: "List installed extensions, inspect one installed extension by id, or inspect a pending extension in this conversation by proposal_id (mutually exclusive). Returns manifest and code for revision, never private storage, event records or credentials.".into(),
            parameters: json!({"type":"object","properties":{"id":{"type":"string","maxLength":40},"proposal_id":{"type":"string","maxLength":200}},"additionalProperties":false}),
        },
        ToolSpec {
            name: "propose_extension".into(),
            description: NATIVE_PACKAGE_GUIDE.into(),
            parameters: json!({"type":"object","required":["summary","source_json"],"properties":{"summary":{"type":"string","maxLength":400},"source_json":{"type":"string","maxLength":150000,"description":"JSON text of one native extension source draft, containing only manifest and script.","examples":[r#"{"manifest":{"id":"example","name":"Example","version":"1.0.0","api":"4","slots":[],"permissions":["write-events"],"record_kinds":[{"id":"done","name":"Done","value":{"type":"occurrence"},"pinned":true}]},"script":""}"#]},"proposal_id":{"type":"string","maxLength":200}},"additionalProperties":false}),
        },
    ]
}

pub(crate) fn inspect(session_id: &str, args: &Value) -> Result<Value, String> {
    if args.as_object().is_none_or(|object| {
        object.len() > 1 || object.keys().any(|key| key != "id" && key != "proposal_id")
    }) {
        return Err("invalid_tool_arguments".into());
    }
    if args.get("proposal_id").is_some() {
        let id = crate::features::assistant::tools::string(args, "proposal_id", 200)?;
        let draft = crate::features::assistant::pending_extension(session_id, id)?;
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
        "enabled":ext.enabled,"slots":ext.manifest().slots,"page_tab":ext.manifest().page_tab,"routes":ext.manifest().routes,"permissions":ext.manifest().permissions,"draft_kinds":ext.manifest().draft_kinds,"review":ext.manifest().inputs.review,"private_data":ext.manifest().private_data,"subscriptions":ext.manifest().subscriptions,"services":ext.manifest().services,"model_tasks":ext.manifest().model_tasks,"agent_contexts":ext.manifest().agent_contexts,"file_tasks":ext.manifest().file_tasks,"source_tasks":ext.manifest().source_tasks,"dependencies":ext.manifest().dependencies,"tools":ext.manifest().tools
    })).collect::<Vec<_>>(),"truncated":installed.len()>40}),
    )
}

fn inspect_package(package: &Package) -> Result<Value, String> {
    if package.script.len() > 40_000 {
        return Err("extension_code_too_large".into());
    }
    // Return only package metadata and source, never owner storage or records.
    Ok(json!({"manifest":package.manifest,"script":package.script}))
}

pub(crate) fn revision_target(
    session_id: &str,
    args: &Value,
) -> Result<Option<(String, ExtensionDraft)>, String> {
    let supplied = args
        .get("proposal_id")
        .map(|_| {
            crate::features::assistant::tools::string(args, "proposal_id", 200).map(str::to_owned)
        })
        .transpose()?;
    let selected = crate::features::assistant::requested_extension_revision(session_id);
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
            let draft = crate::features::assistant::pending_extension(session_id, &id)?;
            Ok((id, draft))
        })
        .transpose()
}

pub(crate) async fn prepare(args: &Value) -> Result<ExtensionDraft, String> {
    if args.as_object().is_none_or(|object| {
        !(2..=3).contains(&object.len())
            || object
                .keys()
                .any(|key| !matches!(key.as_str(), "summary" | "source_json" | "proposal_id"))
    }) {
        return Err("invalid_tool_arguments".into());
    }
    let summary = crate::features::assistant::tools::string(args, "summary", 400)?.to_owned();
    let bytes = crate::features::assistant::tools::string(args, "source_json", 150_000)?.as_bytes();
    let package = Package::from_source_json(bytes).map_err(|_| "extension_invalid_package")?;
    let draft = ExtensionDraft { summary, package };
    draft.check()?;
    // Review validates package metadata and the exact installed baseline.
    // No candidate code is loaded before the owner authorizes installation.
    extensions::prepare_package(draft.package.clone())
        .await
        .map_err(|_| "extension_metadata_or_revision_failed")?;
    Ok(draft)
}
