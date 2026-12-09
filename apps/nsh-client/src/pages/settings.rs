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
        Icon, Type, Typo, color, compact,
        field::{note, number_input},
        icon,
        segmented::{Segment, pill_segmented},
        space,
        surface::{card, group_label, hairline, inset_hairline},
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
                                .gap(px(20.0))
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
                                        .child(super::settings_connections::search_row()),
                                ))
                                .child(settings_group(
                                    || crate::i18n::catalog::copy("Data & privacy", "数据与隐私"),
                                    card()
                                        .overflow_hidden()
                                        .child(super::settings_backup::backup_row())
                                        .child(row_divider())
                                        .child(super::settings_auto_capture::auto_capture_row())
                                        .child(row_divider())
                                        .child(super::settings_status::data_flow_row()),
                                ))
                                .child(settings_group(
                                    || crate::i18n::catalog::copy("AI & extensions", "AI 与扩展"),
                                    card()
                                        .overflow_hidden()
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
                                        .child(extensions_row())
                                        .child(row_divider())
                                        .child(consent_controls()),
                                ))
                                .children(extension_settings_group())
                                .child(settings_group(
                                    || s().appearance,
                                    appearance_group(),
                                ))
                                .child(settings_group(
                                    || s().settings_about,
                                    view()
                                        .gap_3()
                                        .child(super::settings_updates::updates_section())
                                        .child(view().px_1().gap_2()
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

/// Row separators align with the title, after the shared glyph slot.
const ROW_DIVIDER_INSET: f32 = compact::INSET + compact::GLYPH_SLOT + compact::GAP;

pub(super) fn row_divider() -> impl IntoElement {
    inset_hairline(ROW_DIVIDER_INSET, compact::INSET)
}

/// Light, dark, or the device's choice, paired with curated built-in color themes.
/// Each press applies immediately across both the native shell and extensions.
fn appearance_group() -> impl IntoElement {
    card()
        .p(px(space::CARD))
        .gap_4()
        .child(pill_segmented(
            vec![
                Segment::new(settings::Appearance::System, || {
                    s().appearance_system.into()
                }),
                Segment::new(settings::Appearance::Light, || s().appearance_light.into()),
                Segment::new(settings::Appearance::Dark, || s().appearance_dark.into()),
            ],
            settings::appearance,
            settings::save_appearance,
        ))
        .child(hairline(0.0))
        .child(theme_picker())
}

fn theme_picker() -> impl IntoElement {
    view()
        .gap_3()
        .child(
            text(|| crate::i18n::catalog::copy("Color theme", "主题配色"))
                .typo(Type::Label)
                .text_color(|| crate::ui::theme::active().muted),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(8.0))
                .children(settings::Theme::ALL.into_iter().map(theme_swatch)),
        )
}

fn theme_swatch(choice: settings::Theme) -> impl IntoElement {
    let preview = crate::ui::theme::palette_for(choice);
    let is_selected = move || settings::theme() == choice;
    nsh_base::button()
        .test_id(choice.test_id())
        .accessibility_label(move || Some(choice.label().into()))
        .on_press(move || {
            if settings::theme() != choice {
                haptic(nsh_core::Haptic::Selection);
                settings::save_theme(choice);
            }
        })
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .min_h(px(crate::ui::theme::size::TOUCH))
        .px(px(12.0))
        .py(px(8.0))
        .rounded_full()
        .transition_colors()
        .duration(motion::FAST)
        .bg(move || {
            let p = crate::ui::theme::active();
            if is_selected() {
                p.accent_soft
            } else {
                p.surface_2
            }
        })
        .border(move || px(if is_selected() { 1.5 } else { 0.5 }))
        .border_color(move || {
            let p = crate::ui::theme::active();
            if is_selected() { p.accent } else { p.line }
        })
        .child(
            view()
                .size(px(18.0))
                .rounded_full()
                .bg(preview.canvas)
                .border(px(1.5))
                .border_color(preview.line_strong)
                .items_center()
                .justify_center()
                .child(view().size(px(10.0)).rounded_full().bg(preview.accent)),
        )
        .child(
            text(move || choice.label())
                .typo(Type::Subhead)
                .font_weight(FontWeight::MEDIUM)
                .style_when(is_selected, |s| s.font_weight(FontWeight::SEMIBOLD))
                .text_color(move || {
                    let p = crate::ui::theme::active();
                    if is_selected() { p.accent_ink } else { p.body }
                }),
        )
}

/// Settings navigate through a single row with a trailing, adaptive state.
pub(super) fn entry_list_row(
    glyph: Icon,
    title: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let summary = computed(summary);
    let tint = computed(tint);
    compact::row(press)
        .accessibility_label(move || Some(format!("{}, {}", title(), summary.get()).into()))
        .child(compact::glyph(glyph))
        .child(compact::title_status(
            move || title().to_owned(),
            move || summary.get(),
            move || tint.get(),
        ))
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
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
                .child(view().px(px(space::CARD)).py_4().child(content)),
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
                .gap(px(compact::GAP))
                .min_h(px(compact::ROW))
                .px(px(compact::INSET))
                .py(px(8.0))
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::SURFACE_2))
                .active(|s| s.bg(color::SUNKEN))
                .focus_visible(|s| s.bg(color::SURFACE_2))
                .child(compact::glyph(glyph))
                .child(compact::title_status(
                    move || label().to_owned(),
                    move || summary.get(),
                    move || tint.get(),
                ))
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

/// Extensions declare a Settings slot. The index only lists the available
/// contributions; their native module mounts on the extension detail page.
#[cfg(feature = "extensions")]
fn extension_settings_group() -> Option<AnyElement> {
    use crate::{data::extensions, i18n::catalog::copy};
    use navi_extensions::Slot;
    let owners = computed(|| {
        let status = extensions::management_status();
        let mut rows = extensions::installed()
            .into_iter()
            .filter(|owner| {
                owner.enabled
                    && owner.manifest().slots.contains(&Slot::Settings)
                    && status.running.contains(&owner.manifest().id)
            })
            .map(|owner| (owner.manifest().name.clone(), owner.manifest().id.clone()))
            .collect::<Vec<_>>();
        rows.sort();
        rows
    });
    Some(
        when(
            move || !owners.with(|rows| rows.is_empty()),
            move || {
                dynamic(move || {
                    let mut list = card().overflow_hidden();
                    for (index, (name, id)) in owners.get().into_iter().enumerate() {
                        if index > 0 {
                            list = list.child(row_divider());
                        }
                        let label = name.clone();
                        list =
                            list.child(
                                compact::row(move || nav::push(Route::ExtensionDetail(id.clone())))
                                    .accessibility_label(move || Some(label.clone().into()))
                                    .child(compact::glyph(Icon::Bolt))
                                    .child(view().flex_1().min_w(px(0.0)).child(
                                        text(name).typo(Type::Headline).text_color(color::INK),
                                    ))
                                    .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
                            );
                    }
                    settings_group(|| copy("Extension settings", "扩展设置"), list).into_element()
                })
            },
        )
        .into_element(),
    )
}

#[cfg(not(feature = "extensions"))]
fn extension_settings_group() -> Option<AnyElement> {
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
