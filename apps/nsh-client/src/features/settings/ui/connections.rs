//! Low-frequency connection details with a single navigation destination per service.
use nsh_core::{
    element::{AutoCapitalize, NavPage},
    prelude::*,
};

use crate::{
    features::{
        assistant,
        settings::ui::{kit as settings_kit, overview::entry_list_row},
    },
    i18n::{catalog::copy, s},
    shell::{components::parts::guarded_back, presentation, presentation::Task},
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color,
        field::{field, note, text_input},
        sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
    },
};

pub(crate) fn connection_task_page(
    title: impl Fn() -> &'static str + Copy + 'static,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> NavPage {
    settings_kit::form_page(title, back, body, footer)
}

pub(crate) fn status(
    label: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            view()
                .size(px(6.0))
                .rounded_full()
                .flex_shrink_0()
                .bg(tint)
                .accessibility_elements_hidden(true),
        )
        .child(
            text(label)
                .typo(Type::Callout)
                .text_color(tint)
                .flex_1()
                .min_w(px(0.0)),
        )
}

fn search_summary() -> String {
    if assistant::search_configured() {
        copy("Configured · Brave", "已配置 · Brave")
    } else {
        s().not_set_up
    }
    .into()
}
fn search_tint() -> AdaptiveColor {
    if assistant::search_configured() {
        color::positive()
    } else {
        color::muted()
    }
}

pub(crate) fn search_row() -> impl IntoElement {
    entry_list_row(
        Icon::Search,
        || copy("Web search", "网页搜索"),
        search_summary,
        search_tint,
        || presentation::present(Task::SearchSettings),
    )
}

/// Shared masked field: no secret is displayed unless the owner reveals it.
pub(crate) fn secure_field<L: Into<SharedString> + 'static>(
    label: impl Fn() -> L + Copy + 'static,
    value: Signal<String>,
    shown: Signal<bool>,
    placeholder: impl Fn() -> String + 'static,
    invalid: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    let label = move || -> SharedString { label().into() };
    field(
        label,
        view()
            .flex_row()
            .items_center()
            .rounded(px(crate::ui::radius::FIELD))
            .border(px(1.0))
            .border_color(color::line_strong())
            .transition_colors()
            .duration(crate::ui::motion::INSTANT)
            .focus_within(|s| s.border_color(color::accent()))
            .style_when(invalid, |style| style.border_color(color::danger()))
            .child(
                text_input(value)
                    .border(px(0.0))
                    .pr_0()
                    .label(label)
                    .masked(move || !shown.get())
                    .auto_capitalize(AutoCapitalize::None)
                    .auto_correct(false)
                    .placeholder(placeholder)
                    .flex_1()
                    .min_w(px(0.0)),
            )
            .child(dynamic(move || {
                let visible = shown.get();
                untracked(|| {
                    IconBtn::new(if visible { Icon::EyeOff } else { Icon::Eye }, move || {
                        if visible { s().hide_key } else { s().show_key }.into()
                    })
                    .on_press(move || shown.set(!visible))
                })
            })),
    )
}

/// A single credential edit uses the same retained task host as other settings.
pub(crate) fn search_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| search_form(open).into_element(),
        closed,
    )
}

fn search_form(open: Signal<bool>) -> impl IntoElement {
    let key = signal(untracked(assistant::search_key));
    let show = signal(false);
    let error = signal(None::<String>);
    let dirty = move || key.with(|value| value.trim() != assistant::search_key());
    let close = move || {
        dismiss_keyboard();
        open.set(false);
    };
    let back = guarded_back(dirty, || false, close);
    effect(move || {
        key.get();
        untracked(|| error.set(None));
    });
    let save = move || {
        if let Err(problem) = assistant::set_search_key(&key.get_untracked()) {
            error.set(Some(problem));
            false
        } else {
            close();
            crate::ui::toast::show_toast(copy("Search settings saved", "搜索设置已保存"), None);
            true
        }
    };
    task_sheet(move || open.get(), back, || SheetMode::Compact,
        sheet_header(|| copy("Web search", "网页搜索").into(), None, || s().close.into(), back),
        view().gap_3()
            .child(status(search_summary, search_tint))
            .child(secure_field(|| copy("Brave Search API key", "Brave Search API key"), key, show,
                || copy("Optional API key", "可选 API 密钥").to_owned(), move || error.get().is_some()))
            .child(note(move || Some(match error.get().as_deref() {
                Some("invalid_search_key") => copy("The key contains unsupported characters or is too long.", "密钥包含不支持的字符或过长。"),
                Some(_) => copy("Could not save the key. Check device storage and try again.", "未能保存密钥，请检查设备存储后重试。"),
                None => copy("The key stays on this device and is excluded from backups.", "密钥仅保存在本机，不进入备份。"),
            }.into()), move || error.get().is_some()))
            .child(when(move || !key.with(String::is_empty), move || {
                Btn::ghost().label(|| copy("Clear key", "清除密钥").into())
                    .on_press(move || { key.set(String::new()); show.set(false); }).self_start()
            }))
            .child(text(|| copy("Search terms go to Brave; the assistant is instructed to exclude private records. Opening links needs no key.", "搜索时关键词会发送至 Brave，助手被要求排除私人记录。打开网页链接无需密钥。"))
                .typo(Type::Subhead).text_color(color::muted())),
        Btn::primary().label(|| copy("Save", "保存").into()).disabled(move || !dirty()).on_save(save))
}
