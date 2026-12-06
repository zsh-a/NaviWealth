use super::*;
use crate::data::market::PriceSource;

pub fn section(subtotal: Option<String>) -> impl IntoElement {
    dynamic(move || {
        let book = finance::holdings_snapshot();
        let rates = finance::rates_snapshot();
        let day = clock::today();
        let sources = crate::data::market::PriceSources::current();
        let subtotal = subtotal.clone();
        untracked(move || {
            let mut open: Vec<_> = book
                .securities
                .iter()
                .filter_map(|sec| {
                    let p = book.position(sec, day.0).expect("validated holdings");
                    (p.quantity != 0).then_some((sec, p))
                })
                .collect();
            open.sort_by_key(|(sec, p)| {
                let native = p.value.unwrap_or(p.cost);
                let cny = navi_finance::currency::rate_in(&rates, sec.currency(), day.0)
                    .and_then(|r| navi_finance::currency::convert_to_cny(native, r.rate).ok())
                    .unwrap_or(native);
                (std::cmp::Reverse(cny), sec.name.clone())
            });
            let last_index = open.len().saturating_sub(1);
            view()
                .child(super::super::assets::asset_group_header(
                    || s().holdings,
                    subtotal,
                ))
                .children(open.into_iter().enumerate().map(|(index, (sec, p))| {
                    let id = sec.id.clone();
                    // Show price provenance only when manual, stale, or falling back to cost;
                    // fresh automatic quotes stay quiet so unrealized P&L leads cleanly.
                    let (status, show_status, status_tint) = match p.quote.as_ref() {
                        None => (s().unpriced.into(), true, color::CAUTION),
                        Some(q) => {
                            let source = sources.source(q);
                            let manual = matches!(source, Some(PriceSource::Manual));
                            let earlier = sources.is_earlier(q, sec.currency());
                            (
                                quote_caption(q, source, earlier, false),
                                manual || earlier,
                                color::MUTED,
                            )
                        }
                    };
                    let pnl = p
                        .unrealized()
                        .map(|_| unrealized_display(&p, sec.currency()));
                    view()
                        .child(super::super::assets::asset_row_detailed(
                            sec.name.clone(),
                            crate::ui::currency::format(p.value.unwrap_or(p.cost), sec.currency()),
                            pnl,
                            status,
                            show_status,
                            status_tint,
                            Icon::Chart,
                            move || nav::push(Route::Holding(id.clone())),
                        ))
                        .child((index < last_index).then(super::super::assets::asset_divider))
                }))
                .into_element()
        })
    })
}

pub(crate) fn closed_holdings() -> Vec<(jiff::civil::DateTime, Security)> {
    let book = finance::holdings_snapshot();
    let day = clock::today();
    let mut closed: Vec<_> = book
        .securities
        .iter()
        .filter_map(|security| {
            let (position, _) =
                holdings::replay(security, &book.trades, day.0).expect("validated holdings");
            Some((position.closed_at?, security.clone()))
        })
        .collect();
    closed.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    closed
}

fn closed_list() -> AnyElement {
    let closed = closed_holdings();
    if closed.is_empty() {
        return text(|| s().no_closed_holdings)
            .typo(Type::Body)
            .text_color(color::MUTED)
            .into_element();
    }
    let last_index = closed.len() - 1;
    view()
        .children(
            closed
                .into_iter()
                .enumerate()
                .map(|(index, (at, security))| {
                    view()
                        .child(super::super::assets::asset_row(
                            security.name,
                            s().axis_date(Day(at.date()), true),
                            s().holding_closed.into(),
                            false,
                            Icon::Chart,
                            move || nav::push(Route::Holding(security.id.clone())),
                        ))
                        .child((index < last_index).then(super::super::assets::asset_divider))
                }),
        )
        .into_element()
}

pub fn closed_page() -> NavPage {
    nav_page()
        .title(|| s().closed_holdings)
        .header_visible(false)
        .status_bar(crate::pages::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(crate::pages::parts::top_bar(
                    || s().closed_holdings.into(),
                    nav::pop,
                    None,
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(crate::ui::space::GUTTER))
                            .pt_4()
                            .pb_safe_area_plus(px(24.0))
                            .child(dynamic(closed_list)),
                    ),
                ),
        )
}
