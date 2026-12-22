use super::*;
pub fn content_page(id: String, slot: Option<nsh_core::element::Slot>) -> NavPage {
    content_page_for(id, navi_extensions::Scope::Page, None, slot)
}

pub fn feature_page(
    id: String,
    route: String,
    params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
    index: usize,
    slot: Option<nsh_core::element::Slot>,
) -> NavPage {
    content_page_for(
        id,
        navi_extensions::Scope::Feature { route, params },
        Some(index),
        slot,
    )
}

/// A semantic detail's system editor belongs to its exact mounted feature
/// frame. The route may retarget its account identity on a successful rename.
pub(super) fn feature_scope(
    extension: &str,
    initial: &navi_extensions::Scope,
    index: Option<usize>,
) -> navi_extensions::Scope {
    use navi_extensions::Scope;
    match index.and_then(|index| nav::open().get(index).cloned()) {
        Some(Route::ExtensionFeature {
            extension: current,
            route,
            params,
        }) if current == extension => Scope::Feature { route, params },
        _ => initial.clone(),
    }
}

#[derive(Clone, PartialEq, Eq)]
struct ObjectHeader {
    name: String,
    kind: ObjectKind,
}

#[derive(Clone, PartialEq, Eq)]
enum ObjectKind {
    Account { edit: navi_extensions::Command },
    Holding { id: String },
}

fn object_header(owner: &str, scope: &navi_extensions::Scope) -> Option<ObjectHeader> {
    use navi_extensions::{
        AccountAction, Command, EntryPointKind, HoldingAction, Inputs, RouteParam, Scope,
    };
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    let Some(RouteParam::Text(id)) = params.get("id") else {
        return None;
    };
    let ext = extensions::get(owner)?;
    if !nav::extension_feature_available(owner, route, params) {
        return None;
    }
    let (edit, name, holding) = if ext.manifest().entry_point(EntryPointKind::HoldingDetail)
        == Some(route.as_str())
    {
        let edit = Command::HoldingAction {
            id: id.clone(),
            target: HoldingAction::Record {},
        };
        let name = crate::features::finance::ledger::holdings_snapshot()
            .securities
            .iter()
            .find(|s| s.id == *id)?
            .name
            .clone();
        (edit, name, true)
    } else if ext.manifest().entry_point(EntryPointKind::AccountDetail) == Some(route.as_str()) {
        let edit = Command::AccountAction {
            id: id.clone(),
            target: AccountAction::EditAccount {},
        };
        let account = navi_finance::account::Account::parse(id).ok()?;
        if account.as_str() != id
            || !account.is_cash()
            || !crate::features::finance::ledger::accounts_snapshot().contains(&account)
        {
            return None;
        }
        (edit, account.name().to_owned(), false)
    } else {
        return None;
    };
    edit.check_context(
        ext.manifest(),
        &ext.granted,
        &Inputs {
            today: clock::today().to_string(),
            scope: scope.clone(),
            ..Default::default()
        },
    )
    .ok()?;
    Some(ObjectHeader {
        name,
        kind: if holding {
            ObjectKind::Holding { id: id.clone() }
        } else {
            ObjectKind::Account { edit }
        },
    })
}

fn run_object(owner: &str, scope: navi_extensions::Scope, command: navi_extensions::Command) {
    if let Err(error) =
        extensions::bridge::native_pages::run_command(owner.to_owned(), scope, command)
    {
        crate::ui::toast::show_toast(error, None);
    }
}

/// Following a listing is one press away on every security page.
fn follow_button(id: String) -> AnyElement {
    use crate::{features::finance, ui::toolbar::ToolbarIcon};
    let watched = finance::catalog::watched().contains(&id);
    let (glyph, label) = if watched {
        (Icon::StarFilled, copy("Remove from watchlist", "移出自选"))
    } else {
        (Icon::Star, copy("Add to watchlist", "加入自选"))
    };
    ToolbarIcon::new(glyph, move || label.into())
        .on_press(move || finance::ui::investments::toggle(&id))
        .accessibility_state(move || AccessibilityState {
            selected: watched,
            ..Default::default()
        })
        .test_id("extension-action-holding-watch")
        .into_element()
}

/// The two everyday actions of a security stay under the thumb.
fn holding_footer(owner: String, scope: navi_extensions::Scope, id: String) -> impl IntoElement {
    use crate::ui::toolbar::ToolbarIcon;
    use navi_extensions::{Command, HoldingAction};
    let run = move |target| {
        run_object(
            &owner,
            scope.clone(),
            Command::HoldingAction {
                id: id.clone(),
                target,
            },
        )
    };
    let alert = run.clone();
    task_footer(
        view()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                view().flex_1().child(
                    Btn::primary()
                        .label(|| copy("Record trade", "记录交易").into())
                        .on_press(move || run(HoldingAction::Record {}))
                        .test_id("extension-action-holding-record"),
                ),
            )
            .child(
                ToolbarIcon::new(Icon::Bell, || copy("Remind me", "提醒我").into())
                    .on_press(move || alert(HoldingAction::Alert {}))
                    .test_id("extension-action-price-alert"),
            ),
    )
}

pub(super) fn feature_toolbar(id: &str, scope: navi_extensions::Scope) -> Option<AnyElement> {
    use crate::ui::toolbar::ToolbarIcon;
    use navi_extensions::{Scope, ToolbarAction};
    let Scope::Feature { route, params } = &scope else {
        return None;
    };
    let owner = extensions::get(id)?;
    let toolbar = &owner.manifest().route(route, params).ok()?.toolbar;
    if toolbar.is_empty() || !nav::extension_feature_available(id, route, params) {
        return None;
    }
    let buttons = toolbar.iter().copied().map(|action| {
        let (icon, label, test_id) = match action {
            ToolbarAction::Search => (
                Icon::Search,
                copy("Search and filter", "搜索与筛选"),
                "extension-toolbar-search",
            ),
            ToolbarAction::More => (
                Icon::More,
                copy("More actions", "更多操作"),
                "extension-toolbar-more",
            ),
        };
        let owner = id.to_owned();
        let scope = scope.clone();
        ToolbarIcon::new(icon, move || label.into())
            .on_press(move || {
                extensions::bridge::native_pages::feature_input(&owner, &scope, action)
            })
            .test_id(test_id)
    });
    Some(view().flex_row().gap_2().children(buttons).into_element())
}

// The native title mounts with the pushed page, before the asynchronous detail.
fn asset_title_key(owner: &str, scope: &navi_extensions::Scope) -> Option<std::sync::Arc<str>> {
    use navi_extensions::{EntryPointKind as Kind, RouteParam, Scope};
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    let ext = extensions::get(owner)?;
    let matches = |kind| ext.manifest().entry_point(kind) == Some(route.as_str());
    if matches(Kind::AssetHistory) || matches(Kind::AssetHistoryAt) {
        return Some("asset:history".into());
    }
    let RouteParam::Text(id) = params.get("id")? else {
        return None;
    };
    if matches(Kind::AccountDetail) {
        Some(format!("asset:account:{id}").into())
    } else if matches(Kind::HoldingDetail) {
        Some(format!("asset:holding:{id}").into())
    } else {
        None
    }
}

fn content_page_for(
    id: String,
    scope: navi_extensions::Scope,
    index: Option<usize>,
    slot: Option<nsh_core::element::Slot>,
) -> NavPage {
    use navi_extensions::Scope;
    let content = if let Some(slot) = slot {
        slot.element().into_element()
    } else {
        note(copy("Native component unavailable", "原生组件不可用")).into_element()
    };
    let shared_title = untracked(|| {
        if index == Some(0) && nav::tab() == nav::Tab::Assets && !reduce_motion() {
            asset_title_key(&id, &scope)
        } else {
            None
        }
    });
    let page_owner = id.clone();
    let initial = scope.clone();
    let scope = computed(move || feature_scope(&page_owner, &initial, index));
    let header_owner = id.clone();
    let header = computed(move || object_header(&header_owner, &scope.get()));
    let title_id = id.clone();
    let title = move || {
        if let Some(header) = header.get() {
            return header.name.into();
        }
        extensions::get(&title_id)
            .and_then(|ext| match &scope.get() {
                Scope::Feature { route, params } => {
                    ext.manifest().route(route, params).ok().map(|spec| {
                        if crate::i18n::catalog::is_zh() {
                            spec.title.clone()
                        } else {
                            spec.title_en.as_ref().unwrap_or(&spec.title).clone()
                        }
                    })
                }
                _ => Some(ext.manifest().name.clone()),
            })
            .unwrap_or_else(|| copy("Extension page", "扩展页面").into())
            .into()
    };
    let status_id = id.clone();
    let footer_id = id.clone();
    let holding = move || {
        header.get().and_then(|object| match object.kind {
            ObjectKind::Holding { id } => Some(id),
            ObjectKind::Account { .. } => None,
        })
    };
    let footer =
        dynamic(move || holding().map(|id| holding_footer(footer_id.clone(), scope.get(), id)));
    let trailing = index.map(|_| {
        dynamic(move || {
            use crate::ui::toolbar::{BAR_CONTROL, ToolbarIcon};
            if let Some(object) = header.get() {
                match object.kind {
                    ObjectKind::Holding { id } => follow_button(id),
                    ObjectKind::Account { edit } => {
                        let owner = id.clone();
                        ToolbarIcon::new(Icon::Pencil, || copy("Edit account", "编辑账户").into())
                            .on_press(move || run_object(&owner, scope.get(), edit.clone()))
                            .test_id("extension-action-account-edit-account")
                            .into_element()
                    }
                }
            } else {
                feature_toolbar(&id, scope.get())
                    .unwrap_or_else(|| view().size(px(BAR_CONTROL)).into_element())
            }
        })
        .into_element()
    });
    page_with_action(
        title,
        nav::pop,
        view()
            .child(dynamic(move || {
                let problem = match extensions::get(&status_id) {
                    None => Some(copy(
                        "This extension is no longer installed.",
                        "此扩展已卸载。",
                    )),
                    Some(ext) if !ext.enabled => {
                        Some(copy("This extension is disabled.", "此扩展已停用。"))
                    }
                    Some(ext)
                        if !extensions::dependencies_available(&status_id) =>
                    {
                        Some(status(&ext))
                    }
                    Some(ext) if matches!(&scope.get(), Scope::Feature { route, params } if ext.manifest().route(route, params).is_err()) => {
                        Some(copy("This feature page is no longer available.", "此功能页面已不可用。"))
                    }
                    Some(ext) => return device_access(&ext,false).unwrap_or_else(||view().into_element()),
                };
                problem
                    .map(|message| view().pb_3().child(note(message)).into_element())
                    .unwrap_or_else(|| view().into_element())
            }))
            .child(content),
        footer,
        move || holding().is_some(),
        trailing,
        shared_title,
    )
}
