//! Offline listing search shared by the holding task and explicit link flow.
use crate::{
    data::catalog,
    i18n::{catalog as copy, s},
    pages::rows::PRESS_BLEED,
    ui::{
        Btn, Icon, Type, Typo, color,
        field::text_input,
        icon, radius,
        sheet::{initial_focus, retained, task_sheet},
        surface::{HAIRLINE, hairline, row_button},
    },
};
use navi_finance::catalog::Entry;
use nsh_core::prelude::*;
use std::time::Duration;

fn currency_badge(currency: String) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .px_2()
        .py(px(2.0))
        .rounded(px(radius::BADGE))
        .border_curve(BorderCurve::Continuous)
        .bg(color::SURFACE_2)
        .border(px(HAIRLINE))
        .border_color(color::LINE)
        .child(
            text(currency)
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::MUTED),
        )
}

#[derive(Clone, Copy)]
pub struct Search {
    pub query: Signal<String>,
    settled: Signal<String>,
    limit: Signal<usize>,
}
impl Search {
    pub fn new() -> Self {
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
    pub fn input(self) -> impl IntoElement {
        crate::data::tasks::spawn_app(async { catalog::refresh().await });
        set_interval(Duration::from_secs(300), || {
            if lifecycle() == nsh_core::platform::Lifecycle::Active {
                crate::data::tasks::spawn_app(catalog::refresh());
            }
        });
        let focus = initial_focus();
        text_input(self.query)
            .test_id("security-search")
            .label(copy::search)
            .placeholder(copy::search)
            .element_ref(&focus)
    }
    pub fn results(
        self,
        has_local_matches: impl Fn() -> bool + Copy + 'static,
        choose: impl Fn(Entry) + Copy + 'static,
    ) -> impl IntoElement {
        self.results_annotated(has_local_matches, |_| None, choose)
    }
    pub fn results_annotated(
        self,
        has_local_matches: impl Fn() -> bool + Copy + 'static,
        badge_for: impl Fn(&Entry) -> Option<AnyElement> + Copy + 'static,
        choose: impl Fn(Entry) + Copy + 'static,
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
                move || self.settled.get().trim().is_empty() && !has_local_matches(),
                || {
                    view().pt_1().child(
                        text(copy::hint)
                            .typo(Type::Subhead)
                            .text_color(color::MUTED),
                    )
                },
            ))
            .child(when(
                move || {
                    !self.settled.get().trim().is_empty()
                        && entries.get().is_empty()
                        && !has_local_matches()
                },
                || {
                    view().pt_1().child(
                        text(|| {
                            if catalog::available() {
                                copy::empty()
                            } else if catalog::status() == catalog::Status::Failed {
                                copy::copy("Catalog unavailable", "证券目录暂不可用")
                            } else {
                                copy::copy("Loading listings…", "正在载入证券目录…")
                            }
                        })
                        .typo(Type::Body)
                        .text_color(color::MUTED),
                    )
                },
            ))
            .child(when(
                move || has_local_matches() && visible_count.get() > 0,
                || {
                    crate::pages::assets::asset_group_title(|| {
                        copy::copy("Securities catalog", "证券目录")
                    })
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
                            let badge = badge_for(&entry);
                            let chosen = entry.clone();
                            let show_divider = pos + 1 < count;
                            view()
                                .child(
                                    row_button(move || {
                                        if supported {
                                            choose(chosen.clone());
                                        }
                                    })
                                    .accessibility_label(move || {
                                        Some(format!("{name}, {label}").into())
                                    })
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
                                                if supported { color::INK } else { color::MUTED },
                                            ))
                                            .child(
                                                text(meta)
                                                    .typo(Type::Caption)
                                                    .tabular_nums()
                                                    .text_color(color::MUTED),
                                            )
                                            .child((!supported).then(|| {
                                                text(copy::unsupported)
                                                    .typo(Type::Caption)
                                                    .text_color(color::MUTED)
                                            })),
                                    )
                                    .child(badge.or_else(|| {
                                        supported.then(|| currency_badge(currency).into_element())
                                    }))
                                    .child(
                                        supported
                                            .then(|| icon(Icon::ChevronRight, 15.0, color::FAINT)),
                                    ),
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
pub fn search_actions(manual: impl Fn() + Copy + 'static) -> impl IntoElement {
    Btn::ghost()
        .size(crate::ui::Size::Small)
        .label(|| copy::manual().into())
        .on_press(manual)
        .min_h(px(48.0))
        .px_3()
}
pub fn selector(open: Signal<bool>, choose: impl Fn(Entry) + Copy + 'static) -> impl IntoElement {
    retained(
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
                view()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .child(
                                text(copy::title)
                                    .typo(Type::Title)
                                    .text_color(color::INK)
                                    .flex_1(),
                            )
                            .child(Btn::ghost().label(|| s().cancel.into()).on_press(close)),
                    )
                    .child(search.input()),
                search.results(
                    || false,
                    move |entry| {
                        choose(entry);
                        close();
                    },
                ),
                search_actions(close),
            )
            .into_element()
        },
    )
}
