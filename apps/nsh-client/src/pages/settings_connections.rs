//! Low-frequency connection details with a single navigation destination per service.
use nsh_base::nav_page;
use nsh_core::{
    element::{AutoCapitalize, NavPage},
    prelude::*,
};

use super::{
    detail_kit,
    parts::{status_bar, top_bar},
    settings::entry_list_row,
};
use crate::{
    data::{assistant, clock, scale, settings},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color,
        field::{field, note, text_input},
        icon,
        surface::card,
        theme::space,
    },
};

pub(super) fn connection_page(
    title: impl Fn() -> &'static str + Copy + 'static,
    body: impl IntoElement,
) -> NavPage {
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(move || title().into(), nav::pop, None))
                .child(
                    scroll()
                        .flex_1()
                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_3()
                                .pb(move || px(safe_area().bottom.0 + 32.0))
                                .gap_4()
                                .child(body),
                        ),
                ),
        )
}

pub(super) fn connection_task_page(
    title: impl Fn() -> &'static str + Copy + 'static,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> NavPage {
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(move || title().into(), back, None))
                .child(
                    scroll()
                        .flex_1()
                        .min_h(px(0.0))
                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .pb_safe_area_plus(px(12.0))
                                .gap_3()
                                .child(body),
                        ),
                )
                .child(footer),
        )
}

pub(super) fn status(
    label: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(view().size(px(8.0)).rounded_full().flex_shrink_0().bg(tint))
        .child(
            text(label)
                .typo(Type::Headline)
                .text_color(tint)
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
        color::POSITIVE
    } else {
        color::MUTED
    }
}

pub(super) fn search_row() -> impl IntoElement {
    entry_list_row(
        Icon::Search,
        || copy("Web search", "网页搜索"),
        search_summary,
        search_tint,
        || nav::push(Route::SearchSettings),
    )
}

pub fn search_page() -> NavPage {
    let key = signal(untracked(assistant::search_key));
    let show = signal(false);
    let error = signal(None::<String>);
    let save = move |raw: &str| {
        key.set(raw.to_owned());
        error.set(assistant::set_search_key(raw).err());
    };
    connection_page(|| copy("Web search", "网页搜索"),
        view().gap_4()
            .child(detail_kit::identity(Icon::Search, "Brave Search".into(), copy("Public web search", "公开网页搜索").into()))
            .child(status(search_summary, search_tint))
            .child(view().flex_row().items_start().gap_2()
                .child(icon(Icon::Lock, 18.0, color::MUTED))
                .child(text(|| copy("Search terms go to Brave. Public pages are treated as untrusted content. Opening a web link does not require a search key.", "搜索词会发送给 Brave；公开网页按不可信内容处理。打开网页链接无需搜索密钥。"))
                    .typo(Type::Subhead).text_color(color::BODY).flex_1()))
            .child(card().p(px(space::CARD)).gap_3()
                .child(field(|| copy("Brave Search API key", "Brave Search API key"),
                    view().flex_row().items_center().gap_2()
                        .child(text_input(key).label(|| copy("Brave Search API key", "Brave Search API key"))
                            .placeholder(|| copy("Optional API key", "可选 API 密钥").to_owned())
                            .masked(move || !show.get()).auto_capitalize(AutoCapitalize::None).auto_correct(false)
                            .on_change(save).flex_1().min_w(px(0.0)))
                        .child(dynamic(move || {
                            let shown = show.get();
                            untracked(|| IconBtn::new(if shown { Icon::EyeOff } else { Icon::Eye },
                                move || if shown { s().hide_key } else { s().show_key }.into())
                                .on_press(move || show.set(!shown)))
                        }))))
                .child(note(move || Some(match error.get().as_deref() {
                    Some("invalid_search_key") => copy("The key contains unsupported characters or is too long.", "密钥包含不支持的字符或过长。"),
                    Some(_) => copy("Could not save the key. Check device storage and try again.", "未能保存密钥，请检查设备存储后重试。"),
                    None => copy("Changes save automatically. The key stays on this device and is excluded from backups.", "修改后自动保存。密钥仅保存在本机，不进入备份。"),
                }.into()), move || error.get().is_some()))
                .child(Btn::ghost().label(|| copy("Clear key", "清除密钥").into())
                    .disabled(move || key.get().is_empty() && !assistant::search_configured())
                    .on_press(move || { dismiss_keyboard(); save(""); })))
    )
}

fn scale_summary() -> String {
    if let Some(saved) = scale::latest_confirmed() {
        format!(
            "{} · {} kg",
            s().short_date(saved.day),
            s().kg(saved.measurement.weight_kg())
        )
    } else {
        copy("No confirmed measurement", "暂无已确认测量").into()
    }
}

pub(super) fn scale_row() -> impl IntoElement {
    entry_list_row(
        Icon::Scale,
        || copy("Smart scale", "体脂秤"),
        scale_summary,
        || color::MUTED,
        || nav::push(Route::ScaleSettings),
    )
}

pub fn scale_page() -> NavPage {
    let launch = crate::scale::launch_action();
    connection_page(|| copy("Smart scale", "体脂秤"), view().gap_4()
        .child(detail_kit::identity(Icon::Scale, copy("Smart scale", "体脂秤").into(), copy("Bluetooth · on demand", "蓝牙 · 按需连接").into()))
        .child(dynamic(|| {
            let last = scale::latest_confirmed();
            let algorithm = crate::scale::algorithm_name(settings::scale_algorithm());
            let last_value = last.as_ref().map(|saved| format!("{} {} · {} kg", s().short_date(saved.day), clock::time_label(saved.measured_at_ms), s().kg(saved.measurement.weight_kg())))
                .unwrap_or_else(|| copy("No confirmed measurement", "暂无已确认测量").into());
            crate::pages::detail_kit::facts(copy("Measurement details", "测量详情"), vec![
                (copy("Connection", "连接").into(), copy("Bluetooth · during measurement", "蓝牙 · 测量时连接").into()),
                (copy("Last measurement", "上次测量").into(), last_value),
                (s().scale_algorithm.into(), algorithm.into()),
            ]).into_element()
        }))
        .child(text(|| copy("Your measurement profile is sent to the scale over Bluetooth; weight and impedance come back. This does not use the internet.", "测量档案通过蓝牙写入体脂秤，体重与阻抗通过蓝牙返回，无需联网。"))
            .typo(Type::Subhead).text_color(color::BODY))
        .child(match launch {
            Some(open) => Btn::primary().label(|| crate::scale::launch_label().into()).on_press(open).into_element(),
            None => text(|| copy("Bluetooth scale support is available in the Android host.", "请在支持蓝牙体脂秤的 Android 版本中测量。"))
                .typo(Type::Subhead).text_color(color::MUTED).into_element(),
        })
        .child(Btn::ghost().label(|| s().body_profile.into()).on_press(super::settings_body::open_body_profile)))
}
