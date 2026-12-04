use super::current::{Excluded, Overview};
use super::*;
use crate::{i18n::statement_import::copy, pages::rows::PRESS_BLEED, ui::radius};
use navi_finance::currency::Currency;
use std::rc::Rc;

pub(super) fn net_summary(
    overview: Rc<Overview>,
    history: super::trend::NetWorthHistory,
) -> impl IntoElement {
    let partial = !overview.excluded.is_empty();
    let basis = if overview.has_included_holdings {
        s().valuation_recorded
    } else {
        s().valuation_book
    };
    // A full 30-day comparison when the history reaches back that far, else
    // the change since the first complete valuation; never an invented one.
    let comparison = history.comparison();
    let delta_parts = comparison.map(|(from, to, delta)| {
        let label = if to.days_since(from) == super::trend::TREND_DAYS {
            s().net_change_30d.to_owned()
        } else {
            s().net_change_since(from, from.0.year() != to.0.year())
        };
        let amount = crate::ui::currency::signed(delta, Currency::CNY);
        (label, amount)
    });
    let history_label = delta_parts
        .as_ref()
        .map(|(label, amount)| format!("{}, {label} {amount}", s().asset_history))
        .unwrap_or_else(|| s().asset_history.to_owned());
    let expanded = signal(false);
    let count = overview.at_cost.len();
    let net = &overview.net;
    let stacked = || font_scale() > 1.2 || window().width.0 < 350.0;
    // Net worth is the page's headline figure: flat on the canvas, not in a card.
    view()
        .pt_1()
        .gap_4()
        .child(
            view()
                .gap(px(6.0))
                .child(
                    text(if partial {
                        copy("Known value · CNY", "已折算净资产 · CNY")
                    } else {
                        s().portfolio_net
                    })
                    .typo(Type::Caption)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::MUTED),
                )
                .child(money_hero(net.net, Currency::CNY)),
        )
        .child(
            view()
                .border_t(px(crate::ui::surface::HAIRLINE))
                .border_b(px(crate::ui::surface::HAIRLINE))
                .border_color(color::LINE)
                .flex_row()
                .items_stretch()
                .style_when(stacked, |s| s.flex_col())
                .child(total(
                    if partial {
                        copy("Included assets", "已计入资产")
                    } else {
                        s().total_assets
                    },
                    net.assets,
                    false,
                ))
                .child(
                    view()
                        .w(px(crate::ui::surface::HAIRLINE))
                        .my(px(10.0))
                        .mx(px(12.0))
                        .style_when(stacked, |s| {
                            s.w_full()
                                .h(px(crate::ui::surface::HAIRLINE))
                                .my(px(0.0))
                                .mx(px(0.0))
                        })
                        .bg(color::LINE),
                )
                .child(total(
                    if partial {
                        copy("Included debt", "已计入负债")
                    } else {
                        s().total_debt
                    },
                    net.debt,
                    net.debt == 0 && !partial,
                )),
        )
        .child(super::allocation::ribbon(
            &super::allocation::Allocation::compute(),
        ))
        .children(
            overview
                .excluded
                .iter()
                .map(|(&currency, group)| missing_pair(currency, group)),
        )
        .child((count > 0).then(|| {
            view()
                .child(
                    row_button(move || expanded.update(|v| *v = !*v))
                        .mx(px(-PRESS_BLEED))
                        .px(px(PRESS_BLEED))
                        .min_h(px(48.0))
                        .py_2()
                        .rounded(px(radius::FIELD))
                        .gap_2()
                        .accessibility_label(move || Some(s().cost_holdings(count).into()))
                        .child(
                            text(s().cost_count(count))
                                .typo(Type::Subhead)
                                .text_color(color::CAUTION)
                                .flex_1(),
                        )
                        .child(dynamic(move || {
                            icon(
                                if expanded.get() {
                                    Icon::ChevronDown
                                } else {
                                    Icon::ChevronRight
                                },
                                15.0,
                                color::FAINT,
                            )
                            .into_element()
                        })),
                )
                .child(when(
                    move || expanded.get(),
                    move || {
                        view().test_id("cost-holdings").pl(px(12.0)).children(
                            overview.at_cost.iter().cloned().map(|(id, name)| {
                                row_button(move || nav::push(Route::Holding(id.clone())))
                                    .mx(px(-PRESS_BLEED))
                                    .px(px(PRESS_BLEED))
                                    .rounded(px(radius::FIELD))
                                    .min_h(px(48.0))
                                    .py_2()
                                    .child(
                                        text(name).typo(Type::Body).text_color(color::INK).flex_1(),
                                    )
                                    .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
                            }),
                        )
                    },
                ))
        }))
        .child(
            view().gap_1().child(hairline(0.0)).child(
                row_button(move || {
                    nav::push(Route::AssetHistory {
                        comparison: comparison.map(|(from, to, _)| (from, to)),
                    })
                })
                .accessibility_label(move || Some(history_label.clone().into()))
                .mx(px(-PRESS_BLEED))
                .px(px(PRESS_BLEED))
                .py_2()
                .rounded(px(radius::FIELD))
                .min_h(px(48.0))
                .flex_col()
                .items_stretch()
                .gap_2()
                .child(super::mini::sparkline(&history))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .style_when(stacked, |s| s.flex_col().items_start().gap_1())
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .flex_wrap()
                                .items_baseline()
                                .gap_x(px(6.0))
                                .gap_y(px(2.0))
                                .style_when(stacked, |s| s.w_full().flex_grow(0.0).basis(auto()))
                                .child(match delta_parts {
                                    Some((label, delta)) => view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_baseline()
                                        .gap_x(px(6.0))
                                        .child(
                                            text(delta)
                                                .typo(Type::Subhead)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .tabular_nums()
                                                .text_color(color::INK),
                                        )
                                        .child(
                                            text(label)
                                                .typo(Type::Caption)
                                                .tabular_nums()
                                                .text_color(color::MUTED),
                                        )
                                        .into_element(),
                                    None => text(basis)
                                        .typo(Type::Caption)
                                        .text_color(color::MUTED)
                                        .into_element(),
                                }),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(2.0))
                                .child(
                                    text(|| s().asset_history)
                                        .typo(Type::Subhead)
                                        .text_color(color::MUTED),
                                )
                                .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
                        ),
                ),
            ),
        )
}

fn missing_pair(currency: Currency, group: &Excluded) -> impl IntoElement + use<> {
    let title = s().excluded_currencies(currency.code());
    let count = group.count();
    let details: Vec<_> = if count > 2 {
        vec![s().excluded_count(count)]
    } else {
        group
            .groups()
            .map(|(label, names)| format!("{label} · {}", names.join(copy(", ", "、"))))
            .collect()
    };
    let spoken = format!(
        "{title}, {}, {}",
        details.join(", "),
        copy("View exchange rate", "查看汇率")
    );
    row_button(move || nav::push(Route::ExchangeRate(currency)))
        .mx(px(-PRESS_BLEED))
        .px(px(PRESS_BLEED))
        .py_2()
        .rounded(px(radius::FIELD))
        .min_h(px(48.0))
        .gap_2()
        .accessibility_label(move || Some(spoken.clone().into()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(text(title).typo(Type::Subhead).text_color(color::CAUTION))
                .children(
                    details
                        .into_iter()
                        .map(|line| text(line).typo(Type::Caption).text_color(color::MUTED)),
                ),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

fn total(label: &'static str, value: i64, quiet: bool) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .py(px(12.0))
        .gap(px(4.0))
        .child(
            text(label)
                .typo(Type::Caption)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::MUTED),
        )
        .child(
            text(crate::ui::currency::format(value, Currency::CNY))
                .typo(Type::Figure)
                .number_of_lines(1)
                .shrink_to_fit(0.65)
                .min_w(px(0.0))
                .flex_shrink(1.0_f32)
                .tabular_nums()
                .text_color(if quiet { color::MUTED } else { color::INK }),
        )
}
