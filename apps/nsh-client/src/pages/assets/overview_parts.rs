use super::current::GroupSubtotal;
use super::*;
use crate::pages::rows::{ICON_COLUMN, PRESS_BLEED};

pub(super) fn manage_row(
    label: fn() -> &'static str,
    note: Option<fn() -> &'static str>,
    count: Option<usize>,
    glyph: Icon,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(press)
        .mx(px(-PRESS_BLEED))
        .px(px(PRESS_BLEED))
        .py_2()
        .rounded(px(crate::ui::radius::FIELD))
        .min_h(px(56.0))
        .gap(px(14.0))
        .child(
            view()
                .w(px(ICON_COLUMN))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(glyph, 20.0, color::MUTED)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(text(label).typo(Type::Headline).text_color(color::INK))
                .child(note.map(|note| text(note).typo(Type::Caption).text_color(color::MUTED))),
        )
        .child(count.map(|n| {
            text(n.to_string())
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::MUTED)
        }))
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

/// The name still opens the account when the owner wants to rename it or see its history.
fn new_account_row(account: &Account, glyph: Icon) -> AnyElement {
    let name = crate::ui::currency::account_label(account);
    let detail = account.to_string();
    let check = detail.clone();
    let spoken_action = format!("{name}, {}", opening_action());
    let stack = || font_scale() > 1.2 || window().width.0 < 350.0;
    view()
        .min_h(px(62.0))
        .py(px(6.0))
        .flex_row()
        .items_center()
        .gap_x(px(12.0))
        .style_when(stack, |s| s.flex_col().items_start())
        .child(
            row_button(move || nav::push(Route::Account(detail.clone())))
                .mx(px(-PRESS_BLEED))
                .px(px(PRESS_BLEED))
                .rounded(px(crate::ui::radius::FIELD))
                .min_h(px(48.0))
                .gap(px(14.0))
                .min_w(px(0.0))
                .flex_1()
                .style_when(stack, |s| s.flex_grow(0.0).basis(auto()).w_full())
                .child(
                    view()
                        .w(px(ICON_COLUMN))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .child(icon(glyph, 20.0, color::MUTED)),
                )
                .child(
                    text(name)
                        .flex_1()
                        .typo(Type::Headline)
                        .text_color(color::INK),
                ),
        )
        .child(
            row_button(move || nav::push(Route::AccountCheck(check.clone())))
                .accessibility_label(move || Some(spoken_action.clone().into()))
                .min_h(px(48.0))
                .px_2()
                .mx(px(-8.0))
                .rounded(px(crate::ui::radius::FIELD))
                .style_when(stack, |s| {
                    s.ml(px(crate::pages::rows::text_inset(ICON_COLUMN) - 8.0))
                })
                .child(
                    text(opening_action())
                        .typo(Type::Subhead)
                        .text_color(color::ACCENT_INK),
                ),
        )
        .into_element()
}

pub(super) fn account_group(
    kind: AccountKind,
    accounts: &[Account],
    balances: &std::collections::BTreeMap<Account, i64>,
    checks: &[navi_finance::repository::BalanceCheck],
    archived: &[Account],
    subtotal: &GroupSubtotal,
) -> Option<AnyElement> {
    let mut own: Vec<_> = accounts
        .iter()
        .filter(|a| {
            a.kind() == kind
                && (!archived.contains(a) || balances.get(a).copied().unwrap_or(0) != 0)
        })
        .collect();
    own.sort_by_key(|a| archived.contains(a));
    if own.is_empty() {
        return None;
    }
    let last_index = own.len() - 1;
    Some(
        view()
            .child(asset_group_header(
                if kind == AccountKind::Assets {
                    s().cash_accounts
                } else {
                    s().debt_accounts
                },
                subtotal.display(),
            ))
            .children(own.into_iter().enumerate().map(|(index, a)| {
                let balance = balances.get(a).copied();
                let checked = latest_checked_day(checks, a);
                let inactive = archived.contains(a);
                let glyph = account_icon(a, finance::account_purpose(a));
                let row = if balance.is_none() && checked.is_none() {
                    new_account_row(a, glyph)
                } else {
                    let detail = if inactive {
                        lifecycle::archived_status().into()
                    } else {
                        checked
                            .map(checked_through)
                            .unwrap_or_else(|| s().account_unchecked.into())
                    };
                    let name = crate::ui::currency::account_label(a);
                    let route = a.to_string();
                    let value = assets::displayed(a, balance.unwrap_or(0));
                    let status_tint = if !inactive
                        && checked.is_none()
                        && kind == AccountKind::Assets
                        && value < 0
                    {
                        color::CAUTION
                    } else {
                        color::MUTED
                    };
                    asset_row_detailed(
                        name,
                        crate::ui::currency::format(value, a.currency()),
                        None,
                        detail,
                        inactive || checked.is_none(),
                        status_tint,
                        glyph,
                        move || nav::push(Route::Account(route.clone())),
                    )
                    .into_element()
                };
                view()
                    .child(row)
                    .child((index < last_index).then(asset_divider))
            }))
            .into_element(),
    )
}
