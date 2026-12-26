//! A date step for an editor with one or more date fields. Keep the draft
//! and the native sheet mounted; only the current step owns the footer.
use super::*;
use crate::ui::sheet::{self, SheetMode};

#[derive(Clone, Copy)]
pub(crate) struct DateStep(Signal<Option<FieldRequest>>);

impl DateStep {
    pub fn new() -> Self {
        Self(signal(None))
    }

    pub fn field(
        self,
        label: impl Fn() -> SharedString + Copy + 'static,
        value: impl Fn() -> Option<Day> + Copy + 'static,
        limits: impl Fn() -> Limits + 'static,
        change: impl Fn(Day) + Copy + 'static,
    ) -> impl IntoElement {
        field_button(label, value, move || {
            dismiss_keyboard();
            self.0.set(Some(FieldRequest {
                title: untracked(label),
                value: untracked(value),
                limits: untracked(&limits),
                change: Rc::new(change),
            }));
        })
    }

    fn active(self) -> bool {
        self.0.with(Option::is_some)
    }

    fn part(
        self,
        form: impl IntoElement,
        calendar: impl Fn(FieldRequest) -> AnyElement + 'static,
    ) -> impl IntoElement {
        view()
            .child(
                view()
                    .style_when(move || self.active(), |s| s.hidden())
                    .child(form),
            )
            .child(dynamic(move || self.0.get().map(&calendar)))
    }

    pub fn task_sheet(
        self,
        open: impl Fn() -> bool + 'static,
        close: impl Fn() + Copy + 'static,
        mode: SheetMode,
        header: impl IntoElement,
        fields: impl IntoElement,
        footer: impl IntoElement,
    ) -> impl IntoElement {
        let state = Picker::draft(
            move || self.active(),
            move || {
                self.0
                    .with(|request| request.as_ref().and_then(|r| r.value))
            },
        );
        let back = move || {
            if self.0.with_untracked(Option::is_some) {
                self.0.set(None);
            } else {
                close();
            }
        };
        sheet::task_sheet(
            open,
            back,
            move || {
                if self.active() {
                    SheetMode::Detail
                } else {
                    mode
                }
            },
            self.part(header, move |request| {
                sheet::step_header(move || request.title.clone(), || true, back).into_element()
            }),
            self.part(fields, move |request| {
                body(state, request.limits, None, None).into_element()
            }),
            self.part(footer, move |request| {
                actions(state, request.limits, move |day| {
                    (request.change)(day);
                    self.0.set(None);
                })
                .into_element()
            }),
        )
    }
}
