//! Host-owned extension surfaces. Extension content always mounts as native TSX.

use std::sync::atomic::{AtomicU64, Ordering};

use navi_extensions::{ReviewSelection, Scope, Slot};
use nsh_core::prelude::*;

use crate::{
    extension_host as extensions,
    ui::{
        Typo,
        surface::{group, hairline},
        theme::{Type, color, radius},
    },
};

mod events;
mod foreground;
mod hooks;
pub use events::{
    EventAction, event_detail, event_host, event_row, event_sheet_open, manage_event_kinds,
};
pub(crate) use events::{
    TrackingRequest, open_library, request_event_delete, tracking_available, tracking_sheet,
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
    use crate::infrastructure::photos::{MediaSize, resource};
    // Keep the lease across unrelated record changes. A hidden tab or a
    // revoked grant clears the name, releasing the pixels but not the frame.
    let name = computed(move || {
        let id = props.extension.get();
        let scope = serde_json::from_str::<Scope>(&props.scope.get()).ok()?;
        if !extensions::bridge::native_pages::active(&id, &scope) {
            return None;
        }
        let owner = extensions::get(&id)?;
        if !owner.enabled
            || !owner
                .granted
                .contains(&navi_extensions::Permission::ReadRecords)
        {
            return None;
        }
        let record = serde_json::from_str(&props.record.get()).ok()?;
        extensions::record_photo(owner.manifest(), &scope, &record)
    });
    let source = resource(move || name.get(), MediaSize::Card);
    view()
        .test_id("record-photo-frame")
        .w_full()
        .h(move || px(props.height.get().clamp(48.0, 160.0)))
        .rounded(px(radius::THUMB))
        .overflow_hidden()
        .bg(color::photo_well())
        .items_center()
        .justify_center()
        .child(when(
            move || name.with(Option::is_some),
            move || {
                when(
                    move || source.with(Option::is_some),
                    move || {
                        image(move || source.get().unwrap_or_else(|| "".into()))
                            .test_id("extension-record-photo")
                            .w_full()
                            .h_full()
                            .object_fit(ResizeMode::Cover)
                            .label(|| crate::i18n::s().photo_label)
                    },
                )
                .otherwise(|| crate::ui::icon(crate::ui::Icon::Photo, 20.0, color::muted()))
            },
        ))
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
        use_context::<crate::shell::native_slots::NativeSlots>().and_then(|slots| slots.contextual)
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

/// A saved record's native owner supplies its exact selected scope.
pub fn record_slot(scope: Scope, selected: impl Fn() -> bool + 'static) -> AnyElement {
    record_slot_for(move || scope.clone(), selected)
}

pub fn record_slot_for(
    scope: impl Fn() -> Scope + 'static,
    selected: impl Fn() -> bool + 'static,
) -> AnyElement {
    let origin = untracked(crate::shell::nav::open);
    contextual_slot(Slot::RecordDetails, scope, move || {
        selected() && crate::shell::nav::open() == origin
    })
}

pub(crate) fn foreground_host() -> AnyElement {
    foreground::host()
}

pub(crate) fn foreground_cards() -> AnyElement {
    foreground::panel()
}

fn open_suggestion(owner: &str, expected: &navi_extensions::Suggestion) -> Result<(), String> {
    let live = untracked(extensions::suggestions)
        .into_iter()
        .any(|(id, _, item)| id == owner && item == *expected);
    if !live {
        return Err(
            crate::i18n::catalog::copy("This reminder has changed.", "这条提醒已变更。").into(),
        );
    }
    match &expected.route {
        Some(route) => {
            crate::shell::nav::open_extension_page(owner, route, &expected.route_params())
        }
        None => crate::shell::nav::open_extension_root(owner),
    }
}

fn suggestion_cards(interactive: Memo<bool>) -> AnyElement {
    let expanded = signal(false);
    let all = computed(extensions::suggestions);
    let rows = each(
        move || {
            let mut items = all.get();
            if !expanded.get() {
                items.truncate(2)
            }
            items
        },
        |(owner, _, item)| (owner.clone(), item.key.clone()),
        move |entry, index| {
            dynamic(move || {
                let (id, name, item) = entry.get();
                let key = item.key.clone();
                let page = (extensions::get(&id)
                    .is_some_and(|ext| ext.manifest().slots.contains(&Slot::ExtensionPage))
                    && extensions::dependencies_available(&id))
                .then_some(id.clone());
                view()
                    .child(when(move || index.get() > 0, || hairline(0.0)))
                    .child(view().h(px(8.0)))
                    .child(
                        view()
                            .flex_row()
                            .gap_3()
                            .items_center()
                            .child(crate::ui::icon(
                                crate::ui::Icon::Calendar,
                                18.0,
                                color::muted(),
                            ))
                            .child(
                                view()
                                    .flex_1()
                                    .child(
                                        text(item.title.clone())
                                            .typo(Type::Body)
                                            .text_color(color::ink()),
                                    )
                                    .child(
                                        text(item.subtitle.clone())
                                            .typo(Type::Subhead)
                                            .text_color(color::muted()),
                                    ),
                            )
                            .child(text(name).typo(Type::Caption).text_color(color::muted())),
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
                                        if !interactive.get_untracked() {
                                            return;
                                        }
                                        if let Err(error) =
                                            extensions::dismiss_suggestion(&id, &key)
                                        {
                                            crate::ui::toast::show_toast(error, None);
                                        }
                                    }),
                            )
                            .children(page.map(|id| {
                                let detail = item.route.is_some();
                                crate::ui::Btn::ghost()
                                    .size(crate::ui::button::Size::Small)
                                    .label(move || {
                                        if detail {
                                            crate::i18n::catalog::copy("View details", "查看明细")
                                        } else {
                                            crate::i18n::catalog::copy(
                                                "Open extension page",
                                                "打开扩展页面",
                                            )
                                        }
                                        .into()
                                    })
                                    .on_press(move || {
                                        if !interactive.get_untracked() {
                                            return;
                                        }
                                        if let Err(error) = open_suggestion(&id, &item) {
                                            crate::ui::toast::show_toast(error, None);
                                        }
                                    })
                            })),
                    )
            })
        },
    );
    let more = when(
        move || all.with(|v| v.len() > 2),
        move || {
            crate::ui::Btn::ghost()
                .label(move || {
                    if expanded.get() {
                        crate::i18n::catalog::copy("Show less", "收起提醒").into()
                    } else {
                        format!(
                            "{} · {}",
                            crate::i18n::catalog::copy("More reminders", "更多提醒"),
                            all.with(|v| v.len().saturating_sub(2))
                        )
                        .into()
                    }
                })
                .on_press(move || expanded.update(|v| *v = !*v))
        },
    );
    group()
        .style_when(move || all.with(Vec::is_empty), |s| s.hidden())
        .child(rows)
        .child(more)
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
            extensions::bridge::native_pages::contribution_scope(&owner, &scope, &kind, selection)
        }) else {
            return view().into_element();
        };
        let current_scope = scope.clone();
        let interactive = computed(move || {
            extensions::bridge::native_pages::active(&props.extension.get(), &current_scope)
                && !crate::shell::record_actions::overlay_open()
        });
        when(
            move || {
                extensions::get(&id).is_some_and(|owner| {
                    owner.enabled
                        && extensions::bridge::native_pages::contribution_scope(
                            &owner, &scope, &kind, selection,
                        )
                        .is_some_and(|(slot, child_scope)| {
                            slot == Slot::TodayCards && child_scope == expected
                        })
                })
            },
            move || {
                let suggestions = placement == "all" || placement == "suggestions";
                view()
                    .pointer_events(move || {
                        if interactive.get() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .accessibility_elements_hidden(move || !interactive.get())
                    .gap_3()
                    .child(
                        (placement == "all" || placement == "quick-log")
                            .then(move || events::quick_log(interactive)),
                    )
                    .child(suggestions.then(move || suggestion_cards(interactive)))
                    .child(suggestions.then(move || hooks::cards(interactive)))
            },
        )
        .into_element()
    })
}
