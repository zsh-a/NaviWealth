//! Navigate to a specific record even when it predates the visible message window.
use crate::data::assistant;
use nsh_core::{element::ScrollEvent, prelude::*};
use std::time::Duration;

#[derive(Clone, Copy)]
pub(super) struct ThreadScroll {
    pub list: ElementRef,
    pub offset: Signal<f32>,
    pub following: Signal<bool>,
    pub highlighted: Signal<Option<String>>,
    follow_scheduled: Stored<bool>,
    scroll_geometry: Stored<Option<(f32, f32)>>,
    content_height: Stored<Option<f32>>,
}

impl ThreadScroll {
    pub fn new() -> Self {
        Self {
            list: element_ref(),
            offset: signal(0.0),
            following: signal(true),
            highlighted: signal(None),
            follow_scheduled: stored(false),
            scroll_geometry: stored(None),
            content_height: stored(None),
        }
    }

    /// A growing or shrinking draft can change the scroll extent without a
    /// user gesture. Preserve following in that case, but never follow a
    /// reader who has moved away from the latest message.
    pub fn observe_scroll(self, event: &ScrollEvent) {
        let offset = event.offset.y.0;
        let prior_offset = self.offset.get_untracked();
        self.offset.set(offset);
        let geometry = (event.content_size.height.0, event.size.height.0);
        let prior_geometry = self.scroll_geometry.replace(Some(geometry));
        let near_end = geometry.0 - geometry.1 - offset < 80.0;
        if near_end {
            self.following.set(true);
        } else if offset < prior_offset - 0.5
            || (prior_geometry == Some(geometry) && (offset - prior_offset).abs() > 0.5)
        {
            self.following.set(false);
        }
    }

    /// Follow the actual content layout as well as streamed text. A draft
    /// correction or receipt can resize the thread without changing messages.
    pub fn content_layout(self, height: f32) {
        let prior = self.content_height.replace(Some(height));
        if prior.is_none_or(|prior| (prior - height).abs() > 0.5) {
            self.follow_after_layout();
        }
    }

    /// Stream bursts can update the reply several times before the next
    /// layout; issue one scroll-to-end instead of queuing one timer per token.
    pub fn follow_after_layout(self) {
        if !self.following.get_untracked()
            || assistant::capture_focus().is_some()
            || assistant::history_focus().is_some()
            || self.follow_scheduled.replace(true)
        {
            return;
        }
        set_timeout(Duration::from_millis(40), move || {
            if self
                .follow_scheduled
                .try_with(|scheduled| *scheduled = false)
                .is_some()
                && self.following.try_get() == Some(true)
                && assistant::capture_focus().is_none()
                && assistant::history_focus().is_none()
            {
                self.list.scroll_to_end(false);
            }
        });
    }

    pub fn latest(self) {
        if let Some(id) = assistant::capture_focus() {
            assistant::clear_capture_focus(&id);
        }
        if let Some(id) = assistant::history_focus() {
            assistant::clear_history_focus(&id);
        }
        self.highlighted.set(None);
        self.following.set(true);
        self.list.scroll_to_end(false);
    }

    pub fn reveal(self, row: ElementRef, id: String) {
        self.reveal_focus(row, id, false);
    }

    pub fn reveal_message(self, row: ElementRef, id: String) {
        self.reveal_focus(row, id, true);
    }

    fn reveal_focus(self, row: ElementRef, id: String, historical: bool) {
        let focused = move |id: &str| {
            if historical {
                assistant::history_focus().as_deref() == Some(id)
            } else {
                assistant::capture_focus().as_deref() == Some(id)
            }
        };
        set_timeout(Duration::from_millis(40), move || {
            if self.following.try_get().is_none() || !focused(&id) {
                return;
            }
            spawn(async move {
                let (Some(target), Some(viewport)) =
                    (row.measure().await, self.list.measure().await)
                else {
                    return;
                };
                if self.following.try_get().is_none() || !focused(&id) {
                    return;
                }
                let y = (self.offset.get_untracked() + target.page.y.0 - viewport.page.y.0 - 12.0)
                    .max(0.0);
                self.following.set(false);
                self.list.scroll_to(
                    Point {
                        x: px(0.0),
                        y: px(y),
                    },
                    false,
                );
                self.highlighted.set(Some(id.clone()));
                if historical {
                    assistant::clear_history_focus(&id);
                } else {
                    assistant::clear_capture_focus(&id);
                }
                set_timeout(Duration::from_millis(1800), move || {
                    if self.highlighted.try_get().flatten().as_deref() == Some(&id) {
                        self.highlighted.set(None);
                    }
                });
            });
        });
    }
}
