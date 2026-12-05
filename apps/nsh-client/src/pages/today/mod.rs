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

use super::{drafts::drafts_section, home::Sheets};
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
                        .child(hero::hero(day))
                        .child(drafts_section(true))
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
                    text(move || s().long_date(day()))
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                        .number_of_lines(1),
                )
                .child(
                    text(|| s().today)
                        .typo(Type::LargeTitle)
                        .text_color(color::INK)
                        .number_of_lines(1)
                        .role(AccessibilityRole::Header),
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
