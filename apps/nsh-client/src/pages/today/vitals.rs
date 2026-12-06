//! Body metrics, followed by two equally sized Garmin summaries.

use nsh_base::button;
use nsh_core::prelude::*;

use crate::{
    data::{clock, garmin, tasks},
    domain::meal::Day,
    i18n::{catalog::copy, s},
    nav::{self, Route},
    pages::home::Sheets,
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        feedback::{shimmer, skeleton},
        figures::{Scale, stat},
        icon, space,
        surface::{HAIRLINE, hairline},
        theme::{motion, radius},
    },
};

pub fn vitals(day: impl Fn() -> Day + Copy + 'static) -> impl IntoElement {
    let sheets = Sheets::get();
    let summary = computed(move || garmin::on(day()));
    let has_garmin =
        move || garmin::connected() || summary.with(|d| d.as_ref().is_some_and(|d| !d.is_empty()));
    let open_garmin = move || {
        if has_garmin() {
            sheets.garmin.set(Some(day()));
        } else {
            nav::push(Route::GarminSettings);
        }
    };
    // Secondary figures lie flat: hairlines above and below, rows aligned
    // with the page gutter (their own inset is the card's, pulled back).
    // V5 (today.png): one row of metric cells under a hairline — the body cell, then Garmin's.
    view()
        .mx(px(-space::CARD))
        .child(hairline(space::CARD))
        .child(
            view()
                .flex_row()
                .items_start()
                // Narrow screens and large text stack the cells so none is squeezed.
                .style_when(
                    || font_scale() > 1.2 || window().width.0 < 380.0,
                    |s| s.flex_col().items_stretch(),
                )
                .child(
                    view()
                        .test_id("body-summary")
                        .flex_1()
                        .min_w(px(0.0))
                        .child(super::body::summary(day)),
                )
                .child(when(has_garmin, move || {
                    view().flex_1().min_w(px(0.0)).child(
                        when(
                            move || {
                                garmin::sync_state() == garmin::SyncState::Syncing
                                    && summary.with(|d| d.as_ref().is_none_or(|d| d.is_empty()))
                            },
                            || {
                                let sweep = shimmer();
                                view()
                                    .gap_2()
                                    .px(px(space::CARD))
                                    .py_3()
                                    .child(
                                        text(|| copy("Syncing Garmin…", "正在同步 Garmin…"))
                                            .typo(Type::Caption)
                                            .text_color(color::MUTED),
                                    )
                                    .child(view().flex_row().gap_3().children((0..2).map(
                                        move |_| {
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap_2()
                                                .child(skeleton(None, 12.0, sweep))
                                                .child(skeleton(None, 26.0, sweep))
                                        },
                                    )))
                            },
                        )
                        .otherwise(move || {
                            view()
                                .test_id("garmin-vitals")
                                .flex_row()
                                .items_stretch()
                                .px(px(space::CARD - 6.0))
                                .py(px(4.0))
                                .style_when(|| font_scale() > 1.2, |s| s.flex_col())
                                .child(tile(
                                    Icon::Moon,
                                    || s().sleep,
                                    move || {
                                        summary.with(|d| {
                                            d.as_ref()
                                                .and_then(|d| d.sleep_seconds)
                                                .map(|v| s().sleep_time(v))
                                        })
                                    },
                                    || "",
                                    move || {
                                        summary
                                            .with(|d| {
                                                d.as_ref()
                                                    .and_then(|d| d.sleep_score)
                                                    .map(|v| s().sleep_score(v))
                                            })
                                            .unwrap_or_default()
                                    },
                                    open_garmin,
                                ))
                                .child(divider())
                                .child(tile(
                                    Icon::Bolt,
                                    || s().body_battery,
                                    move || {
                                        summary.with(|d| {
                                            d.as_ref()
                                                .and_then(|d| d.body_battery_high)
                                                .map(|v| v.to_string())
                                        })
                                    },
                                    || "",
                                    move || {
                                        summary
                                            .with(|d| {
                                                d.as_ref()
                                                    .and_then(|d| d.resting_hr)
                                                    .map(|v| format!("{} {v}", s().resting))
                                            })
                                            .unwrap_or_default()
                                    },
                                    open_garmin,
                                ))
                        }),
                    )
                })),
        )
        .child(sync_problem())
}

fn sync_problem() -> impl IntoElement {
    dynamic(|| {
        let garmin::SyncState::Failed(failure) = garmin::sync_state() else {
            return view().into_element();
        };
        if !network().online() {
            return view().into_element();
        }
        let key_problem = failure == garmin::Failure::KeyRejected;
        let message = match failure {
            garmin::Failure::KeyRejected => s().garmin_key_rejected,
            garmin::Failure::Network => s().garmin_network,
            garmin::Failure::Unreadable => s().garmin_unreadable,
            garmin::Failure::RateLimited => {
                copy("Garmin rate limit reached", "Garmin 请求达到上限")
            }
        };
        let last = garmin::last_sync_ms().map(|ms| {
            format!(
                "{} {}",
                copy("Last sync", "上次同步"),
                s().short_date(clock::day_of(ms))
            )
        });
        crate::ui::surface::card()
            .mx(px(space::CARD))
            .p(px(12.0))
            .gap_1()
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(icon(Icon::Alert, 16.0, color::CAUTION))
                    .child(
                        text(message)
                            .typo(Type::Subhead)
                            .text_color(color::CAUTION)
                            .flex_1(),
                    )
                    .child(
                        Btn::tonal()
                            .size(Size::Small)
                            .label(move || {
                                if key_problem {
                                    copy("Fix", "处理").into()
                                } else {
                                    copy("Retry", "重试").into()
                                }
                            })
                            .on_press(move || {
                                if key_problem {
                                    nav::push(Route::GarminSettings);
                                } else {
                                    tasks::spawn_app(garmin::refresh(true));
                                }
                            }),
                    ),
            )
            .child(last.map(|date| text(date).typo(Type::Caption).text_color(color::MUTED)))
            .into_element()
    })
}

/// A hairline between two vitals.
fn divider() -> impl IntoElement {
    view()
        .w(px(HAIRLINE))
        .my(px(10.0))
        .style_when(
            || font_scale() > 1.2,
            |s| s.w_full().h(px(HAIRLINE)).my(px(2.0)),
        )
        .bg(color::LINE)
}

/// One vital laid flat on the canvas: its name, its figure and a caption.
/// It shades softly while pressed instead of sitting on a card.
fn tile(
    glyph: Icon,
    name: fn() -> &'static str,
    value: impl Fn() -> Option<String> + Copy + 'static,
    unit: fn() -> &'static str,
    caption: impl Fn() -> String + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .on_press(press)
        .flex_1()
        .style_when(|| font_scale() > 1.2, |s| s.flex_grow(0.0).basis(auto()))
        .min_w(px(0.0))
        .px(px(6.0))
        .py(px(8.0))
        .gap(px(6.0))
        .rounded(px(radius::WELL))
        .transition_colors()
        .duration(motion::INSTANT)
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.bg(color::SURFACE_2))
        .accessibility_label(move || {
            let value = value().map_or_else(|| "—".to_owned(), |v| format!("{v} {}", unit()));
            Some(format!("{}, {value}", name()).into())
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(icon(glyph, 15.0, color::MUTED))
                .child(
                    text(name)
                        .typo(Type::Caption)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::MUTED)
                        .number_of_lines(1),
                ),
        )
        .child(stat(value, move || unit().to_owned(), Scale::Tile))
        .child(
            text(caption)
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::MUTED)
                .number_of_lines(2),
        )
}
