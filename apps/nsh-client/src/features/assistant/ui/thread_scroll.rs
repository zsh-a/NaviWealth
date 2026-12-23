//! Navigate to a specific record even when it predates the visible message window.
use crate::features::assistant;
use nsh_core::{element::ScrollEvent, prelude::*};
use std::time::Duration;

#[derive(Clone)]
struct ReadingPosition {
    first: String,
    shown: usize,
    earlier: usize,
}

#[derive(Clone, Copy)]
pub(super) struct ThreadScroll {
    pub(super) owner: Owner,
    pub list: ElementRef,
    pub offset: Signal<f32>,
    pub following: Signal<bool>,
    pub unread: Signal<bool>,
    pub highlighted: Signal<Option<String>>,
    first_visible: Stored<Option<String>>,
    anchor_generation: Stored<u64>,
    positions: Stored<std::collections::HashMap<String, ReadingPosition>>,
}

// The OS may clamp the offset when content shrinks. Growth in the same
// frame as a drag, on the other hand, must not mask the reader's gesture.
fn moved_toward_history(previous: f32, current: f32, extent: f32) -> bool {
    current < previous.min(extent) - 0.5
}

impl ThreadScroll {
    pub fn new() -> Self {
        Self {
            owner: Owner::current(),
            list: element_ref(),
            offset: signal(0.0),
            following: signal(true),
            unread: signal(false),
            highlighted: signal(None),
            first_visible: stored(None),
            anchor_generation: stored(0),
            positions: stored(Default::default()),
        }
    }

    /// A growing or shrinking draft can change the scroll extent without a
    /// user gesture. Preserve following in that case, but never follow a
    /// reader who has moved away from the latest message.
    pub fn observe_scroll(self, event: &ScrollEvent) {
        let offset = event.offset.y.0;
        let prior_offset = self.offset.get_untracked();
        self.offset.set(offset);
        let extent = (event.content_size.height.0 - event.size.height.0).max(0.0);
        let remaining = extent - offset;

        // A short upward gesture is still a request to read. A resizing
        // keyboard or streaming bubble is not a gesture. Resume at the end.
        let moved_up = moved_toward_history(prior_offset, offset.max(0.0), extent);
        if remaining <= 2.0 {
            self.following.set(true);
            self.unread.set(false);
        } else if moved_up {
            self.following.set(false);
        }
    }

    pub fn visible(self, id: Option<String>) {
        self.first_visible.replace(id);
    }

    pub fn remember(self, id: &str, shown: usize, earlier: usize) {
        self.positions.with(|m| {
            if !self.following.get_untracked()
                && let Some(first) = self.first_visible.get()
            {
                m.insert(
                    id.to_owned(),
                    ReadingPosition {
                        first,
                        shown,
                        earlier,
                    },
                );
            } else {
                m.remove(id);
            }
        });
    }

    // A virtual list cannot restore an absolute pixel offset until it has
    // remeasured every preceding bubble. Restore by message identity instead.
    pub fn restore(
        self,
        id: Option<&str>,
        shown: Signal<usize>,
        messages: super::ThreadView,
        error: Signal<Option<String>>,
    ) {
        let saved = self
            .positions
            .with(|m| id.and_then(|id| m.get(id).cloned()));
        shown.set(saved.as_ref().map_or(40, |position| position.shown));
        self.following.set(saved.is_none());
        let initial = if messages.count() < 40 { 40 } else { 0 };
        let target = saved.as_ref().map_or(initial, |p| p.earlier.max(initial));
        let ticket = self.anchor_generation.with(|g| *g);
        self.owner.run(|| {
            spawn(async move {
                // Only retain identifiers between topics. Rehydrate the previous
                // window in bounded pages, aborting immediately on a switch.
                while self.anchor_generation.try_with(|g| *g) == Some(ticket)
                    && messages.earlier_count() < target
                    && messages.load_page(error).await
                {}
                next_frame().await;
                if self.anchor_generation.try_with(|g| *g) != Some(ticket) {
                    return;
                }
                if let Some(position) = saved
                    && let Some(index) = messages
                        .rows
                        .with(|rows| rows.iter().position(|r| r.message.id == position.first))
                {
                    self.scroll_to_row(index);
                } else {
                    self.following.set(true);
                    self.list.scroll_to_end(false);
                }
            })
        });
    }

    // The list still has the previous segment's keys during the switch.
    // Wait until the expanded window has been laid out before seeking.
    pub fn focus_row(self, messages: super::ThreadView, history: usize) {
        let ticket = self.anchor_generation.with(|g| *g);
        self.owner.run(|| {
            spawn(async move {
                next_frame().await;
                if self.anchor_generation.try_with(|g| *g) == Some(ticket)
                    && (assistant::history_focus().is_some()
                        || assistant::capture_focus().is_some())
                {
                    self.scroll_to_row(
                        messages
                            .rows
                            .with(|rows| rows.len().saturating_sub(history)),
                    );
                }
            })
        });
    }

    fn scroll_to_row(self, index: usize) {
        self.following.set(false);
        self.list.scroll_to_index(
            index as u32,
            nsh_core::geometry::Percentage(0.0),
            px(0.0),
            false,
        );
    }

    pub fn reset(self) {
        self.anchor_generation
            .with(|generation| *generation = generation.wrapping_add(1));
        self.first_visible.replace(None);
        self.offset.set(0.0);
        self.unread.set(false);
    }

    pub fn latest(self) {
        // Returning from a search hit explicitly supersedes the saved reader
        // position of the active segment, even before the switch effect runs.
        if let Some(id) = assistant::selected_segment() {
            self.positions.with(|positions| positions.remove(&id));
        }
        if let Some(id) = assistant::capture_focus() {
            assistant::clear_capture_focus(&id);
        }
        if let Some(id) = assistant::history_focus() {
            assistant::clear_history_focus(&id);
        }
        self.anchor_generation
            .with(|generation| *generation = generation.wrapping_add(1));

        self.highlighted.set(None);
        self.following.set(true);
        self.unread.set(false);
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

#[cfg(test)]
mod tests {
    use super::moved_toward_history;

    #[test]
    fn a_drag_during_streaming_pauses_following_but_a_layout_clamp_does_not() {
        assert!(moved_toward_history(400.0, 386.0, 540.0));
        assert!(!moved_toward_history(400.0, 391.0, 391.0));
        assert!(!moved_toward_history(400.0, 400.0, 540.0));
    }
}
