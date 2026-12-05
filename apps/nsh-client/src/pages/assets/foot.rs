//! Quiet links at the foot of the Assets list groups (V5, in place of Manage): they appear only
//! when relevant — inactive accounts under accounts; the valuation source and closed positions
//! under holdings.

use nsh_core::prelude::*;

use crate::{
    i18n::{catalog::copy, s},
    nav::{self, Route},
    pages::rows::PRESS_BLEED,
    ui::{Icon, Type, Typo, color, icon, radius, surface::row_button},
};

fn link(glyph: Icon, label: String, route: Route) -> AnyElement {
    let name = label.clone();
    row_button(move || nav::push(route.clone()))
        .mx(px(-PRESS_BLEED))
        .px(px(PRESS_BLEED))
        .rounded(px(radius::FIELD))
        .min_h(px(44.0))
        .gap_2()
        .accessibility_label(move || Some(name.clone().into()))
        .child(icon(glyph, 16.0, color::MUTED))
        .child(
            text(label)
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .flex_1(),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
        .into_element()
}

/// Under the accounts: inactive accounts, when any.
pub(super) fn accounts_foot(archived: usize) -> Option<AnyElement> {
    (archived > 0).then(|| {
        link(
            Icon::Archive,
            format!("{} ({archived})", super::lifecycle::archived_title()),
            Route::ArchivedAccounts,
        )
    })
}

/// Under the holdings: where valuations come from (with open holdings or foreign-currency
/// accounts), and closed positions once any exist.
pub(super) fn holdings_foot(open: bool, foreign: bool, price_alerts: usize) -> Option<AnyElement> {
    let closed = crate::pages::holdings::closed_holdings().len();
    let valued = open || foreign;
    if !valued && closed == 0 {
        return None;
    }
    let source = if price_alerts > 0 {
        format!(
            "{} · {price_alerts} {}",
            copy("Valuation source", "估值来源"),
            copy("need a price", "项缺少价格")
        )
    } else {
        copy(
            "Valuation source: closing prices and rates",
            "估值来源：收盘价与汇率",
        )
        .to_owned()
    };
    Some(
        view()
            .children(valued.then(|| link(Icon::Chart, source, Route::PricesAndRates(None))))
            .children((closed > 0).then(|| {
                link(
                    Icon::List,
                    format!("{} ({closed})", s().closed_holdings),
                    Route::ClosedHoldings,
                )
            }))
            .into_element(),
    )
}
