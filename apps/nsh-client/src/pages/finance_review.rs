//! Compact spending review and the exact editable rows behind it.
use crate::{
    data::{clock, finance},
    domain::meal::Day,
    i18n::{catalog::copy, s},
    nav::{self, Route},
    pages::rows::PRESS_BLEED,
    ui::{
        Btn, Icon, Type, Typo, chip, color,
        figures::counted,
        icon, radius, space,
        surface::{disclosure_chevron, hairline, row_button, section},
    },
};
use navi_finance::{account::Account, currency::Currency, review};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

/// The currencies the ledger holds, as chips beside the card's title.
fn currency_chips(selected: Signal<Currency>) -> impl IntoElement {
    nsh_base::toggle_group()
        .flex_row()
        .gap_2()
        .children(Currency::ALL.into_iter().map(move |c| {
            chip(
                move || c.code().into(),
                move || selected.get() == c,
                move || selected.set(c),
            )
        }))
}

pub fn spending_section(
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    period: Signal<crate::domain::review::Period>,
) -> impl IntoElement {
    let more = signal(false);
    let selected = signal(Currency::CNY);
    // The card's figure lives above the rebuild boundary so an edited
    // ledger rolls the number instead of jumping it.
    let total = computed(move || {
        let d = days.get();
        let from = d[0];
        let to = Day(d[d.len() - 1].0.min(clock::today().0));
        review::spending_in(
            &finance::transactions_snapshot(),
            from.0,
            to.0,
            selected.get(),
        )
        .total
    });
    let shown = counted(move || total.get() as f64);
    when(
        || !finance::transactions_snapshot().is_empty(),
        move || {
            dynamic(move || {
                let d = days.get();
                let p = before.get();
                let from = d[0];
                let to = Day(d[d.len() - 1].0.min(clock::today().0));
                let full_end = match period.get() {
                    crate::domain::review::Period::Week => from.plus_days(6).0,
                    crate::domain::review::Period::Month => from.0.last_of_month(),
                };
                let previous_to = review::comparison_end(
                    from.0,
                    full_end,
                    p[0].0,
                    p[p.len() - 1].0,
                    clock::today().0,
                );
                let currency = selected.get();
                let entries = finance::transactions_snapshot();
                let current = review::spending_in(&entries, from.0, to.0, currency);
                let previous = review::spending_in(&entries, p[0].0, previous_to, currency);
                let expanded = more.get();
                // One caption: the delta sentence names the compared span
                // instead of a second line under it.
                let mut comparison = s().spending_comparison(
                    current.total,
                    (previous.records > 0).then_some(previous.total),
                    currency,
                );
                if previous.records > 0 {
                    comparison.push_str(&format!(
                        " · {} – {}",
                        s().short_date(p[0]),
                        s().short_date(Day(previous_to))
                    ));
                }
                let total_categories = current.categories.len();
                let remaining = total_categories.saturating_sub(3);
                untracked(move || {
                    section()
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(s().recorded_spending())
                                        .typo(Type::Headline)
                                        .text_color(color::INK)
                                        .flex_1()
                                        .role(AccessibilityRole::Header),
                                )
                                .child(when(
                                    || {
                                        finance::accounts()
                                            .iter()
                                            .any(|a| a.currency() != Currency::CNY)
                                    },
                                    move || currency_chips(selected),
                                )),
                        )
                        .child(if current.records == 0 {
                            text(s().spending_empty())
                                .typo(Type::Subhead)
                                .text_color(color::MUTED)
                                .into_element()
                        } else {
                            view()
                                .gap_3()
                                .child(
                                    view()
                                        .gap(px(2.0))
                                        .child(
                                            row_button(move || {
                                                nav::push(Route::Spending {
                                                    from,
                                                    to,
                                                    category: None,
                                                    currency,
                                                })
                                            })
                                            .mx(px(-PRESS_BLEED))
                                            .px(px(PRESS_BLEED))
                                            .py(px(4.0))
                                            .min_h(px(48.0))
                                            .rounded(px(radius::FIELD))
                                            .gap_2()
                                            .child(
                                                text(move || {
                                                    crate::ui::currency::format(
                                                        shown.get() as i64,
                                                        currency,
                                                    )
                                                })
                                                .typo(Type::Lead)
                                                .tabular_nums()
                                                .text_color(color::INK)
                                                .flex_1(),
                                            )
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(2.0))
                                                    .child(
                                                        text(|| copy("Details", "明细"))
                                                            .typo(Type::Subhead)
                                                            .text_color(color::MUTED),
                                                    )
                                                    .child(icon(
                                                        Icon::ChevronRight,
                                                        15.0,
                                                        color::FAINT,
                                                    )),
                                            ),
                                        )
                                        .child(
                                            text(comparison)
                                                .typo(Type::Caption)
                                                .tabular_nums()
                                                .text_color(color::MUTED),
                                        ),
                                )
                                .child(
                                    view().children(
                                        current
                                            .categories
                                            .into_iter()
                                            .take(if expanded { usize::MAX } else { 3 })
                                            .enumerate()
                                            .map(move |(index, (category, amount))| {
                                                let title = Account::parse(&category)
                                                    .map(|a| super::finance::category_label(&a))
                                                    .unwrap_or_else(|_| category.clone());
                                                let share = if current.total > 0 {
                                                    (amount as f64 / current.total as f64)
                                                        .clamp(0.0, 1.0)
                                                        as f32
                                                } else {
                                                    0.0
                                                };
                                                let pct = if current.total > 0 {
                                                    Some(format!("{:.0}%", share * 100.0))
                                                } else {
                                                    None
                                                };
                                                let fill = color::ALLOCATION
                                                    [index.min(color::ALLOCATION.len() - 1)];
                                                view()
                                                    .child((index > 0).then(|| hairline(0.0)))
                                                    .child(
                                                        row_button(move || {
                                                            nav::push(Route::Spending {
                                                                from,
                                                                to,
                                                                category: Some(category.clone()),
                                                                currency,
                                                            })
                                                        })
                                                        .flex_col()
                                                        .items_stretch()
                                                        .mx(px(-PRESS_BLEED))
                                                        .px(px(PRESS_BLEED))
                                                        .py(px(10.0))
                                                        .min_h(px(52.0))
                                                        .rounded(px(radius::FIELD))
                                                        .gap(px(7.0))
                                                        .child(
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    text(title)
                                                                        .typo(Type::Body)
                                                                        .text_color(color::INK)
                                                                        .flex_1()
                                                                        .min_w(px(0.0)),
                                                                )
                                                                .child(pct.map(|p| {
                                                                    text(p)
                                                                        .typo(Type::Caption)
                                                                        .tabular_nums()
                                                                        .text_color(color::MUTED)
                                                                }))
                                                                .child(
                                                                    text(
                                                                        crate::ui::currency::format(
                                                                            amount, currency,
                                                                        ),
                                                                    )
                                                                    .typo(Type::Subhead)
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .tabular_nums()
                                                                    .text_color(color::INK),
                                                                )
                                                                .child(icon(
                                                                    Icon::ChevronRight,
                                                                    14.0,
                                                                    color::FAINT,
                                                                )),
                                                        )
                                                        .child(
                                                            view()
                                                                .h(px(3.0))
                                                                .flex_row()
                                                                .rounded_full()
                                                                .overflow_hidden()
                                                                .bg(color::TRACK)
                                                                .accessibility_elements_hidden(true)
                                                                .child(
                                                                    view()
                                                                        .h_full()
                                                                        .basis(px(0.0))
                                                                        .flex_grow(share)
                                                                        .rounded_full()
                                                                        .bg(fill),
                                                                )
                                                                .child(
                                                                    view()
                                                                        .h_full()
                                                                        .basis(px(0.0))
                                                                        .flex_grow(1.0 - share),
                                                                ),
                                                        ),
                                                    )
                                            }),
                                    ),
                                )
                                .child((total_categories > 3).then(|| {
                                    row_button(move || more.update(|m| *m = !*m))
                                        .mx(px(-PRESS_BLEED))
                                        .px(px(PRESS_BLEED))
                                        .py(px(6.0))
                                        .min_h(px(48.0))
                                        .rounded(px(radius::FIELD))
                                        .justify_between()
                                        .child(
                                            text(move || {
                                                if more.get() {
                                                    copy("Show fewer", "收起分类").to_owned()
                                                } else {
                                                    format!("{} ({remaining})", s().spending_more())
                                                }
                                            })
                                            .typo(Type::Subhead)
                                            .text_color(color::MUTED),
                                        )
                                        .child(disclosure_chevron(more))
                                }))
                                .into_element()
                        })
                        .child(
                            text(|| s().spending_basis())
                                .typo(Type::Caption)
                                .text_color(color::MUTED),
                        )
                })
            })
        },
    )
}

pub fn spending_page(from: Day, to: Day, category: Option<String>, currency: Currency) -> NavPage {
    let edit = signal(None::<String>);
    let shown = signal(50usize);
    let title = category
        .as_deref()
        .and_then(|c| Account::parse(c).ok())
        .map(|a| super::finance::category_label(&a))
        .unwrap_or_else(|| s().recorded_spending().into());
    nav_page()
        .title(title.clone())
        .header_visible(false)
        .status_bar(super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(super::parts::top_bar(
                    move || title.clone().into(),
                    nav::pop,
                    None,
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pb_safe_area_plus(px(32.0))
                            .gap_3()
                            .child(
                                text(format!("{} – {}", s().short_date(from), s().short_date(to)))
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED),
                            )
                            .child(dynamic(move || {
                                let entries = review::transactions_in(
                                    &finance::transactions(),
                                    from.0,
                                    to.0,
                                    category.as_deref(),
                                    currency,
                                );
                                let more = entries.len() > shown.get();
                                let limit = shown.get();
                                untracked(move || {
                                    view()
                                        .gap_2()
                                        .child(entries.is_empty().then(|| {
                                            text(s().spending_empty())
                                                .typo(Type::Body)
                                                .text_color(color::MUTED)
                                        }))
                                        .children(entries.into_iter().take(limit).map(move |t| {
                                            let id = t.id.clone();
                                            view()
                                                .child(super::finance::transaction_row(
                                                    t,
                                                    super::rows::ICON_COLUMN,
                                                    move || edit.set(Some(id.clone())),
                                                ))
                                                .child(hairline(0.0))
                                        }))
                                        .child(more.then(|| {
                                            Btn::secondary()
                                                .label(|| s().show_earlier.into())
                                                .on_press(move || shown.update(|n| *n += 50))
                                        }))
                                })
                            })),
                    ),
                )
                .child(super::finance::finance_editor(edit)),
        )
}
