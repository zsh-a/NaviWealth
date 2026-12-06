//! Today: what the day adds up to (intake), three vitals, and today's
//! records. Only today: past days are in Records.

mod body;
mod garmin;
mod hero;
mod meal_list;
mod vitals;
mod weight;

pub use body::body_overview;
#[cfg(feature = "extensions")]
pub(crate) use body::{latest_body_day, log_weight, today_body};
pub use garmin::garmin_sheet;
#[cfg(feature = "extensions")]
pub(crate) use hero::today_spending;
pub use meal_list::{meal_title, slot_name};
pub use weight::weight_editor;

use nsh_core::prelude::*;

use crate::{
    data::{clock, settings},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Btn, Icon, Type, Typo, color, icon, space,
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
                .on_scroll(crate::pages::dock::follow_scroll(nav::Tab::Today))
                .child(
                    view()
                        .px(px(space::GUTTER))
                        .pt_safe_area_plus(px(12.0))
                        .pb(move || px(crate::pages::home::dock_top_inset() + 28.0))
                        // Groups breathe more than their parts: 24 pt between the summary
                        // groups, 32 pt before the day's records.
                        .gap_6()
                        .child(crate::pages::home::receding_header(
                            nav::Tab::Today,
                            header(),
                        ))
                        .child(crate::ui::feedback::offline_notice())
                        .child(pending_card())
                        .child(when(first_use, first_use_card).otherwise(move || {
                            view()
                                .gap_6()
                                .child(ritual_card())
                                .child(crate::pages::home::receding_hero(
                                    nav::Tab::Today,
                                    hero::hero(day),
                                ))
                                .child(vitals::vitals(day))
                        }))
                        .children(extension_quick_log())
                        .children(extension_cards())
                        .children(extension_suggestions())
                        .child(when(
                            || !first_use(),
                            move || view().mt_2().child(meal_list::meal_list(day)),
                        ))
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

pub(crate) fn first_use() -> bool {
    !super::records::has_records() && !crate::data::garmin::connected()
}

fn first_use_card() -> impl IntoElement {
    let shortcut = |glyph, name: &'static str, press: fn()| {
        row_button(press)
            .min_h(px(54.0))
            .px(px(space::CARD))
            .gap_3()
            .child(icon(glyph, 18.0, color::INK))
            .child(
                text(name)
                    .typo(Type::Subhead)
                    .text_color(color::INK)
                    .flex_1(),
            )
            .child(icon(Icon::ChevronRight, 15.0, color::MUTED))
    };
    view()
        .gap_4()
        .child(
            card().child(
                crate::ui::feedback::empty_state(Icon::Receipt, || s().empty_today.into())
                    .body(|| copy("Describe or photograph a record. AI prepares a draft for you to confirm.", "说一句话或拍一张照片，AI 会整理成草稿，确认后才保存。").into())
                    .action(
                        Btn::primary()
                            .label(|| copy("Start recording", "开始记录").into())
                            .on_press(|| nav::push(Route::Assistant))
                            .w_full(),
                    ),
            ),
        )
        .child(
            card()
                .overflow_hidden()
                .child(shortcut(
                    Icon::Watch,
                    copy("Connect Garmin", "连接 Garmin"),
                    || nav::push(Route::GarminSettings),
                ))
                .child(crate::ui::surface::hairline(space::CARD))
                .child(
                    row_button(|| nav::push(Route::EditGoal))
                        .min_h(px(54.0))
                        .px(px(space::CARD))
                        .gap_3()
                        .accessibility_label(|| {
                            Some(
                                format!(
                                    "{}, {}",
                                    hero::goal_label(settings::goal()),
                                    copy("edit goal", "修改目标")
                                )
                                .into(),
                            )
                        })
                        .child(icon(Icon::Flame, 18.0, color::INK))
                        .child(
                            text(|| hero::goal_label(settings::goal()))
                                .typo(Type::Subhead)
                                .text_color(color::INK)
                                .flex_1(),
                        )
                        .child(icon(Icon::ChevronRight, 15.0, color::MUTED)),
                )
                .child(crate::ui::surface::hairline(space::CARD))
                .child(
                    shortcut(Icon::Scale, s().tap_to_log, body::log_weight).accessibility_label(
                        || Some(format!("{}, {}", s().body_metrics, s().tap_to_log).into()),
                    ),
                )
                .child(crate::scale::launch_action().map(|launch| {
                    view()
                        .child(crate::ui::surface::hairline(space::CARD))
                        .child(
                            row_button(launch)
                                .min_h(px(54.0))
                                .px(px(space::CARD))
                                .gap_3()
                                .child(icon(Icon::Scale, 18.0, color::INK))
                                .child(
                                    text(crate::scale::launch_label)
                                        .typo(Type::Subhead)
                                        .text_color(color::INK)
                                        .flex_1(),
                                )
                                .child(icon(Icon::ChevronRight, 15.0, color::MUTED)),
                        )
                })),
        )
}

fn extension_quick_log() -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::ext_view::quick_log());
    #[cfg(not(feature = "extensions"))]
    None
}

/// Cards extensions contribute to Today (none without the `extensions` feature).
fn extension_cards() -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::ext_view::slot(navi_extensions::Slot::TodayCards));
    #[cfg(not(feature = "extensions"))]
    None
}

fn extension_suggestions() -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::ext_view::suggestions());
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

/// Today intentionally shows at most two short draft teasers, across all
/// pending drafts. Normalize controls to spaces before exposing the same
/// single-line labels in either Today surface.
pub(crate) fn pending_summary() -> (usize, Vec<String>) {
    let drafts = crate::data::capture::all();
    let names = drafts
        .iter()
        .filter_map(|draft| {
            let name: String = draft
                .input
                .trim()
                .chars()
                .take(14)
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect();
            let name = name.trim();
            (!name.is_empty()).then(|| name.to_owned())
        })
        .take(2)
        .collect();
    (drafts.len(), names)
}

/// A compact glass card while drafts wait (V5): how many, what they are, and that nothing is
/// saved before confirming; it opens them on Records.
fn pending_card() -> impl IntoElement {
    let pending = computed(pending_summary);
    let count = move || pending.with(|(count, _)| *count);
    let names = move || pending.with(|(_, names)| names.join("、"));
    when(
        move || count() > 0,
        move || {
            let label = move || {
                crate::i18n::catalog::copy("{n} to confirm", "{n} 条待确认")
                    .replace("{n}", &count().to_string())
            };
            crate::pages::home::receding_hero(
                nav::Tab::Today,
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
                ),
            )
        },
    )
}

fn last_week(day: crate::domain::meal::Day) -> Vec<crate::domain::meal::Day> {
    crate::domain::review::period_days_starting(
        crate::domain::review::Period::Week,
        day,
        1,
        s().week_start(),
    )
}

/// The last completed locale week is ready for its first native reading.
/// This is a read-only status check (never starts a model or warms the cache).
pub(crate) fn review_ready(day: crate::domain::meal::Day, account_ready: bool) -> bool {
    if !account_ready {
        return false;
    }
    let days = last_week(day);
    let key = super::review_reading::key(crate::domain::review::Period::Week, &days);
    matches!(
        crate::data::review_reading::peek_status(&key),
        crate::data::review_reading::Status::Idle
    )
}

/// The weekly ritual (V5): until last week's reading exists, a quiet card invites it.
fn ritual_card() -> impl IntoElement {
    let last_week = move || last_week(clock::today());
    let span = move || {
        let days = last_week();
        match (days.first(), days.last()) {
            (Some(a), Some(b)) => format!("{} – {}", s().short_date(*a), s().short_date(*b)),
            _ => String::new(),
        }
    };
    when(
        move || review_ready(clock::today(), settings::ready_account().is_some()),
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

#[cfg(feature = "extensions")]
pub(crate) use body::request_delete as request_weight_delete;
