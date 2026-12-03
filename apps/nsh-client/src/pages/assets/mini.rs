//! A quiet overview of the same dated valuations used by Asset changes.
use crate::{domain::meal::Day, ui::color};
use nsh_base::plot::{Curve, Scale, area, line, plot};
use nsh_core::{element::RowAccessor, prelude::*};

pub(super) fn sparkline(history: &super::trend::NetWorthHistory) -> Option<AnyElement> {
    let points = &history.points;
    let first = Day(points.first()?.0);
    let span = Day(points.last()?.0).days_since(first);
    let known: Vec<_> = points.iter().filter_map(|p| p.1).collect();
    if span == 0 || known.is_empty() {
        return None;
    }
    let low = *known.iter().min().unwrap() as f64 / 100.0;
    let high = *known.iter().max().unwrap() as f64 / 100.0;
    let pad = ((high - low) * 0.14).max(1.0);
    // Reserve a tiny right margin so the latest-point marker never clips on the plot edge.
    let x_pad = (f64::from(span) * 0.03).max(0.12);
    let last_day = points.last().filter(|p| p.1.is_some()).map(|p| p.0);
    let last_is_isolated = points
        .split(|p| p.1.is_none())
        .rfind(|run| !run.is_empty())
        .is_some_and(|run| run.len() == 1 && run[0].0 == last_day.unwrap_or(run[0].0));
    Some(
        plot()
            .h(px(44.0))
            .interactive(false)
            .x_scale(Scale::Linear {
                domain: Some([0.0, f64::from(span) + x_pad]),
                reverse: false,
            })
            .y_scale(Scale::Linear {
                domain: Some([low - pad, high + pad]),
                reverse: false,
            })
            .children(
                points
                    .split(|p| p.1.is_none())
                    .filter(|run| !run.is_empty())
                    .flat_map(|run| {
                        let rows = super::trend::segment_rows(run, first);
                        [
                            // A soft accent fade under the line gives the trend
                            // its body without a hard bottom edge.
                            area()
                                .data(Some(rows.clone()))
                                .x(Some(RowAccessor::from("day")))
                                .y1(Some(RowAccessor::from("value")))
                                .y0(Some((low - pad).into()))
                                .curve(Curve::Linear)
                                .background_style(|s| {
                                    s.bg_linear_to_b()
                                        .gradient_from(color::ACCENT.opacity(0.16))
                                        .gradient_to(color::ACCENT.opacity(0.0))
                                })
                                .into_element(),
                            line()
                                .data(Some(rows))
                                .x(Some(RowAccessor::from("day")))
                                .y(Some(RowAccessor::from("value")))
                                .curve(Curve::Linear)
                                .dot(run.len() == 1)
                                .stroke_width(px(1.75))
                                .text_color(color::ACCENT)
                                .into_element(),
                        ]
                    }),
            )
            // The latest valuation, marked where the line ends (avoid double-drawing isolated points).
            .child(
                (!last_is_isolated)
                    .then(|| points.last().filter(|p| p.1.is_some()))
                    .flatten()
                    .map(|last| {
                        line()
                            .data(Some(super::trend::segment_rows(
                                std::slice::from_ref(last),
                                first,
                            )))
                            .x(Some(RowAccessor::from("day")))
                            .y(Some(RowAccessor::from("value")))
                            .dot(true)
                            .stroke_width(px(1.75))
                            .text_color(color::ACCENT)
                    }),
            )
            .into_element(),
    )
}
