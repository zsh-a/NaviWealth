//! Navigate to a specific record even when it predates the visible message window.
use crate::features::assistant;
use nsh_core::{element::ScrollEvent, prelude::*};
use std::time::Duration;

#[derive(Clone, Copy)]
pub(super) struct ThreadScroll {
    pub(super) owner: Owner,
    pub list: ElementRef,
    pub offset: Signal<f32>,
    pub following: Signal<bool>,
    pub unread: Signal<bool>,
    pub highlighted: Signal<Option<String>>,
    follow_scheduled: Stored<bool>,
    content_height: Stored<Option<f32>>,
    prepend_anchor: Stored<Option<(f32, f32)>>,
    anchor_generation: Stored<u64>,
    positions: Stored<std::collections::HashMap<String, (f32, usize)>>,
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
            follow_scheduled: stored(false),
            content_height: stored(None),
            prepend_anchor: stored(None),
            anchor_generation: stored(0),
            positions: stored(Default::default()),
        }
    }

    /// A growing or shrinking draft can change the scroll extent without a
    /// user gesture. Preserve following in that case, but never follow a
    /// reader who has moved away from the latest message.
    pub fn observe_scroll(self, event: &ScrollEvent) -> bool {
        let offset = event.offset.y.0;
        let prior_offset = self.offset.get_untracked();
        self.offset.set(offset);
        let extent = (event.content_size.height.0 - event.size.height.0).max(0.0);
        let remaining = extent - offset;
        if self.prepend_anchor.with(|anchor| anchor.is_some()) {
            return false;
        }
        // A short upward gesture is still a request to read. A resizing
        // keyboard or streaming bubble is not a gesture. Resume at the end.
        let moved_up = moved_toward_history(prior_offset, offset.max(0.0), extent);
        if remaining <= 2.0 {
            self.following.set(true);
            self.unread.set(false);
        } else if moved_up {
            self.following.set(false);
        }
        moved_up && offset <= 96.0
    }

    /// The newly inserted rows are above the old viewport; keep its distance
    /// from the bottom unchanged after the real content layout arrives.
    pub fn begin_prepend(self) {
        if let Some(height) = self.content_height.with(|height| *height) {
            self.prepend_anchor
                .replace(Some((height, self.offset.get_untracked())));
            self.following.set(false);
        }
    }

    pub fn remember(self, id: &str, count: usize) {
        self.positions.with(|m| {
            if self.following.get_untracked() {
                m.remove(id);
            } else {
                m.insert(id.to_owned(), (self.offset.get_untracked(), count));
            }
        });
    }
    pub fn restore(self, id: Option<&str>, shown: Signal<usize>) {
        let saved = self
            .positions
            .with(|m| id.and_then(|id| m.get(id).copied()));
        self.following.set(saved.is_none());
        shown.set(saved.map_or(40, |(_, count)| count));
        if let Some((offset, _)) = saved {
            let ticket = self.anchor_generation.with(|g| *g);
            spawn(async move {
                next_frame().await;
                next_frame().await;
                if self.anchor_generation.try_with(|g| *g) == Some(ticket) {
                    self.following.try_set(false);
                    self.offset.try_set(offset);
                    self.list.scroll_to(
                        Point {
                            x: px(0.),
                            y: px(offset),
                        },
                        false,
                    );
                }
            });
        }
    }
    pub fn reset(self) {
        self.anchor_generation
            .with(|generation| *generation = generation.wrapping_add(1));
        self.prepend_anchor.replace(None);
        self.content_height.replace(None);
        self.offset.set(0.0);
        self.unread.set(false);
    }

    /// Follow the actual content layout as well as streamed text. A draft
    /// correction or receipt can resize the thread without changing messages.
    pub fn content_layout(self, height: f32) {
        let prior = self.content_height.replace(Some(height));
        if let Some((old_height, old_offset)) = self.prepend_anchor.replace(None) {
            let ticket = self.anchor_generation.with(|generation| {
                *generation = generation.wrapping_add(1);
                *generation
            });
            let target = (old_offset + height - old_height).max(0.0);
            self.owner.run(|| {
                spawn(async move {
                    next_frame().await;
                    if self.anchor_generation.try_with(|generation| *generation) == Some(ticket) {
                        self.following.try_set(false);
                        self.offset.try_set(target);
                        self.list.scroll_to(
                            Point {
                                x: px(0.0),
                                y: px(target),
                            },
                            false,
                        );
                    }
                })
            });
            return;
        }
        if prior.is_none_or(|prior| (prior - height).abs() > 0.5) {
            self.follow_after_layout();
        }
    }

    /// Stream bursts can update the reply several times before the next
    /// layout; issue at most one scroll-to-end per display frame.
    pub fn follow_after_layout(self) {
        if !self.following.get_untracked()
            || assistant::capture_focus().is_some()
            || assistant::history_focus().is_some()
            || self.follow_scheduled.replace(true)
        {
            return;
        }
        // The effect may rerun before the frame. The page owns this task.
        self.owner.run(|| {
            spawn(async move {
                next_frame().await;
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
            })
        });
    }

    pub fn latest(self) {
        if let Some(id) = assistant::capture_focus() {
            assistant::clear_capture_focus(&id);
        }
        if let Some(id) = assistant::history_focus() {
            assistant::clear_history_focus(&id);
        }
        self.anchor_generation
            .with(|generation| *generation = generation.wrapping_add(1));
        self.prepend_anchor.replace(None);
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
