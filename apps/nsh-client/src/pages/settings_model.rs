//! The owner's own model account: provider, address, model and key. A credential becomes active
//! only through an explicit, validated Save (V5), so a partly typed address or key never does.
//! A field shows its problem once it has text; Test connection checks the typed account and
//! reports a diagnostic code. Photos go to a changed account only after asking again.

use nsh_base::{SelectEntry, SelectItem, nav_page};
use nsh_core::{
    element::{AutoCapitalize, KeyboardType, NavPage},
    prelude::*,
};

use super::parts::{guarded_back, status_bar, task_footer, top_bar};
use crate::{
    data::{settings, vision},
    domain::{
        account::{AccountError, ModelAccount, Provider},
        recognition::Lang,
    },
    i18n::s,
    nav,
    pages::review_failure_copy,
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color,
        field::{field, note, select_input, text_input},
        space,
        surface::card,
    },
};

#[derive(Clone, PartialEq)]
enum Test {
    Idle,
    Testing,
    Passed(String),
    Failed(String),
}

/// The model account page.
pub fn model_page() -> NavPage {
    let account = untracked(settings::current)
        .account
        .unwrap_or_else(|| ModelAccount::new(Provider::Anthropic));
    let provider = signal(account.provider);
    let base_url = signal(account.base_url.clone());
    let model = signal(account.model.clone());
    let api_key = signal(account.api_key.clone());
    let show_key = signal(false);
    let test = signal(Test::Idle);
    let save_error = signal(None::<String>);
    let running = stored(None::<Spawned<()>>);

    let draft = move || ModelAccount {
        provider: provider.get(),
        base_url: base_url.get(),
        model: model.get(),
        api_key: api_key.get(),
    };
    let normalized = move || {
        let typed = draft();
        ModelAccount {
            base_url: typed.normalized_base_url(),
            model: typed.model.trim().to_owned(),
            api_key: typed.api_key.trim().to_owned(),
            ..typed
        }
    };
    let changed = move || settings::current().account.as_ref() != Some(&normalized());
    let initial = stored(untracked(normalized));
    let dirty = move || {
        let value = normalized();
        settings::current().account.as_ref().map_or_else(
            || initial.with(|initial| initial != &value),
            |saved| saved != &value,
        )
    };
    let back = guarded_back(
        dirty,
        || false,
        move || {
            if let Some(task) = running.replace(None) {
                task.cancel();
            }
            nav::pop();
        },
    );
    // A typed change invalidates an earlier test result.
    effect(move || {
        draft();
        untracked(|| {
            if let Some(task) = running.replace(None) {
                task.cancel();
            }
            test.set(Test::Idle);
            save_error.set(None);
        });
    });
    // A problem shows once its field has text (an empty field says nothing
    // until Test connection is pressed).
    let tested = signal(false);
    let has_error = move |error: AccountError, filled: bool| {
        (filled || tested.get()) && draft().validate().contains(&error)
    };
    let url_error = move || has_error(AccountError::BaseUrl, !base_url.with(String::is_empty));
    let model_error = move || has_error(AccountError::Model, !model.with(String::is_empty));
    let key_error = move || has_error(AccountError::ApiKey, !api_key.with(String::is_empty));

    let choose_provider = move |next: Provider| {
        let previous = provider.get_untracked();
        if previous == next {
            return;
        }
        // Defaults follow the provider; what the user typed stays.
        if base_url
            .with_untracked(|url| url.trim().is_empty() || url == previous.default_base_url())
        {
            base_url.set(next.default_base_url().to_owned());
        }
        if model.with_untracked(|m| m.trim().is_empty() || m == previous.default_model()) {
            model.set(next.default_model().to_owned());
        }
        provider.set(next);
    };
    let run_test = move || {
        tested.set(true);
        let account = untracked(draft);
        if !account.is_ready() {
            return;
        }
        if let Some(task) = running.replace(None) {
            task.cancel();
        }
        test.set(Test::Testing);
        running.replace(Some(spawn(async move {
            let result = vision::ping(account.clone()).await;
            if untracked(draft) != account {
                return;
            }
            test.set(match result {
                Ok((model, seconds)) => Test::Passed(s().connected(&model, seconds)),
                Err(failure) => {
                    let (title, body) = review_failure_copy(s(), &failure);
                    let stop = if s().lang == Lang::Zh { "。" } else { ". " };
                    let code = crate::pages::review::failure::diagnostic_code(&failure);
                    let label = crate::i18n::catalog::copy("Code", "代码");
                    Test::Failed(format!("{title}{stop}{body} {label} {code}"))
                }
            });
        })));
    };

    let url = field(
        || s().base_url,
        text_input(base_url)
            .label(|| s().base_url)
            .keyboard_type(KeyboardType::Url)
            .auto_capitalize(AutoCapitalize::None)
            .auto_correct(false)
            .placeholder(move || provider.get().default_base_url().to_owned())
            .style_when(url_error, |s| s.border_color(color::DANGER)),
    )
    .child(note(
        move || url_error().then(|| s().error_url.into()),
        || true,
    ));
    let model_field = field(
        || s().model,
        text_input(model)
            .label(|| s().model)
            .auto_capitalize(AutoCapitalize::None)
            .auto_correct(false)
            .placeholder(|| s().model_placeholder.to_owned())
            .style_when(model_error, |s| s.border_color(color::DANGER)),
    )
    .child(note(
        move || model_error().then(|| s().error_model.into()),
        || true,
    ))
    .child(text(|| crate::i18n::catalog::copy(
        "Photo recording requires image support. Test connection checks the text endpoint, not image capability.",
        "照片记录需要模型支持图片输入。连接测试只校验文字接口，不验证图片能力。"
    )).typo(Type::Caption).text_color(color::MUTED));
    let key = field(
        || s().api_key,
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                text_input(api_key)
                    .label(|| s().api_key)
                    .masked(move || !show_key.get())
                    .auto_capitalize(AutoCapitalize::None)
                    .auto_correct(false)
                    .placeholder(move || {
                        if provider.get().requires_key() {
                            s().key_placeholder.to_owned()
                        } else {
                            s().key_optional.to_owned()
                        }
                    })
                    .style_when(key_error, |s| s.border_color(color::DANGER))
                    .flex_1()
                    .min_w(px(0.0)),
            )
            .child(dynamic(move || {
                let shown = show_key.get();
                untracked(|| {
                    IconBtn::new(if shown { Icon::EyeOff } else { Icon::Eye }, move || {
                        if shown { s().hide_key } else { s().show_key }.into()
                    })
                    .on_press(move || show_key.set(!shown))
                })
            })),
    )
    .child(note(
        move || key_error().then(|| s().error_key.into()),
        key_error,
    ));

    let protocol = field(
        || s().provider,
        select_input(move || provider_label(provider.get()))
            .accessibility_label(move || Some(s().provider.into()))
            .items(move || {
                Provider::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, choice)| {
                        SelectItem::new(index.to_string(), provider_label(choice))
                    })
                    .collect::<Vec<_>>()
            })
            .value(move || {
                Some(SharedString::from(
                    provider_index(provider.get()).to_string(),
                ))
            })
            .on_change(move |value: &Option<SharedString>| {
                if let Some(choice) = value
                    .as_deref()
                    .and_then(|v| v.parse::<usize>().ok())
                    .and_then(|i| Provider::ALL.get(i))
                {
                    choose_provider(*choice);
                }
            })
            .render_item(|entry: &SelectEntry| {
                let choice = Provider::ALL[entry.index as usize];
                view()
                    .gap_1()
                    .child(
                        text(entry.title.clone())
                            .typo(Type::Body)
                            .text_color(color::INK),
                    )
                    .child(
                        text(provider_path(choice))
                            .typo(Type::Caption)
                            .text_color(color::MUTED),
                    )
            }),
    );
    let form = card()
        .p(px(space::CARD))
        .gap_3()
        .child(protocol)
        .child(url)
        .child(model_field)
        .child(key)
        .child(test_row(test, run_test))
        .child(
            text(|| s().key_note)
                .typo(Type::Caption)
                .text_color(color::MUTED),
        );
    let footer = task_footer(
        view()
            .gap_2()
            .child(note(
                move || {
                    changed().then(|| {
                        if settings::ready_account().is_some() {
                            crate::i18n::catalog::copy(
                                "Not saved yet: the app keeps using the saved account until you press Save.",
                                "尚未保存：按下保存之前，应用仍使用已保存的账户。",
                            )
                        } else {
                            crate::i18n::catalog::copy(
                                "Save a valid account to use AI features.",
                                "保存有效账户后即可使用 AI 功能。",
                            )
                        }.into()
                    })
                },
                || false,
            ))
            .child(when(
                move || save_error.get().is_some(),
                move || {
                    text(move || save_error.get().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(color::DANGER)
                },
            ))
            .child(
                Btn::primary()
                    .label(|| crate::i18n::catalog::copy("Save", "保存").into())
                    .disabled(move || !changed() || !draft().is_ready())
                    .on_press(move || {
                        tested.set(true);
                        let account = untracked(normalized);
                        if account.is_ready() {
                            match settings::save_account(account) {
                                Ok(()) => {
                                    dismiss_keyboard();
                                    save_error.set(None);
                                    crate::ui::toast::show_toast(
                                        crate::i18n::catalog::copy(
                                            "Model account saved",
                                            "模型账户已保存",
                                        ),
                                        None,
                                    );
                                }
                                Err(problem) => save_error.set(Some(problem)),
                            }
                        }
                    }),
            ),
    );
    let remove = when(
        || settings::current().account.is_some(),
        move || {
            card().p(px(space::CARD)).gap_2()
            .child(Btn::new(crate::ui::Variant::Danger)
                .label(|| crate::i18n::catalog::copy("Remove model account", "移除模型账户").into())
                .disabled(crate::data::assistant::busy)
                .on_press(move || {
                    spawn(async move {
                        if crate::ui::confirm::destructive(
                            crate::i18n::catalog::copy("Remove model account?", "移除模型账户？"),
                            crate::i18n::catalog::copy("Conversation and AI readings become unavailable until a model is configured again. Saved records and statement import remain available.", "重新配置模型之前，对话与 AI 解读暂不可用。已保存的记录和账单导入不受影响。"),
                            s().cancel, crate::i18n::catalog::copy("Remove", "移除"),
                        ).await {
                            if let Some(task) = running.replace(None) { task.cancel(); }
                            match settings::remove_account() {
                                Ok(()) => nav::pop(),
                                Err(problem) => save_error.set(Some(problem)),
                            }
                        }
                    });
                }))
        },
    );
    let hero = dynamic(move || {
        let state = test.get();
        let draft = draft();
        let saved = settings::ready_account();
        let (status, tint) = match state {
            Test::Testing => (
                crate::i18n::catalog::copy("Testing connection…", "正在测试连接…"),
                color::MUTED,
            ),
            Test::Passed(_) => (
                crate::i18n::catalog::copy("Connection passed", "连接测试通过"),
                color::POSITIVE,
            ),
            Test::Failed(_) => (
                crate::i18n::catalog::copy("Connection failed", "连接失败"),
                color::DANGER,
            ),
            Test::Idle if saved.is_none() => (
                crate::i18n::catalog::copy("Not set up", "未设置"),
                color::MUTED,
            ),
            Test::Idle if changed() => (
                crate::i18n::catalog::copy("Unsaved account changes", "账户修改尚未保存"),
                color::CAUTION,
            ),
            Test::Idle => (
                crate::i18n::catalog::copy("Model configured", "模型已配置"),
                color::POSITIVE,
            ),
        };
        untracked(move || {
            view()
                .gap_2()
                .child(super::detail_kit::identity(
                    Icon::Server,
                    provider_label(draft.provider).into(),
                    draft.model,
                ))
                .child(super::settings_connections::status(
                    move || status.into(),
                    move || tint,
                ))
        })
    });
    nav_page()
        .title(|| SharedString::from(s().vision_model))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(|| s().vision_model.into(), back, None))
                .child(
                    scroll()
                        .flex_1()
                        .min_h(px(0.0))
                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .pb_3()
                                .gap_3()
                                .child(hero)
                                .child(form)
                                .child(dynamic(|| {
                                    settings::ready_account()
                                        .map(|account| untracked(|| capture_preferences(account)))
                                }))
                                .child(remove),
                        ),
                )
                .child(footer),
        )
}

fn provider_index(provider: Provider) -> usize {
    Provider::ALL
        .iter()
        .position(|p| *p == provider)
        .unwrap_or(0)
}

fn provider_label(provider: Provider) -> &'static str {
    match provider {
        Provider::Anthropic => s().anthropic,
        Provider::OpenAiCompatible => s().openai_compatible,
        Provider::OpenAiResponses => s().openai_responses,
    }
}

fn provider_path(provider: Provider) -> &'static str {
    match provider {
        Provider::Anthropic => "/messages",
        Provider::OpenAiCompatible => "/chat/completions",
        Provider::OpenAiResponses => "/responses",
    }
}

fn test_row(test: Signal<Test>, run: impl Fn() + 'static) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            Btn::tonal()
                .size(Size::Small)
                .icon(Icon::Refresh)
                .label(|| s().test_connection.into())
                .busy(move || test.get() == Test::Testing)
                .on_press(run)
                .self_start(),
        )
        .child(dynamic(move || {
            let state = test.get();
            untracked(|| match state {
                Test::Passed(line) => {
                    Some(text(line).typo(Type::Subhead).text_color(color::POSITIVE))
                }
                Test::Failed(line) => {
                    Some(text(line).typo(Type::Subhead).text_color(color::DANGER))
                }
                Test::Idle | Test::Testing => None,
            })
        }))
}

fn capture_preferences(account: ModelAccount) -> impl IntoElement {
    use crate::i18n::capture_options::copy;
    use crate::ui::toggle::bound_switch;
    let account = stored(account);
    let options = move || account.with(|a| settings::capture_options(a));
    card()
        .p(px(space::CARD))
        .gap_2()
        .child(
            text(|| crate::i18n::catalog::copy("Conversation", "对话"))
                .typo(Type::Headline)
                .text_color(color::INK),
        )
        .child(
            text(|| crate::i18n::catalog::copy(
                "Unsent messages and photos stay on this device. They are sent only when you press Send.",
                "未发送的消息和照片保留在本机，只有点击发送才会发送给模型。",
            ))
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .child(
            text(|| crate::i18n::catalog::copy(
                "Submitted text and photos, account context, records read by tools and approved memories may be sent to this exact provider, address and model.",
                "已发送的文字与图片、账户上下文、按需读取的记录和已批准的记忆可发送至这一服务协议、地址和模型。",
            ))
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .child(bound_switch(
            move || options().recent_context,
            move |on| {
                account.with(|a| settings::save_capture_options(a, |o| o.recent_context = on))
            },
            || copy().context.into(),
        ))
        .child(
            text(|| copy().context_note)
                .typo(Type::Caption)
                .text_color(color::MUTED),
        )
}
