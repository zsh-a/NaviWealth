//! Offline listing search for linking the quotes of an existing holding.
use crate::{
    features::finance::catalog,
    i18n::catalog as copy,
    shell::components::rows::PRESS_BLEED,
    ui::{
        Btn, Icon, Type, Typo, color,
        field::text_input,
        icon, radius,
        sheet::{SheetMode, initial_focus, retained_after_close, task_sheet},
        surface::{HAIRLINE, hairline, row_button},
    },
};
use navi_finance::catalog::Entry;
use nsh_core::prelude::*;
use std::time::Duration;

fn catalog_status() -> &'static str {
    use catalog::Status;
    if !network().online() {
        return copy::copy("Offline · Connect to update", "当前离线，联网后可更新");
    }
    match catalog::status() {
        Status::Idle => copy::copy("Securities catalog", "证券目录"),
        Status::Updating => copy::copy("Checking catalog…", "正在检查证券目录…"),
        Status::Current => copy::copy("Catalog is up to date", "证券目录已是最新"),
        Status::Updated => copy::copy("Catalog updated", "证券目录已更新"),
        Status::Failed if catalog::available() => copy::copy(
            "Update failed · Using saved catalog",
            "更新失败，仍可搜索本地目录",
        ),
        Status::Failed => copy::copy("Catalog unavailable", "证券目录暂不可用"),
    }
}

fn currency_badge(currency: String) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .px_2()
        .py(px(2.0))
        .rounded(px(radius::BADGE))
        .border_curve(BorderCurve::Continuous)
        .border(px(HAIRLINE))
        .border_color(color::line())
        .child(
            text(currency)
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::muted()),
        )
}

#[derive(Clone, Copy)]
pub(super) struct Search {
    query: Signal<String>,
    settled: Signal<String>,
    limit: Signal<usize>,
}
impl Search {
    pub(super) fn new() -> Self {
        let query = signal(String::new());
        let settled = signal(String::new());
        let limit = signal(16);
        let generation = stored(0u64);
        effect(move || {
            let next = query.get();
            let revision = generation.with(|n| *n + 1);
            generation.replace(revision);
            if next.trim().is_empty() {
                batch(|| {
                    settled.set(String::new());
                    limit.set(16);
                });
                return;
            }
            spawn(async move {
                timer(Duration::from_millis(120)).await;
                if generation.with(|n| *n) == revision && query.get_untracked() == next {
                    batch(|| {
                        settled.set(next);
                        limit.set(16);
                    });
                }
            });
        });
        Self {
            query,
            settled,
            limit,
        }
    }
    pub(super) fn input(self) -> impl IntoElement {
        effect(|| {
            if lifecycle() != nsh_core::platform::Lifecycle::Active || !network().online() {
                return;
            }
            crate::infrastructure::tasks::spawn_app(catalog::refresh(false));
            let interval = set_interval(Duration::from_secs(300), || {
                crate::infrastructure::tasks::spawn_app(catalog::refresh(false));
            });
            cleanup(move || interval.cancel());
        });
        let focus = initial_focus();
        view()
            .child(
                text_input(self.query)
                    .test_id("security-search")
                    .label(copy::search)
                    .placeholder(copy::search)
                    .element_ref(&focus),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(catalog_status)
                            .flex_1()
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
                    .child(
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .icon(Icon::Refresh)
                            .label(|| crate::i18n::s().update_check.into())
                            .busy(|| catalog::status() == catalog::Status::Updating)
                            .disabled(|| !network().online())
                            .on_press(|| {
                                crate::infrastructure::tasks::spawn_app(catalog::refresh(true));
                            })
                            .test_id("security-catalog-refresh"),
                    ),
            )
    }
    pub(super) fn is_empty(self) -> bool {
        self.query.get().trim().is_empty()
    }
    pub(super) fn text(self) -> String {
        self.query.get_untracked().trim().to_owned()
    }
    pub(super) fn term(self) -> String {
        self.settled.get().trim().to_owned()
    }
    pub(super) fn set(self, value: String) {
        self.query.set(value);
    }
    /// `star` replaces the chevron with a control that keeps the list open.
    pub(super) fn results(
        self,
        choose: impl Fn(Entry) + Copy + 'static,
        star: Option<fn(&Entry) -> AnyElement>,
    ) -> impl IntoElement {
        let entries = signal(Vec::<Entry>::new());
        effect(move || {
            let query = self.settled.get();
            entries.set(if query.trim().is_empty() {
                Vec::new()
            } else {
                catalog::search_page(&query, 0, self.limit.get() + 1)
            });
        });
        let visible_count = computed(move || entries.with(|v| v.len().min(self.limit.get())));
        view()
            .gap_1()
            .child(when(
                move || star.is_none() && self.settled.get().trim().is_empty(),
                || {
                    view().pt_1().child(
                        text(copy::hint)
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                    )
                },
            ))
            .child(when(
                move || {
                    catalog::available()
                        && !self.settled.get().trim().is_empty()
                        && entries.get().is_empty()
                },
                || {
                    view().pt_1().child(
                        text(copy::empty)
                            .typo(Type::Body)
                            .text_color(color::muted()),
                    )
                },
            ))
            .child(each(
                move || {
                    entries
                        .get()
                        .into_iter()
                        .take(self.limit.get())
                        .collect::<Vec<_>>()
                },
                |entry: &Entry| format!("{}:{}", entry.market, entry.symbol),
                move |entry, index| {
                    dynamic(move || {
                        let entry = entry.get();
                        let pos = index.get();
                        let count = visible_count.get();
                        untracked(move || {
                            let label = format!(
                                "{} · {} · {}",
                                copy::market(&entry.market),
                                entry.symbol,
                                entry.currency
                            );
                            let name = entry.name().to_owned();
                            let title = name.clone();
                            let meta = label.clone();
                            let currency = entry.currency.clone();
                            let supported = entry.supported();
                            let chosen = entry.clone();
                            let show_divider = pos + 1 < count;
                            let follow = star.filter(|_| supported).map(|star| star(&entry));
                            let row = row_button(move || {
                                if supported {
                                    choose(chosen.clone());
                                }
                            })
                            .accessibility_label(move || Some(format!("{name}, {label}").into()))
                            .disabled(!supported)
                            .mx(px(-PRESS_BLEED))
                            .px(px(PRESS_BLEED))
                            .rounded(px(radius::FIELD))
                            .min_h(px(56.0))
                            .py_2()
                            .gap_3()
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap(px(2.0))
                                    .child(text(title).typo(Type::Headline).text_color(
                                        if supported {
                                            color::ink()
                                        } else {
                                            color::muted()
                                        },
                                    ))
                                    .child(
                                        text(meta)
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::muted()),
                                    )
                                    .child((!supported).then(|| {
                                        text(copy::unsupported)
                                            .typo(Type::Caption)
                                            .text_color(color::muted())
                                    })),
                            )
                            .child(supported.then(|| currency_badge(currency)))
                            .child(
                                (supported && star.is_none())
                                    .then(|| icon(Icon::ChevronRight, 15.0, color::faint())),
                            )
                            .flex_1();
                            view()
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(row)
                                        .child(follow),
                                )
                                .child(show_divider.then(|| hairline(0.0)))
                        })
                    })
                },
            ))
            .child(when(
                move || entries.get().len() > self.limit.get(),
                move || {
                    view().pt_1().child(
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .label(|| copy::copy("Show more", "显示更多").into())
                            .on_press(move || self.limit.update(|n| *n += 16)),
                    )
                },
            ))
    }
}
pub(crate) fn selector_after_close(
    open: Signal<bool>,
    choose: impl Fn(Entry) + Copy + 'static,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    retained_after_close(
        move || open.get().then_some(()),
        move |_| {
            let search = Search::new();
            let close = move || {
                dismiss_keyboard();
                open.set(false);
            };
            task_sheet(
                move || open.get(),
                close,
                || SheetMode::Editor,
                view()
                    .gap_3()
                    .child(crate::ui::sheet::step_header(
                        || copy::title().into(),
                        || false,
                        close,
                    ))
                    .child(search.input()),
                search.results(
                    move |entry| {
                        choose(entry);
                        close();
                    },
                    None,
                ),
                view(),
            )
            .into_element()
        },
        after_close,
    )
}
