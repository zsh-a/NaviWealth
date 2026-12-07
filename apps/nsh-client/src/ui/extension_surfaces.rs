//! Host-owned extension surfaces. Extension content always mounts as native TSX.

use std::sync::atomic::{AtomicU64, Ordering};

use navi_extensions::{ReviewSelection, Scope, Slot};
use nsh_core::prelude::*;

use super::{
    Typo,
    surface::card,
    theme::{Type, color},
};
use crate::data::extensions;

mod events;
mod foreground;
mod hooks;
pub(crate) use events::request_event_delete;
pub use events::{
    event_detail, event_host, event_review, event_row, event_sheet_open, manage_event_kinds,
};
pub(crate) use foreground::review_open as foreground_review_open;

/// A scoped native thumbnail: extension code receives neither a file path nor image bytes.
#[derive(Clone, PartialEq, Props)]
pub struct RecordPhotoProps {
    pub extension: Prop<String>,
    pub scope: Prop<String>,
    pub record: Prop<String>,
    pub height: Prop<f32>,
}

#[component]
pub fn RecordPhoto(props: RecordPhotoProps) -> impl IntoElement {
    dynamic(move || {
        let id = props.extension.get();
        let Ok(scope) = serde_json::from_str::<Scope>(&props.scope.get()) else {
            return None;
        };
        let Ok(record) = serde_json::from_str::<navi_extensions::RecordRef>(&props.record.get())
        else {
            return None;
        };
        let owner = extensions::get(&id)?;
        if !owner.enabled
            || !owner
                .granted
                .contains(&navi_extensions::Permission::ReadRecords)
            || !extensions::native_pages::active(&id, &scope)
        {
            return None;
        }
        let name = extensions::record_photo(owner.manifest(), &scope, &record)?;
        if crate::data::photos::uri(&name).is_none() {
            spawn(crate::data::photos::load(vec![name.clone()]));
        }
        let visible = name.clone();
        Some(when(
            move || crate::data::photos::uri(&visible).is_some(),
            {
                let name = name.clone();
                let height = props.height.get().clamp(48.0, 160.0);
                move || {
                    image({
                        let name = name.clone();
                        move || crate::data::photos::uri(&name).unwrap_or_default()
                    })
                    .test_id("extension-record-photo")
                    .w_full()
                    .h(px(height))
                    .rounded(px(12.0))
                    .object_fit(ResizeMode::Cover)
                    .label(|| crate::i18n::s().photo_label)
                }
            },
        ))
    })
}

#[derive(Clone, PartialEq)]
struct ContextualMount {
    id: u64,
    slot: Slot,
    scope: Scope,
}

#[derive(Clone, Default, PartialEq)]
struct ContextualMounts(Vec<ContextualMount>);

fn contextual_mounts() -> Signal<ContextualMounts> {
    global::<ContextualMounts>()
}

/// The active native detail determines scope, not an extension-supplied claim.
pub(crate) fn contextual_scope() -> Option<(Slot, Scope)> {
    contextual_mounts().with(|mounts| {
        mounts
            .0
            .last()
            .map(|mount| (mount.slot, mount.scope.clone()))
    })
}

fn contextual_slot(
    slot: Slot,
    scope: impl Fn() -> Scope + 'static,
    active: impl Fn() -> bool + 'static,
) -> AnyElement {
    let Some(content) =
        use_context::<crate::native_slots::NativeSlots>().and_then(|slots| slots.contextual)
    else {
        return view().into_element();
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let active = std::rc::Rc::new(active);
    let watch = active.clone();
    effect(move || {
        let mount = watch().then(|| ContextualMount {
            id,
            slot,
            scope: scope(),
        });
        contextual_mounts().update(|mounts| {
            mounts.0.retain(|current| current.id != id);
            mounts.0.extend(mount);
            mounts.0.sort_by_key(|mount| mount.id);
        });
    });
    cleanup(move || {
        contextual_mounts().update(|mounts| mounts.0.retain(|mount| mount.id != id));
    });
    when(
        move || {
            active()
                && contextual_mounts()
                    .with(|mounts| mounts.0.last().is_some_and(|mount| mount.id == id))
        },
        move || content.element(),
    )
    .into_element()
}

/// Native Review details own the exact selected period while visible.
pub fn review_detail_slot(
    scope: impl Fn() -> Scope + 'static,
    selection: ReviewSelection,
    area: navi_extensions::ReviewArea,
) -> AnyElement {
    contextual_slot(Slot::ReviewSections, scope, move || {
        matches!(crate::nav::open().last(),
            Some(crate::nav::Route::ExtensionReview { selection: current, area: current_area })
                if *current == selection && *current_area == area)
            && !crate::pages::record_actions::overlay_open()
    })
}

/// A saved record's native owner supplies its exact selected scope.
pub fn record_slot(scope: Scope, selected: impl Fn() -> bool + 'static) -> AnyElement {
    record_slot_for(move || scope.clone(), selected)
}

pub fn record_slot_for(
    scope: impl Fn() -> Scope + 'static,
    selected: impl Fn() -> bool + 'static,
) -> AnyElement {
    let origin = untracked(crate::nav::open);
    contextual_slot(Slot::RecordDetails, scope, move || {
        selected() && crate::nav::open() == origin
    })
}

pub fn holding_slot(scope: impl Fn() -> Scope + Clone + 'static) -> AnyElement {
    let selected = scope.clone();
    contextual_slot(Slot::HoldingDetails, scope, move || {
        matches!(selected(), Scope::Holding { id } if matches!(crate::nav::open().last(), Some(crate::nav::Route::SavedTrade { security, .. }) if security == &id))
            && !crate::pages::record_actions::overlay_open()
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
                    .p(px(14.0))
                    .gap_1()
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
                        view()
                            .flex_row()
                            .flex_wrap()
                            .justify_end()
                            .gap_1()
                            .child(
                                crate::ui::Btn::ghost()
                                    .size(crate::ui::button::Size::Small)
                                    .label(|| {
                                        crate::i18n::catalog::copy("Dismiss", "知道了").into()
                                    })
                                    .on_press(move || {
                                        if let Err(error) =
                                            extensions::dismiss_suggestion(&id, &key)
                                        {
                                            crate::ui::toast::show_toast(error, None);
                                        }
                                    }),
                            )
                            .children(page.map(|id| {
                                crate::ui::Btn::ghost()
                                    .size(crate::ui::button::Size::Small)
                                    .label(|| {
                                        crate::i18n::catalog::copy(
                                            "Open extension page",
                                            "打开扩展页面",
                                        )
                                        .into()
                                    })
                                    .on_press(move || {
                                        if let Err(error) = crate::nav::open_extension_root(&id) {
                                            crate::ui::toast::show_toast(error, None);
                                        }
                                    })
                            })),
                    )
                    .into_element()
            })
            .chain(hooks::cards())
            .collect::<Vec<_>>()
    })
    .into_element()
}

/// Native system UI within a provider's contribution surface.
#[derive(Clone, PartialEq, Props)]
pub struct NativeContributionProps {
    pub extension: Prop<String>,
    pub scope: Prop<String>,
    pub kind: Prop<String>,
    #[prop(default)]
    pub selection: Prop<Option<String>>,
    /// Placement of native Today suggestions and quick log controls.
    #[prop(default)]
    pub placement: Prop<Option<String>>,
}

#[component]
pub fn NativeContribution(props: NativeContributionProps) -> impl IntoElement {
    dynamic(move || {
        let id = props.extension.get();
        let Ok(scope) = serde_json::from_str::<Scope>(&props.scope.get()) else {
            return view().into_element();
        };
        let kind = props.kind.get();
        let placement = props.placement.get().unwrap_or_else(|| "all".into());
        let selection = props
            .selection
            .get()
            .and_then(|value| serde_json::from_str::<ReviewSelection>(&value).ok());
        let Some((Slot::TodayCards, expected)) = extensions::get(&id).and_then(|owner| {
            extensions::native_pages::contribution_scope(&owner, &scope, &kind, selection)
        }) else {
            return view().into_element();
        };
        when(
            move || {
                extensions::get(&id).is_some_and(|owner| {
                    owner.enabled
                        && extensions::native_pages::active(&id, &scope)
                        && !crate::pages::record_actions::overlay_open()
                        && extensions::native_pages::contribution_scope(
                            &owner, &scope, &kind, selection,
                        )
                        .is_some_and(|(slot, child_scope)| {
                            slot == Slot::TodayCards && child_scope == expected
                        })
                })
            },
            move || {
                view()
                    .gap_3()
                    .child((placement == "all" || placement == "quick-log").then(events::quick_log))
                    .child(
                        (placement == "all" || placement == "suggestions").then(suggestion_cards),
                    )
            },
        )
        .into_element()
    })
}
