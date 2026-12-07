//! Settings index: related rows share a surface and show their current state.

use nsh_base::{button, collapsible, nav_page};
use nsh_core::{element::NavPage, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    data::settings,
    domain::{
        account::Provider,
        format::{field_number, parse_number},
    },
    i18n::s,
    nav::{self, Route},
    ui::{
        Icon, Type, Typo, color,
        field::{note, number_input},
        icon,
        segmented::{Segment, pill_segmented},
        space,
        surface::{card, group_label, hairline, inset_hairline, row_button},
        theme::motion,
        toggle::bound_switch,
    },
};

/// The settings page.
pub fn settings_page() -> NavPage {
    nav_page()
        .title(|| SharedString::from(s().settings))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(|| s().settings.into(), nav::pop, None))
                .child(
                    scroll()
                        .flex_1()
                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .pb(move || px(safe_area().bottom.0 + 32.0))
                                .gap_6()
                                .child(super::settings_status::status_card())
                                .child(settings_group(
                                    || s().body_and_weight,
                                    card()
                                        .overflow_hidden()
                                        .child(super::settings_body::profile_row()),
                                ))
                                .child(settings_group(
                                    || s().settings_connections,
                                    card()
                                        .overflow_hidden()
                                        .child(model_row())
                                        .child(row_divider())
                                        .child(super::settings_connections::search_row())
                                        .child(row_divider())
                                        .child(super::settings_garmin::garmin_row())
                                        .child(row_divider())
                                        .child(super::settings_connections::scale_row())
                                        .child(row_divider())
                                        .child(super::settings_backup::backup_row())
                                        .child(row_divider())
                                        .child(super::settings_status::data_flow_row()),
                                ))
                                .child(settings_group(
                                    || crate::i18n::catalog::copy("AI & extensions", "AI 与扩展"),
                                    card()
                                        .overflow_hidden()
                                        .child(consent_controls())
                                        .child(row_divider())
                                        .child(entry_list_row(
                                            Icon::Conversation,
                                            || {
                                                crate::i18n::catalog::copy(
                                                    "Saved memories",
                                                    "已保存的记忆",
                                                )
                                            },
                                            || {
                                                let count =
                                                    crate::data::assistant::memory_count();
                                                format!(
                                                    "{count} {}",
                                                    crate::i18n::catalog::copy("memories", "条")
                                                )
                                            },
                                            || color::MUTED,
                                            || nav::push(Route::SavedMemories),
                                        ))
                                        .child(extensions_row()),
                                ))
                                .child(settings_group(
                                    || s().settings_about,
                                    view()
                                        .gap_3()
                                        .child(
                                            view()
                                                .gap_2()
                                                .child(group_label(|| s().appearance))
                                                .child(appearance_group()),
                                        )
                                        .child(super::settings_updates::updates_section())
                                        .child(card().p(px(space::CARD)).gap_2()
                                            .child(text("NaviWealth").typo(Type::Headline).text_color(color::INK))
                                            .child(text(|| crate::i18n::catalog::copy("Personal and local-first. No NaviWealth account, server or sync.", "个人、本地优先 · 无 NaviWealth 账号、服务器或同步。"))
                                                .typo(Type::Subhead).text_color(color::MUTED))),
                                ))
                                .child(keyboard_diagnostics()),
                        ),
                ),
        )
}

fn settings_group(
    title: impl Fn() -> &'static str + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    view().gap_2().child(group_label(title)).child(content)
}

/// Leading inset matching `space::CARD + icon well (36) + gap (12)` so row
/// dividers align cleanly to each row's title text.
const ROW_DIVIDER_INSET: f32 = space::CARD + 36.0 + 12.0;

pub(super) fn row_divider() -> impl IntoElement {
    inset_hairline(ROW_DIVIDER_INSET, space::CARD)
}

/// Light, dark, or the device's choice. Each press applies at once: the
/// root's effect hands the choice to the engine, and it is kept.
fn appearance_group() -> impl IntoElement {
    pill_segmented(
        vec![
            Segment::new(settings::Appearance::System, || {
                s().appearance_system.into()
            }),
            Segment::new(settings::Appearance::Light, || s().appearance_light.into()),
            Segment::new(settings::Appearance::Dark, || s().appearance_dark.into()),
        ],
        settings::appearance,
        settings::save_appearance,
    )
}

/// V5 settings rows share their parent material; the icon well adds its
/// own translucent face and rim, not another backdrop pass.
pub(super) fn icon_well(glyph: Icon) -> impl IntoElement {
    crate::ui::material::glass_card_face(
        view()
            .w(px(36.0))
            .h(px(36.0))
            .rounded_full()
            .flex_shrink_0()
            .items_center()
            .justify_center(),
    )
    .child(icon(glyph, 18.0, color::INK))
}

/// A row that opens another page: 20 pt line icon, name, status-tinted summary,
/// and quiet FAINT chevron.
pub(super) fn entry_list_row(
    glyph: Icon,
    title: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let summary = computed(summary);
    let tint = computed(tint);
    row_button(press)
        .min_h(px(58.0))
        .py(px(11.0))
        .accessibility_label(move || Some(format!("{}, {}", title(), summary.get()).into()))
        .child(icon_well(glyph))
        .child(entry_text(title, move || summary.get(), move || tint.get()))
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

fn has_status_dot(tint: AdaptiveColor) -> bool {
    tint == color::POSITIVE || tint == color::CAUTION || tint == color::DANGER
}

fn entry_text(
    title: impl Fn() -> &'static str + 'static,
    summary: impl Fn() -> String + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(2.0))
        .child(text(title).typo(Type::Headline).text_color(color::INK))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(when(
                    move || has_status_dot(tint()),
                    move || {
                        view()
                            .size(px(6.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(tint)
                            .accessibility_elements_hidden(true)
                    },
                ))
                .child(
                    text(summary)
                        .typo(Type::Subhead)
                        .text_color(tint)
                        .number_of_lines(2)
                        .flex_1()
                        .min_w(px(0.0)),
                ),
        )
}

/// Low-frequency configuration opens in place, retaining entered values.
/// The reveal springs the content's own height; the trigger carries the
/// expanded state for screen readers.
pub(super) fn setting_details(
    glyph: Icon,
    label: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    card().overflow_hidden().child(setting_details_row(
        glyph,
        label,
        summary,
        tint,
        signal(false),
        content,
    ))
}

/// A disclosure inside a shared settings surface.
pub(super) fn setting_details_row(
    glyph: Icon,
    label: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    open: Signal<bool>,
    content: impl IntoElement,
) -> impl IntoElement {
    let summary = computed(summary);
    let tint = computed(tint);
    collapsible()
        .open(move || open.get())
        .reveal(true)
        .content(
            view()
                .child(hairline(space::CARD))
                .child(view().px(px(space::CARD)).py(px(14.0)).child(content)),
        )
        .child(
            button()
                .on_press(move || {
                    dismiss_keyboard();
                    open.update(|v| *v = !*v);
                })
                .accessibility_label(move || Some(format!("{}, {}", label(), summary.get()).into()))
                .expanded(move || Some(open.get()))
                .flex_row()
                .items_center()
                .gap_3()
                .min_h(px(58.0))
                .px(px(space::CARD))
                .py(px(11.0))
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::SURFACE_2))
                .active(|s| s.bg(color::SUNKEN))
                .focus_visible(|s| s.bg(color::SURFACE_2))
                .child(icon_well(glyph))
                .child(entry_text(label, move || summary.get(), move || tint.get()))
                .child(crate::ui::surface::disclosure_chevron(open)),
        )
}

/// The model account has its own explicit-save page.
fn model_row() -> impl IntoElement {
    let summary = move || match settings::ready_account() {
        Some(a) => {
            let provider = match a.provider {
                Provider::Anthropic => s().anthropic,
                Provider::OpenAiCompatible => s().openai_compatible,
                Provider::OpenAiResponses => s().openai_responses,
            };
            format!("{provider} · {}", a.model)
        }
        None => s().not_set_up.to_owned(),
    };
    let tint = move || {
        if settings::ready_account().is_some() {
            color::POSITIVE
        } else {
            color::CAUTION
        }
    };
    entry_list_row(
        Icon::Server,
        || s().vision_model,
        summary,
        tint,
        || nav::push(Route::ModelSettings),
    )
}

#[cfg(feature = "extensions")]
fn extensions_row() -> Option<AnyElement> {
    use crate::i18n::catalog::copy;
    Some(
        view()
            .child(row_divider())
            .child(entry_list_row(
                Icon::Bolt,
                || copy("Extensions", "扩展"),
                || {
                    let running = crate::data::extensions::installed()
                        .iter()
                        .filter(|e| e.enabled)
                        .count();
                    format!("{running} {}", copy("running", "个运行中"))
                },
                || color::MUTED,
                || nav::push(Route::Extensions),
            ))
            .into_element(),
    )
}

#[cfg(not(feature = "extensions"))]
fn extensions_row() -> Option<AnyElement> {
    None
}

fn consent_controls() -> impl IntoElement {
    view()
                .px(px(space::CARD))
                .pt_2()
                .pb_3()
                .gap_1()
                .child(bound_switch(settings::ask_before_send, settings::save_ask_before_send, || {
                    crate::i18n::catalog::copy("Ask before sending messages", "发送消息前询问").into()
                }))
                .child(note(
                    || {
                        Some(
                            crate::i18n::catalog::copy(
                                "Before each conversation message, show its text, photos, local context and destination. You can stop asking within a conversation.",
                                "每条对话消息发送前，列出文字、照片、本地上下文与发送目标。可以在单个对话中停止询问。",
                            )
                            .into(),
                        )
                    },
                    || false,
                ))
}

/// The optional daily goal, kept once it is a goal in range or empty.
pub(super) fn goal() -> impl IntoElement {
    let text_of = signal(
        untracked(settings::goal)
            .map(field_number)
            .unwrap_or_default(),
    );
    let value = move || -> Result<Option<f64>, ()> {
        text_of.with(|text| {
            if text.trim().is_empty() {
                return Ok(None);
            }
            parse_number(text)
                .filter(|value| settings::GOAL_RANGE.contains(value))
                .map(Some)
                .ok_or(())
        })
    };
    effect(move || {
        if let Ok(goal) = value()
            && untracked(settings::goal) != goal
        {
            untracked(|| settings::save_goal(goal));
        }
    });
    // Mid-typing ("2" on the way to "2000") is not an error yet.
    let error = move || {
        value().is_err()
            && text_of.with(|t| {
                t.trim().len() >= 4
                    || parse_number(t).is_none_or(|v| v > *settings::GOAL_RANGE.end())
            })
    };
    setting_details_row(
        Icon::Target,
        || s().daily_goal,
        || {
            settings::goal()
                .map(|goal| format!("{} {}", field_number(goal), s().kcal))
                .unwrap_or_else(|| s().goal_unset.into())
        },
        || color::MUTED,
        signal(false),
        view()
            .gap_3()
            .child(number_input(text_of, || s().kcal, || s().daily_goal))
            .child(note(
                move || {
                    Some(
                        if error() {
                            s().error_goal
                        } else {
                            s().goal_note
                        }
                        .into(),
                    )
                },
                error,
            )),
    )
}

/// Optional single monthly CNY spending budget (Product Scope).
pub(super) fn monthly_budget() -> impl IntoElement {
    use crate::i18n::statement_import::copy;
    let text_of = signal(
        untracked(settings::monthly_budget)
            .map(navi_finance::money::format)
            .unwrap_or_default(),
    );
    let value = move || -> Result<Option<i64>, ()> {
        text_of.with(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            navi_finance::money::parse(trimmed, false)
                .filter(|v| *v > 0 && *v <= 10_000_000_000)
                .map(Some)
                .ok_or(())
        })
    };
    effect(move || {
        if let Ok(budget) = value()
            && untracked(settings::monthly_budget) != budget
        {
            untracked(|| settings::save_monthly_budget(budget));
        }
    });
    let error = move || value().is_err();
    setting_details_row(
        Icon::Wallet,
        || copy("Monthly budget", "月度总预算"),
        || {
            settings::monthly_budget()
                .map(|v| crate::ui::currency::format(v, navi_finance::currency::Currency::CNY))
                .unwrap_or_else(|| s().goal_unset.into())
        },
        || color::MUTED,
        signal(false),
        view()
            .gap_3()
            .child(number_input(
                text_of,
                || "CNY",
                || copy("Monthly budget", "月度总预算"),
            ))
            .child(note(
                move || {
                    Some(
                        if error() {
                            copy("Enter a positive amount.", "请输入正数金额。")
                        } else {
                            copy(
                                "Shown as a pacing bar under monthly spending in Review. Clear to turn off.",
                                "在回顾的月度支出下展示预算进度，清空即关闭。",
                            )
                        }
                        .into(),
                    )
                },
                error,
            )),
    )
}

/// Diagnostic builds only (`NW_DIAG=1`): what showing the keyboard cost, to
/// tell whether the environment reports it once or on every frame, and
/// whether frames came late while it moved. Show it a few times, then read.
fn keyboard_diagnostics() -> Option<impl IntoElement> {
    use crate::{data::keyboard, i18n::catalog::copy};
    keyboard::DIAGNOSTICS.then(|| {
        let line = |label: &'static str, value: Box<dyn Fn(keyboard::Report) -> String>| {
            view()
                .flex_row()
                .justify_between()
                .gap_3()
                .child(text(label).typo(Type::Subhead).text_color(color::MUTED))
                .child(
                    text(move || value(keyboard::current()))
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::INK),
                )
        };
        view()
            .gap_3()
            .child(view().h_3())
            .child(group_label(|| copy("Keyboard diagnostics", "键盘诊断")))
            .child(
                card()
                    .p(px(space::CARD))
                    .gap_2()
                    .child(line(
                        copy("Shows", "弹出次数"),
                        Box::new(|r| r.shows.to_string()),
                    ))
                    .child(line(
                        copy("Height changes", "键盘高度变化"),
                        Box::new(|r| r.keyboard_changes.to_string()),
                    ))
                    .child(line(
                        copy("Window size changes", "窗口尺寸变化"),
                        Box::new(|r| r.window_changes.to_string()),
                    ))
                    .child(line(
                        copy("Safe area changes", "安全区变化"),
                        Box::new(|r| r.inset_changes.to_string()),
                    ))
                    .child(line(
                        copy("Last show: late frames", "上次弹出：迟到帧"),
                        Box::new(|r| format!("{} / {}", r.late, r.frames)),
                    ))
                    .child(line(
                        copy("Worst frame / refresh", "最长帧 / 刷新间隔"),
                        Box::new(|r| format!("{:.0} / {:.1} ms", r.worst_ms, r.refresh_ms)),
                    )),
            )
    })
}
