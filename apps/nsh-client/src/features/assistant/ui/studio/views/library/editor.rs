//! Name and filter changes live in the sheet, not the chart behind it.
use super::*;
use crate::{
    shell::components::parts::guarded_back,
    ui::{
        field::{editing_input, note as field_note},
        sheet::{self, SheetMode},
    },
};

pub(super) fn sheet(page: OpenView) -> impl IntoElement {
    sheet::retained(
        move || page.editing.get(),
        move |mode| {
            let copying = mode == Edit::SaveAs;
            let mut draft = page.displayed.get_untracked();
            let placeholder = if copying {
                draft.title.clear();
                copy("New name", "输入新名称").to_owned()
            } else {
                draft.title.clone()
            };
            let title = signal(draft.title.clone());
            let original = stored(draft.clone());
            let layout = signal(draft);
            let dirty = move || layout.with(|l| original.with(|initial| l != initial));
            let close = guarded_back(
                dirty,
                move || page.saving.get(),
                move || {
                    dismiss_keyboard();
                    page.editing.set(None);
                },
            );
            let name_problem = computed(move || {
                let l = layout.get();
                if !l.valid_title() {
                    if copying && !dirty() {
                        return None;
                    }
                    return Some(copy(
                        "Enter a name of 1–60 characters.",
                        "请填写 1–60 个字的名称。",
                    ));
                }
                let collides = work::workspace().saved_views.iter().any(|v| {
                    v.title == l.title && (copying || page.source.with(|old| old.title != l.title))
                });
                collides.then(|| {
                    copy(
                        "That name is taken. Choose another.",
                        "名称已使用，请换一个。",
                    )
                })
            });
            let can_save = move || {
                !assistant::busy()
                    && !page.saving.get()
                    && name_problem.get().is_none()
                    && layout.with(Layout::valid)
                    && (copying || !page.saved() || layout.get() != page.source.get())
            };
            let save = move || {
                if can_save() {
                    page.save(layout.get_untracked(), mode);
                }
            };
            let title_input = editing_input(title, move |name| {
                layout.update(|l| l.title = name.trim().to_owned())
            })
            .test_id("view-name")
            .label(|| copy("Name", "视图名称"))
            .placeholder(placeholder)
            .return_key_type(nsh_core::element::ReturnKeyType::Done)
            .on_submit(move |name: &str| {
                layout.update(|l| l.title = name.trim().to_owned());
                save();
            });
            sheet::task_sheet(
                move || page.editing.get().is_some(),
                close,
                || SheetMode::Compact,
                sheet::sheet_header(
                    move || {
                        if copying {
                            copy("Save as", "另存为").into()
                        } else {
                            copy("Name and filters", "名称与筛选").into()
                        }
                    },
                    None,
                    || s().close.into(),
                    close,
                ),
                view()
                    .gap_2()
                    .child(field(|| copy("Name", "视图名称"), title_input))
                    .child(field_note(
                        move || name_problem.get().map(Into::into),
                        || true,
                    ))
                    .child(filters(layout))
                    .child(field_note(
                        move || {
                            layout.with(|l| {
                                (l.valid_title() && !l.valid()).then(|| {
                                    copy(
                                        "Use at most 75 characters per filter.",
                                        "每项筛选最多 75 个字。",
                                    )
                                    .into()
                                })
                            })
                        },
                        || true,
                    )),
                view()
                    .gap_1()
                    .child(
                        Btn::primary()
                            .label(move || {
                                if copying {
                                    copy("Save a copy", "保存副本").into()
                                } else {
                                    copy("Save", "保存").into()
                                }
                            })
                            .disabled(move || !can_save())
                            .on_press_silent(save)
                            .test_id("save-live-view"),
                    )
                    .child(when(
                        move || {
                            !copying
                                && dirty()
                                && layout.with(|l| {
                                    l.title == original.with(|o| o.title.clone()) && l.valid()
                                })
                        },
                        move || {
                            Btn::quiet()
                                .label(|| copy("Apply filters once", "仅本次筛选").into())
                                .disabled(move || page.saving.get())
                                .on_press(move || {
                                    dismiss_keyboard();
                                    page.displayed.set(layout.get_untracked());
                                    page.editing.set(None)
                                })
                                .test_id("apply-view-filters")
                        },
                    )),
            )
            .into_element()
        },
    )
}

fn filters(layout: Signal<Layout>) -> impl IntoElement {
    let initial = layout.get_untracked();
    let mut body = view().gap_2();
    for (i, tile) in initial.blocks.into_iter().enumerate() {
        match tile {
            Tile::Reading(r) if !r.group.health() => {
                body = body.child(field(
                    r.group.title(),
                    editing_input(signal(r.filter), move |q| {
                        layout.update(|l| {
                            if let Tile::Reading(r) = &mut l.blocks[i] {
                                r.filter = q.trim().to_owned()
                            }
                        })
                    })
                    .placeholder(copy("Merchant or category", "商户或分类"))
                    .test_id("view-filter"),
                ));
            }
            Tile::Metrics { readings, .. } => {
                let period = computed(move || layout.with(Layout::default_period));
                for (index, spec) in readings.into_iter().enumerate() {
                    let id = if spec.metric == Metric::Spending {
                        "view-category"
                    } else {
                        "view-payee"
                    };
                    body = body.child(dynamic(move || {
                        let span = period
                            .get()
                            .spans(clock::today(), s().week_start())
                            .ok()?
                            .current;
                        let Tile::Metrics { readings, .. } = &layout.get_untracked().blocks[i]
                        else {
                            return None;
                        };
                        readings[index]
                            .clone()
                            .filter_picker(span, move |reading| {
                                layout.update(|l| {
                                    if let Tile::Metrics { readings, .. } = &mut l.blocks[i] {
                                        readings[index] = reading;
                                    }
                                });
                            })
                            .map(|picker| picker.test_id(id))
                    }));
                }
            }
            _ => {}
        }
    }
    body
}
