//! Today: what the day adds up to (intake), three vitals, and today's
//! records. Only today: past days are in Records.

mod body;
mod garmin;
mod hero;
mod meal_list;
mod vitals;
mod week;
mod weight;

pub use body::body_overview;
pub use garmin::garmin_sheet;
pub use meal_list::{meal_title, slot_name};
pub use week::day_strip;
pub use weight::weight_editor;

use nsh_core::prelude::*;

use super::home::Sheets;
use crate::{
    data::{clock, settings},
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, Size, Type, Typo, color, icon,
        sheet::{bottom_sheet, sheet_header},
        space,
        surface::{card, row_button},
        toolbar::ToolbarIcon,
    },
};

/// The Today tab's content.
pub fn today_tab() -> impl IntoElement {
    let day = clock::today;
    let list = element_ref();
    let seen = stored(untracked(|| nav::retap_count(nav::Tab::Today)));
    effect(move || {
        let count = nav::retap_count(nav::Tab::Today);
        if count != seen.replace(count) {
            list.scroll_to(
                nsh_core::geometry::Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                !untracked(reduce_motion),
            );
        }
    });
    view()
        .flex_1()
        .relative()
        .child(
            scroll()
                .flex_1()
                .element_ref(&list)
                .on_scroll(crate::pages::dock::follow_scroll())
                .child(
                    view()
                        .px(px(space::GUTTER))
                        .pt_safe_area_plus(px(12.0))
                        .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                        // Groups breathe more than their parts: 24 pt between the summary
                        // groups, 32 pt before the day's records.
                        .gap_6()
                        .child(header())
                        // The desktop legacy capture harness keeps its inline draft list.
                        .child(if use_context::<crate::LegacyCaptureMode>().is_some() {
                            super::drafts::drafts_section(true).into_element()
                        } else {
                            pending_card().into_element()
                        })
                        .child(ritual_card())
                        .child(hero::hero(day))
                        .child(vitals::vitals(day))
                        .children(extension_cards())
                        .child(view().mt_2().child(meal_list::meal_list(day)))
                        .child(setup_row()),
                ),
        )
        .child(
            // Soft top status-bar dissolve so scrolled content never collides with system icons.
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(move || px(safe_area().top.0 + 10.0))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .bg_linear_to_b()
                .gradient_from(color::CANVAS.opacity(0.95))
                .gradient_to(color::CANVAS.opacity(0.0)),
        )
}

/// Cards extensions contribute to Today (none without the `extensions` feature).
fn extension_cards() -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::ext_view::slot(navi_extensions::Slot::TodayCards));
    #[cfg(not(feature = "extensions"))]
    None
}

/// Today's date and title, Assistant and Settings.
fn header() -> impl IntoElement {
    let day = clock::today;
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(|| s().today)
                        .typo(Type::LargeTitle)
                        .text_color(color::INK)
                        .number_of_lines(1)
                        .role(AccessibilityRole::Header),
                )
                .child(
                    text(move || s().long_date(day()))
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                        .number_of_lines(1),
                ),
        )
        .child(
            ToolbarIcon::new(Icon::Sliders, || s().settings.into())
                .on_press(|| nav::push(Route::Settings)),
        )
}

/// Shown until a model account can analyze photos.
fn setup_row() -> impl IntoElement {
    when(
        || settings::ready_account().is_none(),
        || {
            card().overflow_hidden().child(
                row_button(|| nav::push(Route::Settings))
                    .min_h(px(52.0))
                    .py_2()
                    .accessibility_label(|| Some(s().setup_title.into()))
                    .child(icon(Icon::Server, 20.0, color::MUTED))
                    .child(
                        text(|| s().setup_title)
                            .flex_1()
                            .typo(Type::Subhead)
                            .text_color(color::BODY),
                    )
                    .child(icon(Icon::ChevronRight, 16.0, color::MUTED)),
            )
        },
    )
}

/// Why photos need an account, from the main action, with both ways on.
pub fn setup_sheet(sheets: Sheets) -> impl IntoElement {
    let open = sheets.setup;
    let manual = move || sheets.manual();
    bottom_sheet(
        move || open.get(),
        move || open.set(false),
        view()
            .gap_5()
            .child(
                view()
                    .gap_2()
                    .child(sheet_header(
                        || s().setup_title.into(),
                        None,
                        || s().close.into(),
                        move || open.set(false),
                    ))
                    .child(
                        text(|| s().setup_body)
                            .typo(Type::Body)
                            .text_color(color::MUTED),
                    ),
            )
            .child(
                view()
                    .gap_3()
                    .child(
                        Btn::primary()
                            .size(Size::Large)
                            .label(|| s().set_up.into())
                            .on_press(move || {
                                open.set(false);
                                nav::push(Route::Settings);
                            }),
                    )
                    .child(
                        Btn::secondary()
                            .size(Size::Large)
                            .label(|| s().add_manually.into())
                            .on_press(move || {
                                open.set(false);
                                manual();
                            }),
                    ),
            ),
    )
}

/// A compact glass card while drafts wait (V5): how many, what they are, and that nothing is
/// saved before confirming; it opens them on Records.
fn pending_card() -> impl IntoElement {
    use crate::data::{capture, pending};
    let count = move || pending::all().len() + capture::all().len();
    let names = move || {
        let mut names: Vec<String> = capture::all()
            .iter()
            .map(|d| d.input.trim().chars().take(14).collect::<String>())
            .filter(|n| !n.is_empty())
            .collect();
        names.extend(pending::all().iter().map(|m| {
            m.title
                .clone()
                .unwrap_or_else(|| slot_name(s(), m.slot).to_owned())
        }));
        names.truncate(2);
        names.join("、")
    };
    when(
        move || count() > 0,
        move || {
            let label = move || {
                crate::i18n::catalog::copy("{n} to confirm", "{n} 条待确认")
                    .replace("{n}", &count().to_string())
            };
            card().overflow_hidden().child(
                row_button(|| {
                    nav::select(nav::Tab::Records);
                })
                .test_id("today-pending")
                .min_h(px(64.0))
                .px(px(space::CARD))
                .gap_3()
                .accessibility_label(move || Some(format!("{}, {}", label(), names()).into()))
                .child(icon(Icon::Photo, 20.0, color::ACCENT_INK))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(text(label).typo(Type::Headline).text_color(color::INK))
                        .child(
                            text(move || {
                                format!(
                                    "{} · {}",
                                    names(),
                                    crate::i18n::catalog::copy(
                                        "saved only after you confirm",
                                        "确认后才会保存"
                                    )
                                )
                            })
                            .typo(Type::Caption)
                            .text_color(color::MUTED)
                            .number_of_lines(1),
                        ),
                )
                .child(
                    text(|| crate::i18n::catalog::copy("Check", "检查"))
                        .typo(Type::Subhead)
                        .text_color(color::MUTED),
                )
                .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
            )
        },
    )
}

/// The weekly ritual (V5): until last week's reading exists, a quiet card invites it.
fn ritual_card() -> impl IntoElement {
    use crate::data::review_reading::{self, Status};
    let last_week = move || {
        crate::domain::review::period_days_starting(
            crate::domain::review::Period::Week,
            clock::today(),
            1,
            s().week_start(),
        )
    };
    let key = move || {
        format!(
            "week-{}",
            last_week()
                .first()
                .map(ToString::to_string)
                .unwrap_or_default()
        )
    };
    let span = move || {
        let days = last_week();
        match (days.first(), days.last()) {
            (Some(a), Some(b)) => format!("{} – {}", s().short_date(*a), s().short_date(*b)),
            _ => String::new(),
        }
    };
    when(
        move || {
            settings::ready_account().is_some()
                && matches!(review_reading::status(&key()), Status::Idle)
        },
        move || {
            card().overflow_hidden().child(
                row_button(|| nav::select(nav::Tab::Review))
                    .test_id("today-ritual")
                    .min_h(px(64.0))
                    .px(px(space::CARD))
                    .gap_3()
                    .child(icon(Icon::Bolt, 20.0, color::ACCENT_INK))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(|| {
                                    crate::i18n::catalog::copy(
                                        "Last week's review is ready",
                                        "上周回顾已就绪",
                                    )
                                })
                                .typo(Type::Headline)
                                .text_color(color::INK),
                            )
                            .child(
                                text(move || {
                                    format!(
                                        "{} {}",
                                        crate::i18n::catalog::copy("Let AI read", "让 AI 读一读"),
                                        span()
                                    )
                                })
                                .typo(Type::Caption)
                                .text_color(color::MUTED)
                                .number_of_lines(1),
                            ),
                    )
                    .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
            )
        },
    )
}
