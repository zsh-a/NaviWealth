//! Host-owned extension surfaces. Extension content always mounts as native TSX.

use std::sync::atomic::{AtomicU64, Ordering};

use navi_extensions::{Scope, Slot};
use nsh_core::prelude::*;

use crate::extension_host::{self as extensions, bridge::native_pages};

mod events;
mod foreground;
mod hooks;
mod offers;
pub use events::{
    EventAction, event_detail, event_host, event_row, event_sheet_open, manage_event_kinds,
};
pub(crate) use events::{
    TrackingRequest, open_library, request_event_delete, tracking_available, tracking_sheet,
};
pub(crate) use foreground::review_open as foreground_review_open;
pub(crate) use hooks::proposal;
pub(crate) use offers::Offer;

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
    // Keep the lease across unrelated record changes. A hidden tab or a
    // revoked grant releases both the viewer and its image resources.
    let files = computed(move || {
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
        extensions::record_photos(owner.manifest(), &scope, &record)
    });
    dynamic(move || {
        let Some(files) = files.get().filter(|files| !files.is_empty()) else {
            return view().h(px(0.)).into_element();
        };
        crate::features::records::ui::gallery::preview(files, props.height.get().clamp(48., 160.))
            .into_element()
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
        use_context::<crate::shell::native_slots::NativeSlots>().and_then(|slots| slots.contextual)
    else {
        return view().into_element();
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let visible = computed(move || extensions::has_enabled_slot(slot) && active());
    // Cleanup can run after the detail's signals have been disposed. Consult
    // only the live registry; a detail without a contribution never mutates it.
    let remove = move || {
        let mounts = contextual_mounts();
        if mounts.with_untracked(|list| list.0.iter().any(|mount| mount.id == id)) {
            mounts.update(|list| list.0.retain(|mount| mount.id != id));
        }
    };
    effect(move || {
        if !visible.get() {
            remove();
            return;
        }
        let mount = ContextualMount {
            id,
            slot,
            scope: scope(),
        };
        contextual_mounts().update(|mounts| {
            mounts.0.retain(|current| current.id != id);
            mounts.0.push(mount);
            mounts.0.sort_by_key(|mount| mount.id);
        });
    });
    cleanup(remove);
    when(
        move || {
            visible.get()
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

#[derive(Clone, PartialEq, Props)]
pub struct NativeTodayProps {
    /// Provider of the selected page.
    pub extension: Prop<String>,
    /// Serialized parent page scope.
    pub scope: Prop<String>,
    /// One of "suggestions" or "quick-log".
    pub placement: Prop<String>,
    /// Only the provider's pending actions. Private reminders stay in the host.
    #[prop(default)]
    pub pending: Prop<Option<String>>,
}

/// The two host-owned controls a Today provider can place on its page.
#[component]
pub fn NativeToday(props: NativeTodayProps) -> impl IntoElement {
    dynamic(move || {
        let Ok(scope) = serde_json::from_str::<Scope>(&props.scope.get()) else {
            return view().into_element();
        };
        let page = stored((props.extension.get(), scope));
        let placement = props.placement.get();
        let active = computed(move || page.with(|(id, scope)| native_pages::active(id, scope)));
        let interactive =
            computed(move || active.get() && !crate::shell::record_actions::overlay_open());
        when(
            move || page.with(|(id, scope)| native_pages::can_show_today(id, scope)),
            move || match placement.as_str() {
                "suggestions" => {
                    crate::shell::attention::today(page, props.pending, active, interactive)
                        .into_element()
                }
                "quick-log" => view()
                    .pointer_events(move || {
                        if interactive.get() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .accessibility_elements_hidden(move || !interactive.get())
                    .child(events::quick_log(interactive))
                    .into_element(),
                _ => view().into_element(),
            },
        )
        .into_element()
    })
}
