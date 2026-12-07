//! The one renderer for extension views: each node of the vocabulary maps to an existing
//! component, so extensions inherit the themes, type scale and touch targets and can never
//! inject markup (every string is text). A slot is one call in a page.

use navi_extensions::{BarItem, Permission, ReviewSelection, Scope, Slot, View as Node};
use nsh_core::{AccessibilityValue, prelude::*};

use super::{
    Typo,
    surface::{card, hairline},
    theme::{Type, color, space},
};
use crate::data::extensions;

mod charts;
mod controls;
mod events;
mod foreground;
mod layout;
pub(crate) use foreground::review_open as foreground_review_open;
mod hooks;
pub(crate) use events::request_event_delete;
pub use events::{
    event_detail, event_host, event_review, event_row, event_sheet_open, manage_event_kinds,
    quick_log,
};

/// The mount supplies its actual page scope. Only that scope's accepted
/// result can render; a different object or period never inherits it.
pub fn mounted_slot(
    slot: Slot,
    scope: impl Fn() -> Scope + Clone + 'static,
    only: Option<String>,
) -> AnyElement {
    // Today and Review also serve host-owned requests (a Review reading).
    // Their existing slot lifecycle is independent of a detail page owner.
    if matches!(slot, Slot::TodayCards | Slot::ReviewSections) {
        let request_scope = scope.clone();
        let only_id = only.clone();
        effect(move || {
            if slot == Slot::TodayCards
                || (crate::nav::tab() == crate::nav::Tab::Review && crate::nav::open().is_empty())
            {
                extensions::request_slot(slot, request_scope(), only_id.as_deref());
            }
        });
        let sheets = use_context::<crate::pages::home::Sheets>();
        let tab = if slot == Slot::TodayCards {
            crate::nav::Tab::Today
        } else {
            crate::nav::Tab::Review
        };
        let owner = action_owner(scope.clone(), move || {
            crate::nav::tab() == tab
                && crate::nav::open().is_empty()
                && sheets.is_none_or(|sheets| {
                    sheets.weight.get().is_none()
                        && sheets.body.get().is_none()
                        && sheets.finance.get().is_none()
                        && sheets.garmin.get().is_none()
                        && !sheets.jump.get()
                })
                && !crate::pages::record_actions::overlay_open()
        });
        return render_slot(slot, scope, only, None, Some(owner));
    }
    let active_scope = scope.clone();
    let only_id = only.clone();
    let active = move || {
        let scope = active_scope();
        match scope {
        Scope::Account { .. } => false,
        Scope::Holding { id } => {
            matches!(crate::nav::open().last(),Some(crate::nav::Route::SavedTrade{security:active,..}) if active==&id)
        }
        Scope::Settings => {
            matches!(crate::nav::open().last(),Some(crate::nav::Route::ExtensionDetail(active)) if only_id.as_ref()==Some(active))
        }
        Scope::Page => {
            matches!(crate::nav::open().last(),Some(crate::nav::Route::ExtensionPage(active)) if only_id.as_ref()==Some(active))
        }
        Scope::Feature { route, params } => only_id.as_ref().is_some_and(|id| {
            matches!(crate::nav::open().last(),Some(crate::nav::Route::ExtensionFeature { extension, route: active_route, params: active_params }) if extension == id && active_route == &route && active_params == &params)
                && crate::nav::extension_feature_available(id, &route, &params)
        }),
        Scope::Tab { tab } => only_id
            .as_ref()
            .is_some_and(|id| extensions::providers::active(tab, id)),
        _ => false,
    }
    };
    tracked_slot(slot, scope, only, active)
}

/// A native Review detail opened by an extension holds its own action
/// owner. A hidden tab's unrelated period cannot authorize its buttons.
pub fn review_detail_slot(
    scope: impl Fn() -> Scope + Clone + 'static,
    selection: navi_extensions::ReviewSelection,
    area: navi_extensions::ReviewArea,
) -> AnyElement {
    let active = move || {
        matches!(crate::nav::open().last(),
            Some(crate::nav::Route::ExtensionReview { selection: current, area: current_area })
                if *current == selection && *current_area == area)
            && !crate::pages::record_actions::overlay_open()
    };
    let request_scope = scope.clone();
    effect(move || {
        if active() {
            extensions::request_slot(Slot::ReviewSections, request_scope(), None);
        }
    });
    let owner = action_owner(scope.clone(), active);
    render_slot(Slot::ReviewSections, scope, None, None, Some(owner))
}

/// A saved record sheet supplies its exact requested selection. Native
/// sheets retain the departing body; the extension lease ends on close,
/// on switching records or editor panels, and when another page covers it.
pub fn record_slot(scope: Scope, selected: impl Fn() -> bool + 'static) -> AnyElement {
    record_slot_for(move || scope.clone(), selected)
}

/// Garmin's sheet steps across exact saved days within one native owner.
pub fn record_slot_for(
    scope: impl Fn() -> Scope + Clone + 'static,
    selected: impl Fn() -> bool + 'static,
) -> AnyElement {
    let origin = untracked(crate::nav::open);
    tracked_slot(Slot::RecordDetails, scope, None, move || {
        selected() && crate::nav::open() == origin
    })
}

fn tracked_slot(
    slot: Slot,
    scope: impl Fn() -> Scope + Clone + 'static,
    only: Option<String>,
    active: impl Fn() -> bool + 'static,
) -> AnyElement {
    let active = std::rc::Rc::new(active);
    let owner = matches!(
        slot,
        Slot::Settings | Slot::ExtensionPage | Slot::ReviewSections
    )
    .then(|| {
        let active = active.clone();
        action_owner(scope.clone(), move || {
            active() && !crate::pages::record_actions::overlay_open()
        })
    });
    let lease = extensions::MountedSlot::new(scope.clone(), move || active());
    let release = lease.clone();
    cleanup(move || release.dispose());
    let request = lease.clone();
    let only_id = only.clone();
    effect(move || request.refresh(slot, only_id.as_deref()));
    render_slot(slot, scope, only, Some(lease), owner)
}

fn action_owner(
    scope: impl Fn() -> Scope + 'static,
    active: impl Fn() -> bool + 'static,
) -> extensions::ActionOwner {
    let owner = extensions::ActionOwner::new(scope, active);
    let watch = owner.clone();
    effect(move || watch.watch());
    let release = owner.clone();
    cleanup(move || release.dispose());
    owner
}

fn render_slot(
    slot: Slot,
    scope: impl Fn() -> Scope + Clone + 'static,
    only: Option<String>,
    mount: Option<extensions::MountedSlot>,
    owner: Option<extensions::ActionOwner>,
) -> AnyElement {
    // A child contribution updates the shared result registry. Only changes
    // to this slot's own accepted frames should reconstruct its mounts.
    let snapshot_owner = owner.clone();
    let snapshot = computed(move || {
        let context = scope();
        let frames = extensions::scoped_views(slot, &context, only.as_deref())
            .into_iter()
            .filter(|(id, _, _)| {
                mount
                    .as_ref()
                    .is_none_or(|owner| owner.owns(id, slot, &context))
            })
            .map(|(id, name, node)| {
                let ticket = snapshot_owner
                    .as_ref()
                    .is_some_and(|owner| owner.visible(&context))
                    .then(|| extensions::accepted_ticket(&id, slot, &context))
                    .flatten();
                let page = (!matches!(
                    slot,
                    Slot::ExtensionPage | Slot::RecordDetails | Slot::Settings
                ) && extensions::get(&id)
                    .is_some_and(|ext| ext.manifest().slots.contains(&Slot::ExtensionPage))
                    && extensions::dependencies_available(&id))
                .then_some(id.clone());
                (id, name, node, ticket, page)
            })
            .collect::<Vec<_>>();
        let status = only.as_ref().and_then(|id| {
            (matches!(slot, Slot::Settings | Slot::ExtensionPage)
                && snapshot_owner
                    .as_ref()
                    .is_some_and(|owner| owner.visible(&context)))
            .then(|| extensions::page_status(id, slot, &context))
            .flatten()
            .map(|status| (id.clone(), status))
        });
        (context, frames, status)
    });
    dynamic(move || {
        let (context, frames, status) = snapshot.get();
        let show_foreground = matches!(
            context,
            Scope::Tab {
                tab: navi_extensions::PageTab::Today
            }
        );
        let mut elements = frames
            .into_iter()
            .map(|(id, name, node, ticket, page)| {
                let mount = ticket.map(|ticket| controls::Mount {
                    id: id.clone(),
                    slot,
                    scope: context.clone(),
                    ticket,
                    action_owner: owner.clone(),
                });
                catch_error(
                    move || {
                        frame(
                            slot,
                            show_foreground,
                            name.clone(),
                            &node,
                            mount.as_ref(),
                            page.clone(),
                        )
                    },
                    |_, _| (),
                )
            })
            .collect::<Vec<_>>();
        if let Some((id, status)) = status {
            use crate::i18n::catalog::copy;
            let status_element = match status {
                extensions::PageStatus::Loading => {
                    text(copy("Loading extension…", "正在加载扩展…"))
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                        .into_element()
                }
                extensions::PageStatus::ActionFailed { reason } => view()
                    .gap_1()
                    .child(
                        text(copy(
                            "Could not complete the extension action.",
                            "未能完成扩展操作。",
                        ))
                        .typo(Type::Body)
                        .text_color(color::DANGER),
                    )
                    .children(
                        reason
                            .map(|reason| text(reason).typo(Type::Subhead).text_color(color::BODY)),
                    )
                    .into_element(),
                extensions::PageStatus::Failed => card()
                    .p(px(space::GUTTER))
                    .gap_2()
                    .child(
                        text(copy(
                            "This extension view could not load.",
                            "未能加载扩展页面。",
                        ))
                        .typo(Type::Body)
                        .text_color(color::BODY),
                    )
                    .child(
                        crate::ui::Btn::tonal()
                            .label(|| copy("Retry", "重试").into())
                            .on_press(move || {
                                if let Err(error) = extensions::retry_page(&id, slot, &context) {
                                    crate::ui::toast::show_toast(error, None);
                                }
                            }),
                    )
                    .into_element(),
            };
            elements.push(status_element);
        }
        elements
    })
}

pub(crate) fn foreground_host() -> AnyElement {
    foreground::host()
}

pub(crate) fn foreground_cards() -> AnyElement {
    foreground::panel()
}

fn suggestion_cards() -> AnyElement {
    dynamic(|| {
        extensions::suggestions()
            .into_iter()
            .map(|(id, name, item)| {
                let key = item.key.clone();
                let page = (extensions::get(&id)
                    .is_some_and(|ext| ext.manifest().slots.contains(&Slot::ExtensionPage))
                    && extensions::dependencies_available(&id))
                .then_some(id.clone());
                card()
                    .p(px(space::GUTTER))
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .gap_3()
                            .items_center()
                            .child(crate::ui::icon(
                                crate::ui::Icon::Calendar,
                                18.0,
                                color::MUTED,
                            ))
                            .child(
                                view()
                                    .flex_1()
                                    .child(text(item.title).typo(Type::Body).text_color(color::INK))
                                    .child(
                                        text(item.subtitle)
                                            .typo(Type::Subhead)
                                            .text_color(color::MUTED),
                                    ),
                            )
                            .child(text(name).typo(Type::Caption).text_color(color::MUTED)),
                    )
                    .child(
                        crate::ui::Btn::ghost()
                            .label(|| crate::i18n::catalog::copy("Dismiss", "知道了").into())
                            .on_press(move || {
                                if let Err(error) = extensions::dismiss_suggestion(&id, &key) {
                                    crate::ui::toast::show_toast(error, None);
                                }
                            }),
                    )
                    .children(page.map(|id| {
                        crate::ui::Btn::tonal()
                            .label(|| {
                                crate::i18n::catalog::copy("Open extension page", "打开扩展页面")
                                    .into()
                            })
                            .on_press(move || {
                                if let Err(error) = crate::nav::open_extension_root(&id) {
                                    crate::ui::toast::show_toast(error, None);
                                }
                            })
                    }))
                    .into_element()
            })
            .chain(hooks::cards())
            .collect::<Vec<_>>()
    })
    .into_element()
}

fn frame(
    slot: Slot,
    show_foreground: bool,
    name: String,
    node: &Node,
    mount: Option<&controls::Mount>,
    page: Option<String>,
) -> AnyElement {
    if slot == Slot::ExtensionPage {
        if let Node::Page {
            title,
            subtitle,
            toolbar,
            children,
        } = node
        {
            return layout::page(
                title,
                subtitle.as_deref(),
                toolbar,
                children,
                mount,
                show_foreground,
            );
        }
        return render_inner(node, mount);
    }
    card()
        .p(px(space::GUTTER))
        .gap_2()
        .child(render_inner(node, mount))
        .children(page.map(|id| {
            crate::ui::Btn::tonal()
                .label(|| crate::i18n::catalog::copy("Open extension page", "打开扩展页面").into())
                .on_press(move || {
                    if let Err(error) = crate::nav::open_extension_root(&id) {
                        crate::ui::toast::show_toast(error, None);
                    }
                })
        }))
        .child(
            text(format!("由扩展「{name}」提供"))
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .number_of_lines(1),
        )
        .into_element()
}

pub(crate) fn render(node: &Node) -> AnyElement {
    // Install/review previews are sample data and cannot change storage.
    render_inner(node, None)
}

fn action_target(
    mount: Option<&controls::Mount>,
    action: &str,
) -> Option<extensions::ActionTarget> {
    let mount = mount?;
    Some(extensions::ActionTarget {
        owner: mount.action_owner.clone()?,
        id: mount.id.clone(),
        slot: mount.slot,
        scope: mount.scope.clone(),
        ticket: mount.ticket,
        action: action.to_owned(),
    })
}

fn invoke_action(target: &extensions::ActionTarget) {
    if let Err(problem) = extensions::run_action(target) {
        crate::ui::toast::show_toast(problem, None);
    }
}

/// Compose other providers' scoped results without giving their content or
/// actions to the parent script. The embedded lease ends with the accepted
/// parent view, including navigation, grant changes and period changes.
fn review_contributions(selection: ReviewSelection, mount: Option<&controls::Mount>) -> AnyElement {
    let Some(parent) = mount else {
        return text(crate::i18n::catalog::copy(
            "Enabled Review contributions appear here for the selected period.",
            "已启用的复盘贡献将在此显示所选期间的内容。",
        ))
        .typo(Type::Body)
        .text_color(color::BODY)
        .into_element();
    };
    let Some(owner) = parent.action_owner.clone() else {
        return view().into_element();
    };
    let id = parent.id.clone();
    let parent_scope = parent.scope.clone();
    let ticket = parent.ticket;
    let slot = parent.slot;
    let active = move || {
        slot == Slot::ExtensionPage
            && owner.visible(&parent_scope)
            && extensions::accepted_ticket(&id, slot, &parent_scope) == Some(ticket)
            && extensions::get(&id).is_some_and(|ext| {
                ext.enabled
                    && ext.ready
                    && ext.granted.contains(&Permission::ReadReview)
                    && ext.manifest().inputs.review.as_ref().is_some_and(|spec| {
                        spec.check_selection(&selection).is_ok()
                            && spec.check_event_details().is_ok()
                    })
            })
    };
    review_mount(selection, active)
}

fn review_mount(
    selection: ReviewSelection,
    active: impl Fn() -> bool + Clone + 'static,
) -> AnyElement {
    when(active.clone(), move || {
        // Review sections also publish facts for the host's period reading.
        // Their request is shared rather than owned by this disposable view:
        // changing a fact ticket can invalidate the parent Review snapshot,
        // and releasing the request there would endlessly remount it.
        let scope = move || extensions::selected_review_scope(selection);
        let request_active = active.clone();
        effect(move || {
            if request_active() {
                extensions::request_slot(Slot::ReviewSections, scope(), None);
            }
        });
        // Only interaction ownership follows this exact accepted parent.
        // A hidden or superseded parent cannot render or run child actions;
        // its settled fact request remains available for the same period.
        let child = action_owner(scope, active.clone());
        render_slot(Slot::ReviewSections, scope, None, None, Some(child))
    })
    .into_element()
}

/// Today contributes independent, owner-authorized cards and native quick
/// logging. The parent chooses their placement, never receives their data.
fn today_contributions(mount: Option<&controls::Mount>) -> AnyElement {
    let Some(parent) = mount else {
        return text(crate::i18n::catalog::copy(
            "Enabled Today cards, suggestions and event shortcuts appear here.",
            "已启用的今日卡片、建议和事件快捷记录将在此显示。",
        ))
        .typo(Type::Body)
        .text_color(color::BODY)
        .into_element();
    };
    let Some(owner) = parent.action_owner.clone() else {
        return view().into_element();
    };
    let id = parent.id.clone();
    let scope = parent.scope.clone();
    let ticket = parent.ticket;
    let slot = parent.slot;
    let active = move || {
        slot == Slot::ExtensionPage
            && owner.visible(&scope)
            && extensions::accepted_ticket(&id, slot, &scope) == Some(ticket)
            && extensions::get(&id).is_some_and(|ext| {
                ext.enabled && ext.ready && ext.granted.contains(&Permission::ReadToday)
            })
    };
    today_mount(active)
}

fn today_mount(active: impl Fn() -> bool + Clone + 'static) -> AnyElement {
    when(active.clone(), move || {
        // TodayCards' shared accepted output also serves the native assistant.
        // The child action owner is scoped independently to this exact parent.
        let child = action_owner(|| Scope::Today, active.clone());
        view()
            .gap_3()
            .child(quick_log())
            .child(render_slot(
                Slot::TodayCards,
                || Scope::Today,
                None,
                None,
                Some(child),
            ))
            .child(suggestion_cards())
    })
    .into_element()
}

/// One scoped contribution mount in a native page. Until contributors are
/// ported, the mount owns their existing isolated output and action leases;
/// the parent component never receives another provider's data or actions.
#[derive(Clone, PartialEq, Props)]
pub struct NativeContributionProps {
    /// The native page's installed provider ID.
    pub extension: Prop<String>,
    /// The immutable native page scope, encoded by the SDK.
    pub scope: Prop<String>,
    /// Scoped contribution family: today, review, account or holding.
    pub kind: Prop<String>,
    /// The selected Review period, encoded by the SDK when applicable.
    #[prop(default)]
    pub selection: Prop<Option<String>>,
}

#[component]
/// Mounts the independent contributions for an active native page.
pub fn NativeContribution(props: NativeContributionProps) -> impl IntoElement {
    dynamic(move || {
        let id = props.extension.get();
        let Ok(scope) = serde_json::from_str::<Scope>(&props.scope.get()) else {
            return view().into_element();
        };
        let parent_scope = scope.clone();
        let owner = move || {
            extensions::get(&id).filter(|owner| {
                owner.enabled
                    && owner.ready
                    && owner.is_native_module()
                    && extensions::native_pages::active(&id, &parent_scope)
                    && !crate::pages::record_actions::overlay_open()
            })
        };
        match props.kind.get().as_str() {
            "today" => today_mount(move || {
                owner().is_some_and(|ext| ext.granted.contains(&Permission::ReadToday))
            }),
            "review" => {
                let Some(selection) = props
                    .selection
                    .get()
                    .and_then(|value| serde_json::from_str::<ReviewSelection>(&value).ok())
                else {
                    return view().into_element();
                };
                review_mount(selection, move || {
                    owner().is_some_and(|ext| {
                        ext.granted.contains(&Permission::ReadReview)
                            && ext.manifest().inputs.review.as_ref().is_some_and(|spec| {
                                spec.check_selection(&selection).is_ok()
                                    && spec.check_event_details().is_ok()
                            })
                    })
                })
            }
            "account" | "holding" => {
                use crate::nav::AssetDetail;
                use navi_extensions::RouteParam;
                let kind = if props.kind.get() == "account" {
                    AssetDetail::Account
                } else {
                    AssetDetail::Holding
                };
                let Scope::Feature { route, params } = scope else {
                    return view().into_element();
                };
                let Some(RouteParam::Text(object)) = params.get("id") else {
                    return view().into_element();
                };
                let object = object.clone();
                let slot = match kind {
                    AssetDetail::Account => Slot::AccountDetails,
                    AssetDetail::Holding => Slot::HoldingDetails,
                };
                tracked_slot(
                    slot,
                    move || kind.scope(object.clone()),
                    None,
                    move || {
                        owner().is_some_and(|ext| {
                            ext.granted.contains(&Permission::ReadPortfolio)
                                && ext.granted.contains(&kind.grant())
                                && ext.manifest().entry_point(kind.entry()) == Some(route.as_str())
                        })
                    },
                )
            }
            _ => view().into_element(),
        }
    })
}

/// Preserve independent native contributions at the exact selected object.
fn asset_contributions(
    kind: crate::nav::AssetDetail,
    mount: Option<&controls::Mount>,
) -> AnyElement {
    use crate::nav::AssetDetail;
    use navi_extensions::RouteParam;
    let child_slot = match kind {
        AssetDetail::Account => Slot::AccountDetails,
        AssetDetail::Holding => Slot::HoldingDetails,
    };
    let Some(parent) = mount else {
        return text(match kind {
            AssetDetail::Account => crate::i18n::catalog::copy(
                "Enabled account contributions appear here for the selected account.",
                "已启用的账户贡献将在此显示所选账户的内容。",
            ),
            AssetDetail::Holding => crate::i18n::catalog::copy(
                "Enabled holding contributions appear here for the selected holding.",
                "已启用的持仓贡献将在此显示所选持仓的内容。",
            ),
        })
        .typo(Type::Body)
        .text_color(color::BODY)
        .into_element();
    };
    let (Some(owner), Scope::Feature { route, params }) =
        (parent.action_owner.clone(), &parent.scope)
    else {
        return view().into_element();
    };
    let Some(RouteParam::Text(object_id)) = params.get("id") else {
        return view().into_element();
    };
    let object_id = object_id.clone();
    let route = route.clone();
    let id = parent.id.clone();
    let ticket = parent.ticket;
    let scope = parent.scope.clone();
    let slot = parent.slot;
    let active = move || {
        slot == Slot::ExtensionPage
            && owner.visible(&scope)
            && extensions::accepted_ticket(&id, slot, &scope) == Some(ticket)
            && extensions::get(&id).is_some_and(|ext| {
                ext.enabled
                    && ext.ready
                    && ext.granted.contains(&Permission::ReadPortfolio)
                    && ext.granted.contains(&kind.grant())
                    && ext.manifest().entry_point(kind.entry()) == Some(route.as_str())
            })
    };
    tracked_slot(
        child_slot,
        move || kind.scope(object_id.clone()),
        None,
        active,
    )
}

fn render_inner(node: &Node, mount: Option<&controls::Mount>) -> AnyElement {
    match node {
        Node::Page {
            title,
            subtitle,
            toolbar,
            children,
        } => layout::page(title, subtitle.as_deref(), toolbar, children, mount, false),
        Node::Row { children } => layout::row(children, mount),
        Node::Section { title, children } => layout::section(title.as_deref(), children, mount),
        Node::Surface { children } => layout::surface_view(children, mount),
        Node::Figure {
            label,
            value,
            scale,
            caption,
        } => layout::figure(label, value, caption.as_deref(), *scale),
        Node::ActionRow {
            label,
            subtitle,
            value,
            time,
            action,
            icon,
            ..
        } => layout::action_row(
            label,
            subtitle.as_deref(),
            value.as_deref(),
            time.as_deref(),
            action,
            *icon,
            mount,
        ),
        Node::ActionButton {
            label,
            action,
            variant,
            icon,
            ..
        } => layout::action_button(label, action, *variant, *icon, mount),
        Node::Segments { label, options } => layout::segments(label.as_deref(), options, mount),
        Node::Timeline {
            full_width,
            children,
        } => layout::timeline(children, *full_width, mount),
        Node::TimelineDay {
            day,
            caption,
            facts,
            children,
        } => layout::timeline_day(day, caption.as_deref(), facts, children, mount),
        Node::Ribbon { items } => layout::ribbon(items),
        Node::Card { title, children } => view()
            .gap_2()
            .child(
                text(title.clone())
                    .typo(Type::Headline)
                    .text_color(color::INK)
                    .role(AccessibilityRole::Header),
            )
            .children(
                children
                    .iter()
                    .map(|node| render_inner(node, mount))
                    .collect::<Vec<_>>(),
            )
            .into_element(),
        Node::Stack { children } => view()
            .gap_2()
            .children(children.iter().map(|node| render_inner(node, mount)))
            .into_element(),
        Node::Metric { value, caption } => view()
            .gap_1()
            .child(
                text(value.clone())
                    .typo(Type::Figure)
                    .text_color(color::INK),
            )
            .children(
                caption
                    .clone()
                    .map(|c| text(c).typo(Type::Subhead).text_color(color::MUTED)),
            )
            .into_element(),
        Node::List { items } => view()
            .children(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        view().children((i > 0).then(|| hairline(0.0))).child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .min_h(px(44.0))
                                .gap_3()
                                .child(
                                    view()
                                        .flex_1()
                                        .child(
                                            text(item.title.clone())
                                                .typo(Type::Body)
                                                .text_color(color::BODY)
                                                .number_of_lines(1),
                                        )
                                        .children(item.sub.clone().map(|s| {
                                            text(s).typo(Type::Subhead).text_color(color::MUTED)
                                        })),
                                )
                                .child(
                                    text(item.value.clone())
                                        .typo(Type::Body)
                                        .text_color(color::INK),
                                ),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
            .into_element(),
        Node::Bars { items } => view()
            .gap_3()
            .children(items.iter().cloned().map(bar))
            .into_element(),
        Node::Progress {
            label,
            value,
            max,
            display,
            marker,
            ..
        } => {
            let current = number(value);
            let maximum = number(max);
            let over = current > maximum;
            let exact = display
                .clone()
                .unwrap_or_else(|| format!("{value} / {max}"));
            let mut spoken = exact.clone();
            if over {
                spoken.push_str(" · ");
                spoken.push_str(crate::i18n::catalog::copy("Over limit", "已超出上限"));
            }
            if let Some(marker) = marker {
                spoken.push_str(" · ");
                spoken.push_str(&marker.label);
            }
            let tint = if over { color::CAUTION } else { color::INK };
            view()
                .gap_2()
                .accessible(true)
                .role(AccessibilityRole::Progressbar)
                .label(SharedString::from(label.clone()))
                .accessibility_value(Some(AccessibilityValue {
                    min: Some(0.0),
                    max: Some(maximum as f32),
                    now: Some(current.min(maximum) as f32),
                    text: Some(spoken.into()),
                }))
                .child(
                    view()
                        .accessibility_elements_hidden(true)
                        .gap_2()
                        .child(data_heading(label.clone(), exact, tint))
                        .child(
                            view()
                                .relative()
                                .child(track((current / maximum).min(1.0), tint))
                                .children(marker.as_ref().map(|marker| {
                                    let fraction =
                                        (number(&marker.value) / maximum).clamp(0.02, 0.98);
                                    view()
                                        .absolute()
                                        .top(px(-2.0))
                                        .bottom(px(-2.0))
                                        .left(relative(fraction as f32))
                                        .w(px(2.0))
                                        .rounded_full()
                                        .bg(color::INK)
                                        .opacity(0.65)
                                        .test_id("extension-progress-marker")
                                })),
                        )
                        .children(marker.as_ref().map(|marker| {
                            text(marker.label.clone())
                                .typo(Type::Caption)
                                .text_color(color::MUTED)
                        })),
                )
                .into_element()
        }
        Node::DotsHead { days } => dots_head(days.clone()),
        Node::Dots {
            label,
            values,
            days,
            unit,
            show_count,
            summary,
            vs,
        } => dots(
            label.clone(),
            values.clone(),
            days.clone(),
            unit.clone(),
            *show_count,
            summary.clone(),
            vs.clone(),
        ),
        Node::Control { control } => controls::render(
            control,
            mount.filter(|mount| matches!(mount.slot, Slot::Settings | Slot::ExtensionPage)),
        ),
        Node::Button { label, action, .. } => {
            let target = action_target(mount, action);
            let active = target.is_some();
            let label = label.clone();
            crate::ui::Btn::tonal()
                .label(move || label.clone().into())
                .disabled(move || !active)
                .on_press(move || {
                    if let Some(target) = &target {
                        invoke_action(target);
                    }
                })
                .test_id(&format!("extension-action-{action}"))
                .into_element()
        }
        Node::Sparkline {
            label,
            unit,
            points,
            reference,
            connect_observed,
            inspect,
            compact,
            ..
        } => charts::sparkline(charts::Sparkline {
            label,
            unit: unit.as_deref(),
            points,
            reference: reference.as_ref(),
            connect_observed: *connect_observed,
            inspect: *inspect,
            compact: *compact,
        }),
        Node::CalendarHeatmap {
            label,
            unit,
            start,
            values,
            max,
            day_actions,
            marks,
            mark_label,
        } => charts::heatmap(
            charts::Heatmap {
                label,
                unit: unit.as_deref(),
                start,
                values,
                max,
                day_actions,
                marks,
                mark_label: mark_label.as_deref(),
            },
            mount,
        ),
        Node::Sankey {
            label,
            unit,
            columns,
            links,
            currency,
        } => charts::flow(label, unit, columns, links, *currency),
        Node::ReviewContributions { selection } => review_contributions(*selection, mount),
        Node::TodayContributions {} => today_contributions(mount),
        Node::AccountContributions {} => {
            asset_contributions(crate::nav::AssetDetail::Account, mount)
        }
        Node::HoldingContributions {} => {
            asset_contributions(crate::nav::AssetDetail::Holding, mount)
        }
        Node::Text { text: t } => text(t.clone())
            .typo(Type::Body)
            .text_color(color::BODY)
            .into_element(),
    }
}

// The vocabulary is checked before any of its nodes reach the renderer.
fn number(value: &serde_json::Number) -> f64 {
    value.as_f64().expect("validated chart number")
}

fn compact() -> bool {
    // A 390-point phone leaves about 310 points inside the card. Reserve
    // the horizontal arrangement for screens that fit seven day labels.
    window().width.0 < 440.0 || font_scale() > 1.2
}

fn track(fraction: f64, tint: AdaptiveColor) -> impl IntoElement {
    view()
        .test_id("extension-chart-track")
        .h(px(6.0))
        .rounded_full()
        .bg(color::TRACK)
        .overflow_hidden()
        .child(
            view()
                .test_id("extension-chart-fill")
                .h_full()
                .rounded_full()
                .w(relative(fraction as f32))
                .bg(tint),
        )
}

fn data_heading(label: String, value: String, tint: AdaptiveColor) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .justify_between()
        .items_baseline()
        .gap_1()
        .child(text(label).typo(Type::Subhead).text_color(color::BODY))
        .child(
            text(value)
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(tint),
        )
}

fn bar(item: BarItem) -> AnyElement {
    let value = number(&item.value);
    let max = number(&item.max);
    let spoken = format!(
        "{}, {}, {} / {}",
        item.label, item.display, item.value, item.max
    );
    let label = item.label;
    let display = item.display;
    dynamic(move || {
        let stacked = compact() || label.chars().count() > 16 || display.chars().count() > 18;
        let label = label.clone();
        let display = display.clone();
        let spoken = spoken.clone();
        untracked(move || {
            let content = if stacked {
                view()
                    .gap_1()
                    .child(data_heading(label, display, color::INK))
                    .child(track(value / max, color::ALLOCATION[1]))
                    .into_element()
            } else {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(label)
                            .typo(Type::Subhead)
                            .text_color(color::BODY)
                            .w(px(88.0)),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(track(value / max, color::ALLOCATION[1])),
                    )
                    .child(
                        text(display)
                            .typo(Type::Subhead)
                            .tabular_nums()
                            .text_color(color::INK),
                    )
                    .into_element()
            };
            view()
                .accessible(true)
                .role(AccessibilityRole::Image)
                .label(SharedString::from(spoken))
                .child(view().accessibility_elements_hidden(true).child(content))
                .into_element()
        })
    })
    .into_element()
}

const DOT_LABEL: f32 = 64.0;
const DOT_SUMMARY: f32 = 68.0;

fn dot_columns(cells: Vec<AnyElement>) -> impl IntoElement {
    view().flex_row().gap(px(4.0)).children(cells)
}

fn dots_head(days: Vec<String>) -> AnyElement {
    dynamic(move || {
        let stacked = compact();
        let days = days.clone();
        untracked(move || {
            let spoken = days.join(", ");
            let cells = dot_columns(
                days.into_iter()
                    .map(|day| {
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(
                                text(day)
                                    .typo(Type::Caption)
                                    .text_color(color::MUTED)
                                    .text_center(),
                            )
                            .into_element()
                    })
                    .collect(),
            );
            if stacked {
                view()
                    .accessible(true)
                    .role(AccessibilityRole::Text)
                    .label(SharedString::from(spoken))
                    .child(cells)
                    .into_element()
            } else {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .accessible(true)
                    .role(AccessibilityRole::Text)
                    .label(SharedString::from(spoken))
                    .child(view().w(px(DOT_LABEL)))
                    .child(view().flex_1().min_w(px(0.0)).child(cells))
                    .child(view().w(px(DOT_SUMMARY)))
                    .into_element()
            }
        })
    })
    .into_element()
}

fn dots(
    label: String,
    values: Vec<u8>,
    days: Option<Vec<String>>,
    unit: Option<String>,
    show_count: bool,
    summary: String,
    vs: Option<String>,
) -> AnyElement {
    let day_values = values
        .iter()
        .enumerate()
        .map(|(i, number)| {
            let day = days
                .as_ref()
                .map_or_else(|| (i + 1).to_string(), |days| days[i].clone());
            let unit = unit.as_deref().unwrap_or_default();
            format!("{day}: {number} {unit}").trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join(", ");
    let spoken = format!(
        "{label}, {summary}, {day_values}{}",
        vs.as_ref().map_or(String::new(), |v| format!(", {v}"))
    );
    dynamic(move || {
        let stacked = compact();
        let label = label.clone();
        let summary = summary.clone();
        let vs = vs.clone();
        let values = values.clone();
        let spoken = spoken.clone();
        let row_height = 22.0 * font_scale().max(1.0);
        untracked(move || {
            let cells = dot_columns(
                values
                    .into_iter()
                    .map(|value| {
                        let active = value > 0;
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(row_height))
                            .rounded(px(7.0))
                            .border(px(0.5))
                            .border_color(if active {
                                color::ACCENT
                            } else {
                                color::LINE_STRONG
                            })
                            .bg(if active {
                                color::ACCENT_SOFT
                            } else {
                                color::SURFACE_2
                            })
                            .items_center()
                            .justify_center()
                            .child((active && show_count).then(|| {
                                text(value.to_string())
                                    .typo(Type::Caption)
                                    .tabular_nums()
                                    .text_color(color::ACCENT_INK)
                            }))
                            .into_element()
                    })
                    .collect(),
            );
            let name = text(label).typo(Type::Subhead).text_color(color::BODY);
            let totals = view()
                .items_end()
                .gap_1()
                .child(
                    text(summary)
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::INK)
                        .text_right(),
                )
                .child(vs.map(|value| {
                    text(value)
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                        .text_right()
                }));
            let content = if stacked {
                view()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .justify_between()
                            .items_start()
                            .gap_1()
                            .child(name)
                            .child(totals),
                    )
                    .child(cells)
                    .into_element()
            } else {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(view().w(px(DOT_LABEL)).child(name))
                    .child(view().flex_1().min_w(px(0.0)).child(cells))
                    .child(view().w(px(DOT_SUMMARY)).child(totals))
                    .into_element()
            };
            view()
                .accessible(true)
                .role(AccessibilityRole::Image)
                .label(SharedString::from(spoken))
                .child(view().accessibility_elements_hidden(true).child(content))
                .into_element()
        })
    })
    .into_element()
}
