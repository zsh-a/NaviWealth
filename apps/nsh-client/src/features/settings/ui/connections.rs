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
        field::{editing_input, form_field, form_picker, inline_field, note, text_input},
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

pub(crate) fn search_row() -> impl IntoElement {
    entry_list_row(
        Icon::Search,
        || copy("Web search", "网页搜索"),
        || {
            let search = assistant::search_config();
            if search.configured() {
                search.label()
            } else {
                String::new()
            }
        },
        color::muted,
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
    form_field(
        label,
        view()
            .flex_row()
            .items_center()
            .child(
                text_input(value)
                    .border(px(0.0))
                    .min_h(px(44.))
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
    .style_when(invalid, |s| s.border_color(color::danger()))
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
    use assistant::search::{Config, Mapping, Provider};
    let saved = untracked(assistant::search_config);
    let provider = signal(saved.provider);
    let endpoint = signal(saved.endpoint);
    let key = signal(saved.key);
    let show = signal(false);
    let error = signal(None::<String>);
    let post = signal(saved.custom.post);
    let query = signal(saved.custom.query);
    let params = signal(saved.custom.params);
    let header = signal(saved.custom.header);
    let results = signal(saved.custom.results);
    let url = signal(saved.custom.url);
    let title = signal(saved.custom.title);
    let snippet = signal(saved.custom.snippet);
    let custom = move || provider.get() == Provider::Custom;
    let draft = move || Config {
        provider: provider.get(),
        endpoint: endpoint.get().trim().into(),
        key: key.get().trim().into(),
        custom: if custom() {
            Mapping {
                post: post.get(),
                query: query.get().trim().into(),
                params: params.get().trim().into(),
                header: header.get().trim().into(),
                results: results.get().trim().into(),
                url: url.get().trim().into(),
                title: title.get().trim().into(),
                snippet: snippet.get().trim().into(),
            }
        } else {
            Mapping::default()
        },
    };
    let dirty = move || draft() != assistant::search_config();
    let close = move || {
        dismiss_keyboard();
        open.set(false);
    };
    let back = guarded_back(dirty, || false, close);
    effect(move || {
        draft();
        untracked(|| error.set(None));
    });
    let save = move || {
        if let Err(problem) = assistant::set_search_config(untracked(draft)) {
            error.set(Some(problem));
            false
        } else {
            close();
            crate::ui::toast::show_toast(copy("Search settings saved", "搜索设置已保存"), None);
            true
        }
    };
    let invalid = move |code: &'static str| error.with(|e| e.as_deref() == Some(code));
    let clear_key = move || {
        key.set(String::new());
        show.set(false);
    };
    let choose = move |next| {
        if next != provider.get_untracked() {
            clear_key();
            endpoint.set(String::new());
            provider.set(next);
        }
    };
    let service = settings_kit::form_group()
        .child(form_picker(
            || copy("Search provider", "搜索服务"),
            Provider::ALL,
            move || provider.get(),
            |v| v.name().into(),
            choose,
        ))
        .child(when(
            move || provider.get().needs_endpoint(),
            move || {
                form_field(
                    || s().base_url,
                    editing_input(endpoint, move |_| clear_key())
                        .label(|| s().base_url)
                        .placeholder("https://example.com/search")
                        .keyboard_type(nsh_core::element::KeyboardType::Url)
                        .auto_capitalize(AutoCapitalize::None)
                        .auto_correct(false)
                        .border(px(0.))
                        .min_h(px(44.)),
                )
                .style_when(
                    move || invalid("invalid_search_url"),
                    |s| s.border_color(color::danger()),
                )
            },
        ))
        .child(note(
            move || {
                (provider.get() == Provider::SearXNG).then(|| {
                    copy(
                        "Use the full /search URL of an instance with JSON enabled.",
                        "填写完整的 /search 地址，实例需启用 JSON 格式。",
                    )
                    .into()
                })
            },
            || false,
        ))
        .child(secure_field(
            || s().api_key,
            key,
            show,
            move || {
                if provider.get().needs_endpoint() {
                    copy("Optional", "可选").into()
                } else {
                    s().key_placeholder.into()
                }
            },
            move || invalid("invalid_search_key"),
        ));
    let mapping = when(custom, move || {
        let field = |label: fn() -> &'static str, value: Signal<String>| {
            inline_field(
                label,
                text_input(value)
                    .auto_capitalize(AutoCapitalize::None)
                    .auto_correct(false),
                None,
            )
        };
        let missing = move |field: Signal<String>| {
            invalid("invalid_search_mapping") && field.with(|s| s.trim().is_empty())
        };
        view().gap_3()
            .child(settings_kit::form_section(||copy("Request","请求"),view()
                .child(form_picker(||copy("Method","请求方式"),[false,true],move||post.get(),
                    |v|if v{"POST JSON".into()}else{"GET".into()},move|v|post.set(v)))
                .child(field(||copy("Query field","搜索词字段"),query).style_when(move || missing(query), |s| s.border_color(color::danger())))
                .child(field(||copy("Key header","密钥请求头"),header).style_when(move || invalid("invalid_search_header"), |s| s.border_color(color::danger())))
                .child(form_field(||copy("Extra parameters (JSON)","附加参数（JSON）"),
                    text_input(params).label(||copy("Extra parameters (JSON)","附加参数（JSON）"))
                    .placeholder(r#"{"limit":5}"#).auto_capitalize(AutoCapitalize::None).auto_correct(false)
                    .border(px(0.)).min_h(px(44.))).style_when(move || invalid("invalid_search_params"), |s| s.border_color(color::danger())))))
            .child(text(||copy(
                "Authorization uses Bearer. Other headers send the key as entered.",
                "Authorization 自动添加 Bearer 前缀，其他请求头直接使用密钥。"
            )).typo(Type::Subhead).text_color(color::muted()))
            .child(settings_kit::form_section(||copy("Results","返回结果"),view()
                .child(field(||copy("List path","列表路径"),results))
                .child(field(||copy("URL field","链接字段"),url).style_when(move || missing(url), |s| s.border_color(color::danger())))
                .child(field(||copy("Title field","标题字段"),title))
                .child(field(||copy("Snippet field","摘要字段"),snippet))))
            .child(text(||copy("Use dots for nested fields, e.g. data.items. Leave the list path empty for a root array.",
                "嵌套字段用点分隔，如 data.items。直接返回数组时，列表路径留空。"))
                .typo(Type::Subhead).text_color(color::muted()))
    });
    let body = view()
        .gap_3()
        .child(service)
        .child(when(
            move || !key.with(String::is_empty),
            move || {
                Btn::ghost()
                    .label(|| copy("Clear key", "清除密钥").into())
                    .on_press(clear_key)
                    .self_start()
            },
        ))
        .child(
            text(move || {
                copy(
                    "Search terms go to the selected service. The key is excluded from backups.",
                    "搜索词会发送给所选服务。密钥仅保存在本机，不进入备份。",
                )
            })
            .typo(Type::Subhead)
            .text_color(color::muted()),
        )
        .child(mapping)
        .child(when(
            move || provider.get().needs_endpoint(),
            move || {
                Btn::ghost()
                    .label(|| copy("Disable search", "停用搜索").into())
                    .on_press(move || choose(Provider::Brave))
                    .self_start()
            },
        ));
    let footer = view()
        .gap_2()
        .child(note(
            move || {
                error.get().map(|problem| {
                    match problem.as_str() {
                        "invalid_search_url" => copy(
                            "Enter an HTTPS URL without credentials, parameters or fragments.",
                            "请输入不含凭据、参数和片段的 HTTPS 地址。",
                        ),
                        "invalid_search_mapping" if query.with(|q| q.trim().is_empty()) => {
                            copy("Enter the query field name.", "请填写搜索词字段名称。")
                        }
                        "invalid_search_mapping" => {
                            copy("Enter the URL field name.", "请填写链接字段名称。")
                        }
                        "invalid_search_header" => {
                            copy("Check the API key header name.", "请检查密钥请求头名称。")
                        }
                        "invalid_search_params" => copy(
                            "Use a JSON object. GET requires simple values.",
                            "请填写 JSON 对象，GET 参数不支持嵌套。",
                        ),
                        "invalid_search_key" => copy("Check the API key.", "请检查 API 密钥。"),
                        _ => copy("Could not save search settings.", "未能保存搜索设置。"),
                    }
                    .into()
                })
            },
            || true,
        ))
        .child(
            Btn::primary()
                .label(|| copy("Save", "保存").into())
                .disabled(move || !dirty())
                .on_save(save),
        );
    task_sheet(
        move || open.get(),
        back,
        move || {
            if custom() {
                SheetMode::Editor
            } else {
                SheetMode::Compact
            }
        },
        sheet_header(
            || copy("Web search", "网页搜索").into(),
            None,
            || s().close.into(),
            back,
        ),
        body,
        footer,
    )
}
