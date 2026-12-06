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
        surface::{HAIRLINE, card, group_label, hairline, inset_hairline, row_button},
        theme::motion,
        toggle::switch_row,
    },
};

/// The settings page.
pub fn settings_page() -> NavPage {
    nav_page()
        .title(|| SharedString::from(s().settings))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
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
                                        .child(super::settings_body::profile_row())
                                        .child(row_divider())
                                        .child(goal())
                                        .child(row_divider())
                                        .child(super::settings_body::goal_weight())
                                        .child(row_divider())
                                        .child(monthly_budget()),
                                ))
                                .child(settings_group(
                                    || s().settings_connections,
                                    view()
                                        .gap_3()
                                        .child(recognition())
                                        .child(
                                            card()
                                                .overflow_hidden()
                                                .child(super::settings_body::scale_row().map(
                                                    |row| view().child(row).child(row_divider()),
                                                ))
                                                .child(super::settings_garmin::garmin_section()),
                                        )
                                        .child(super::settings_backup::backup_row())
                                        .child(super::settings_status::data_flow_row())
                                        .child(cfg!(feature = "extensions").then(|| {
                                            entry_row(
                                                Icon::Bolt,
                                                || crate::i18n::catalog::copy("Extensions", "扩展"),
                                                || {
                                                    crate::i18n::catalog::copy(
                                                        "What each may read and show",
                                                        "每个扩展可读取和显示什么",
                                                    )
                                                    .into()
                                                },
                                                || color::MUTED,
                                                || nav::push(Route::Extensions),
                                            )
                                        })),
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
                                        .child(super::settings_updates::updates_section()),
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

/// Leading inset matching `space::CARD + icon column (24) + gap (12)` so row
/// dividers align cleanly to each row's title text.
const ROW_DIVIDER_INSET: f32 = space::CARD + 24.0 + 12.0;

fn row_divider() -> impl IntoElement {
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

/// A crisp 24 pt leading icon column without a boxed well, matching Assets and
/// Today's flat Instrument row grammar.
pub(super) fn icon_well(glyph: Icon) -> impl IntoElement {
    view()
        .w(px(24.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(icon(glyph, 20.0, color::MUTED))
}

/// A row that opens another page: 20 pt line icon, name, status-tinted summary,
/// and quiet FAINT chevron.
pub(super) fn entry_row(
    glyph: Icon,
    title: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    card()
        .overflow_hidden()
        .child(entry_list_row(glyph, title, summary, tint, press))
}

pub(super) fn entry_list_row(
    glyph: Icon,
    title: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(press)
        .min_h(px(58.0))
        .py(px(11.0))
        .accessibility_label(move || Some(format!("{}, {}", title(), summary()).into()))
        .child(icon_well(glyph))
        .child(entry_text(title, summary, tint))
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
                .accessibility_label(move || Some(format!("{}, {}", label(), summary()).into()))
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
                .child(entry_text(label, summary, tint))
                .child(crate::ui::surface::disclosure_chevron(open)),
        )
}

/// The model account's row (its own page) and asking before each photo.
fn recognition() -> impl IntoElement {
    let account = move || settings::current().account;
    let ask = signal(untracked(|| {
        account().is_none_or(|a| !settings::all_recognition_trusted(&a))
    }));
    // Follows the kept account: a changed account is asked about again.
    effect(move || {
        let asks = account().is_none_or(|a| !settings::all_recognition_trusted(&a));
        if untracked(|| ask.get()) != asks {
            untracked(|| ask.set(asks));
        }
    });
    effect(move || {
        let asks = ask.get();
        if let Some(account) = untracked(account)
            && untracked(|| settings::all_recognition_trusted(&account)) == asks
        {
            untracked(|| settings::set_all_recognition_trusted(&account, !asks));
        }
    });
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
    let ask_send = signal(untracked(settings::ask_before_send));
    effect(move || {
        let on = ask_send.get();
        if untracked(settings::ask_before_send) != on {
            untracked(|| settings::save_ask_before_send(on));
        }
    });
    let search_key = signal(untracked(crate::data::assistant::search_key));
    let show_search_key = signal(false);
    let search_error = signal(None::<String>);
    card()
        .overflow_hidden()
        .child(entry_list_row(
            Icon::Server,
            || s().vision_model,
            summary,
            tint,
            || nav::push(Route::ModelSettings),
        ))
        .child(
            view()
                .border_t(px(HAIRLINE))
                .border_color(color::LINE)
                .child(setting_details_row(
                    Icon::Search,
                    || crate::i18n::catalog::copy("Web search", "网页搜索"),
                    || {
                        if crate::data::assistant::search_configured() {
                            crate::i18n::catalog::copy("Ready", "已就绪").into()
                        } else {
                            s().not_set_up.into()
                        }
                    },
                    || {
                        if crate::data::assistant::search_configured() {
                            color::POSITIVE
                        } else {
                            color::MUTED
                        }
                    },
                    signal(false),
                    view()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    crate::ui::field::text_input(search_key)
                                        .label(|| {
                                            crate::i18n::catalog::copy(
                                                "Brave Search API key",
                                                "Brave Search API key",
                                            )
                                        })
                                        .placeholder(|| {
                                            crate::i18n::catalog::copy(
                                                "Optional Brave Search API key",
                                                "可选 · 填写 Brave Search API key",
                                            )
                                            .to_owned()
                                        })
                                        .masked(move || !show_search_key.get())
                                        .on_change(move |raw: &str| {
                                            search_key.set(raw.to_owned());
                                            search_error.set(
                                                crate::data::assistant::set_search_key(raw).err(),
                                            );
                                        })
                                        .flex_1()
                                        .min_w(px(0.0)),
                                )
                                .child(dynamic(move || {
                                    let shown = show_search_key.get();
                                    untracked(|| {
                                        crate::ui::IconBtn::new(
                                            if shown { Icon::EyeOff } else { Icon::Eye },
                                            move || {
                                                if shown { s().hide_key } else { s().show_key }
                                                    .into()
                                            },
                                        )
                                        .on_press(move || show_search_key.set(!shown))
                                    })
                                })),
                        )
                        .child(note(
                            move || {
                                Some(
                                    search_error
                                        .get()
                                        .map(SharedString::from)
                                        .unwrap_or_else(|| {
                                            crate::i18n::catalog::copy(
                                                "Used by the assistant for public web search. Kept only on this device and excluded from backups.",
                                                "供助手执行公开网页搜索使用，仅保存在本机且不进入备份。",
                                            )
                                            .into()
                                        }),
                                )
                            },
                            move || search_error.get().is_some(),
                        )),
                )),
        )
        .child(
            view()
                .px(px(space::CARD))
                .pt_2()
                .pb_3()
                .gap_1()
                .border_t(px(HAIRLINE))
                .border_color(color::LINE)
                .child(switch_row(ask, || s().ask_each_photo.into()))
                .child(note(|| Some(s().ask_each_photo_note.into()), || false))
                .child(switch_row(ask_send, || {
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
                )),
        )
}

/// The optional daily goal, kept once it is a goal in range or empty.
fn goal() -> impl IntoElement {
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
fn monthly_budget() -> impl IntoElement {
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
