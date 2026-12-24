//! Manage saved model profiles and their shared default. Credentials change only
//! through explicit, validated Save, and activation is a separate choice.
//! A field shows its problem once it has text; Test model checks the typed account and
//! reports a diagnostic code. Photos go to a changed account only after asking again.

use nsh_base::SelectItem;
use nsh_core::{
    element::{AutoCapitalize, KeyboardType, NavPage},
    prelude::*,
};

use crate::{
    features::{
        models::{
            profile::{AccountError, ModelAccount, Provider},
            vision,
        },
        settings::{
            preferences as settings,
            ui::{
                connections::{secure_field, status},
                kit as settings_kit,
                overview::row_divider,
            },
        },
    },
    i18n::{catalog::copy, model_failure::failure_copy, s},
    shell::{
        components::parts::{guarded_back, task_footer},
        nav,
        nav::Route,
    },
    ui::{
        Btn, Icon, IconBtn, Size, Type, Typo, color, compact,
        field::{form_field, form_picker, inline_field, note, select_surface, text_input},
        icon,
    },
};
use navi_health::recognition::Lang;

#[derive(Clone, PartialEq)]
enum Test {
    Idle,
    Testing,
    Passed(String),
    Unverified(String),
    Failed(String),
}

/// The model manager: one saved default serves the Agent and the other owner
/// initiated model tasks, regardless of where that default is selected.
const WINDOW_CHOICES: [&str; 7] = ["32K", "64K", "128K", "256K", "512K", "1M", "custom"];

fn window_title(choice: &str) -> SharedString {
    match choice {
        "256K" => copy("256K (default)", "256K（默认）").into(),
        "custom" => copy("Custom", "自定义").into(),
        value => value.to_owned().into(),
    }
}

fn parse_window(input: &str) -> Option<u64> {
    let input = input.trim();
    let (digits, multiplier) = if let Some(k) = input.strip_suffix(['k', 'K']) {
        (k, 1024)
    } else if let Some(m) = input.strip_suffix(['m', 'M']) {
        (m, 1024 * 1024)
    } else {
        (input, 1)
    };
    digits
        .trim_end()
        .parse::<u64>()
        .ok()?
        .checked_mul(multiplier)
}

pub fn model_page() -> NavPage {
    if untracked(settings::model_profiles).is_empty() {
        return model_editor(nav::ModelEditor::New);
    }
    let error = signal(None::<String>);
    settings_kit::page(
        || s().vision_model,
        view()
            .gap_4()
            .child(dynamic(move || {
                let profiles = settings::model_profiles();
                let active = settings::active_model_id();
                let mut rows = view().overflow_hidden();
                for (index, profile) in profiles.into_iter().enumerate() {
                    let selected = active.as_ref() == Some(&profile.id);
                    if index > 0 {
                        rows = rows.child(row_divider());
                    }
                    rows = rows.child(profile_row(profile, selected, error));
                }
                let add = Btn::secondary()
                    .icon(Icon::Plus)
                    .label(|| copy("Add model", "添加模型").into())
                    .on_press(move || {
                        error.set(None);
                        nav::push(Route::ModelProfileEdit(nav::ModelEditor::New));
                    });
                view()
                    .gap_3()
                    .child(crate::ui::surface::group().child(rows))
                    .child(add)
                    .into_element()
            }))
            .child(when(settings::model_switch_blocked, || {
                text(|| {
                    copy(
                        "Wait for the current AI task to finish before switching models.",
                        "当前 AI 任务结束后即可切换模型。",
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::muted())
            }))
            .child(note(move || error.get().map(Into::into), || true)),
    )
}

fn profile_row(
    profile: settings::ModelProfile,
    selected: bool,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let ready = profile.is_ready();
    let id = profile.id.clone();
    let use_id = profile.id.clone();
    let name = profile.name.clone();
    let use_name = profile.name.clone();
    let detail = if profile.name == profile.account.model {
        profile.account.host()
    } else {
        format!("{} · {}", profile.account.model, profile.account.host())
    };
    let stacked = || font_scale() > 1.2 || window().width.0 / font_scale() < 350.0;
    view()
        .test_id(&format!("model-profile-{}", profile.id))
        .flex_row()
        .items_center()
        .style_when(stacked, |s| s.flex_col().items_stretch())
        .child(
            compact::row(move || {
                error.set(None);
                nav::push(Route::ModelProfileEdit(nav::ModelEditor::Edit(id.clone())));
            })
            .accessibility_label(move || {
                Some(format!("{} {name}", copy("Edit model", "编辑模型")).into())
            })
            .style_when(move || !stacked(), |s| s.flex_1())
            .min_w(px(0.0))
            .child(compact::glyph(Icon::Assistant))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap_1()
                    .child(text(profile.name).typo(Type::Body).text_color(color::ink()))
                    .child(text(detail).typo(Type::Subhead).text_color(color::muted()))
                    .child(selected.then(|| {
                        view()
                            .flex_row()
                            .gap_1()
                            .items_center()
                            .child(icon(Icon::Check, 14.0, color::positive()))
                            .child(
                                text(|| copy("Current default", "当前默认"))
                                    .typo(Type::Caption)
                                    .text_color(color::positive()),
                            )
                    }))
                    .child((!ready).then(|| {
                        text(|| copy("Needs setup", "需完善"))
                            .typo(Type::Caption)
                            .text_color(color::caution())
                    })),
            )
            .child(icon(Icon::ChevronRight, 15.0, color::faint())),
        )
        .child((!selected).then(|| {
            view()
                .pr_3()
                .py_1()
                .style_when(stacked, |s| s.self_end())
                .child(
                    Btn::tonal()
                        .size(Size::Small)
                        .label(|| copy("Use", "使用").into())
                        .disabled(move || !ready || settings::model_switch_blocked())
                        .on_press(move || {
                            error.set(settings::select_model(&use_id).err());
                            if error.get_untracked().is_none() {
                                crate::ui::haptics::selection();
                            }
                        })
                        .accessibility_label(move || {
                            Some(format!("{} {use_name}", copy("Use", "使用")).into())
                        }),
                )
        }))
}

/// Add or edit one profile. Saving a new profile selects it only when it is
/// the first; editing or testing an inactive profile does not switch models.
pub fn model_editor(mode: nav::ModelEditor) -> NavPage {
    use nav::ModelEditor;
    let duplicate = matches!(mode, ModelEditor::Copy(_));
    let id = match mode {
        ModelEditor::New => None,
        ModelEditor::Edit(id) | ModelEditor::Copy(id) => Some(id),
    };
    let profile = id
        .as_deref()
        .and_then(|id| untracked(|| settings::model_profile(id)));
    if id.is_some() && profile.is_none() {
        return settings_kit::page(
            || copy("Edit model", "编辑模型"),
            text(|| copy("This model was removed.", "此模型已移除。"))
                .typo(Type::Body)
                .text_color(color::muted()),
        );
    }
    let mut account = profile
        .as_ref()
        .map(|p| p.account.clone())
        .unwrap_or_else(|| ModelAccount::new(Provider::Anthropic));
    // Duplicating a profile must never carry credentials to another endpoint.
    if duplicate {
        account.api_key.clear();
    }
    let name = signal(
        profile
            .filter(|_| !duplicate)
            .as_ref()
            .map(|p| {
                if p.name == account.model {
                    String::new()
                } else {
                    p.name.clone()
                }
            })
            .unwrap_or_default(),
    );
    let editing = signal(id.filter(|_| !duplicate));
    let saved = move || editing.with(|id| id.as_deref().and_then(settings::model_profile));
    let active = move || {
        editing
            .get()
            .is_some_and(|id| settings::active_model_id().as_ref() == Some(&id))
    };
    let blocked = move || {
        settings::model_switch_blocked()
            && (active() || (editing.get().is_none() && settings::active_model_id().is_none()))
    };
    let provider = signal(account.provider);
    let base_url = signal(account.base_url.clone());
    let model = signal(account.model.clone());
    let window_choice = signal(match account.context_window {
        None => "256K",
        Some(tokens) => WINDOW_CHOICES
            .into_iter()
            .find(|choice| parse_window(choice) == Some(tokens))
            .unwrap_or("custom"),
    });
    let custom_window = signal(
        account
            .context_window
            .map(|n| {
                if n.is_multiple_of(1024) {
                    format!("{}K", n / 1024)
                } else {
                    n.to_string()
                }
            })
            .unwrap_or_default(),
    );
    let api_key = signal(account.api_key.clone());
    // Never carry an existing key to a different server, including when
    // switching protocols replaces the default URL. Path edits keep the key.
    let origin =
        move || base_url.with(|url| url::Url::parse(url.trim()).ok().map(|url| url.origin()));
    let previous_origin = stored(untracked(origin));
    effect(move || {
        let next = origin();
        if previous_origin.replace(next.clone()) != next
            && !api_key.with_untracked(String::is_empty)
        {
            api_key.set(String::new());
        }
    });
    let show_key = signal(false);
    let test = signal(Test::Idle);
    let save_error = signal(None::<String>);
    let running = stored(None::<Spawned<()>>);

    let draft = move || ModelAccount {
        provider: provider.get(),
        base_url: base_url.get(),
        model: model.get(),
        context_window: match window_choice.get() {
            "256K" => account
                .context_window
                .filter(|n| *n == navi_assistant::DEFAULT_CONTEXT_WINDOW),
            "custom" => {
                custom_window.with(|v| (!v.trim().is_empty()).then(|| parse_window(v).unwrap_or(0)))
            }
            value => parse_window(value),
        },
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
    let normalized_name = move || {
        name.with(|name| {
            if name.trim().is_empty() {
                normalized().model
            } else {
                name.trim().to_owned()
            }
        })
    };
    let changed = move || {
        saved().is_none_or(|p| {
            !p.is_ready() || p.account != normalized() || p.name != normalized_name()
        })
    };
    let initial = stored(untracked(|| (normalized(), normalized_name())));
    let dirty = move || {
        saved().map_or_else(
            || {
                initial.with(|(account, label)| {
                    *account != normalized() || *label != normalized_name()
                })
            },
            |p| p.account != normalized() || p.name != normalized_name(),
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
        name.get();
        untracked(|| {
            if let Some(task) = running.replace(None) {
                task.cancel();
            }
            test.set(Test::Idle);
            save_error.set(None);
        });
    });
    // A problem shows once its field has text (an empty field says nothing
    // until Test model is pressed).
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
            let result = vision::check_model(account.clone()).await;
            if untracked(draft) != account {
                return;
            }
            test.set(match result {
                Ok(vision::ModelCheck::Verified(seconds)) => {
                    crate::ui::haptics::outcome(true);
                    Test::Passed(s().model_verified(seconds))
                }
                Ok(vision::ModelCheck::Different(actual)) => {
                    let requested = account.model.trim();
                    Test::Unverified(if s().lang == Lang::Zh {
                        format!("工具调用正常，但请求的是 {requested}，服务返回了 {actual}。请确认是否为模型别名。")
                    } else {
                        format!("Tool call succeeded, but you requested {requested} and the service returned {actual}. Check whether this is an alias.")
                    })
                }
                Ok(vision::ModelCheck::Unreported) => Test::Unverified(copy(
                    "Tool call succeeded. No model ID was available to verify.",
                    "工具调用正常，但未获取到模型 ID，无法核实实际使用的模型。",
                ).into()),
                Err(failure) => {
                    crate::ui::haptics::outcome(false);
                    let (title, body) = failure_copy(s(), &failure);
                    let stop = if s().lang == Lang::Zh { "。" } else { ". " };
                    Test::Failed(format!("{title}{stop}{body}"))
                }
            });
        })));
    };

    let url = form_field(
        || s().base_url,
        text_input(base_url)
            .border(px(0.))
            .min_h(px(44.))
            .label(|| s().base_url)
            .keyboard_type(KeyboardType::Url)
            .auto_capitalize(AutoCapitalize::None)
            .auto_correct(false)
            .placeholder(move || provider.get().default_base_url().to_owned()),
    )
    .style_when(url_error, |s| s.border_color(color::danger()))
    .child(note(
        move || url_error().then(|| s().error_url.into()),
        || true,
    ));
    let model_field = form_field(
        || s().model,
        view()
            .flex_row()
            .items_center()
            .child(
                text_input(model)
                    .border(px(0.))
                    .min_h(px(44.))
                    .flex_1()
                    .min_w(px(0.))
                    .label(|| s().model)
                    .auto_capitalize(AutoCapitalize::None)
                    .auto_correct(false)
                    .placeholder(|| s().model_placeholder.to_owned()),
            )
            .child(model_picker(model, normalized)),
    )
    .style_when(model_error, |s| s.border_color(color::danger()))
    .child(note(
        move || model_error().then(|| s().error_model.into()),
        || true,
    ));
    let window_label = || copy("Context window", "上下文窗口");
    let window_error = move || draft().validate().contains(&AccountError::ContextWindow);
    let window_picker = form_picker(
        window_label,
        WINDOW_CHOICES,
        move || window_choice.get(),
        window_title,
        move |v| window_choice.set(v),
    );
    let window_field = view()
    .child(window_picker)
    .child(when(
        move || window_choice.get() == "custom",
        move || {
            text_input(custom_window)
                .label(|| copy("Custom window (tokens)", "自定义窗口（Token）"))
                .auto_correct(false)
                .auto_capitalize(AutoCapitalize::None)
                .placeholder(|| copy("128K or 131072", "128K 或 131072").to_owned())
                .style_when(window_error, |s| s.border_color(color::danger()))
        },
    ))
    .child(note(
        move || {
            if window_error(){
                Some(copy(
                    "Enter 16K–1M tokens, or leave blank for 256K.",
                    "请输入 16K 到 1M 之间的容量，留空使用 256K。",
                ).into())
            }else{
                draft().context_window.filter(|n|*n>navi_assistant::DEFAULT_CONTEXT_WINDOW).map(|_|copy(
                    "The phone limits request text to 1 MB, so long chats may be summarized sooner.",
                    "手机端每次请求的文本上限为 1 MB，长对话可能提前整理。",
                ).into())
            }
        },
        window_error,
    ));
    let help = signal(false);
    let key = view()
        .gap_1()
        .child(secure_field(
            || s().api_key,
            api_key,
            show_key,
            move || {
                if provider.get().requires_key() {
                    s().key_placeholder.to_owned()
                } else {
                    s().key_optional.to_owned()
                }
            },
            key_error,
        ))
        .child(note(
            move || key_error().then(|| s().error_key.into()),
            key_error,
        ));

    let protocol = form_picker(
        || s().provider,
        Provider::ALL,
        move || provider.get(),
        |p| provider_label(p).into(),
        choose_provider,
    );
    let profile_name = inline_field(
        || copy("Profile name", "配置名称"),
        text_input(name).placeholder(move || {
            let model = model.get();
            if model.trim().is_empty() {
                copy("Use model name", "默认使用模型名").into()
            } else {
                model
            }
        }),
        None,
    );
    let form = view().gap_2()
        .child(settings_kit::form_group().child(profile_name).child(protocol))
        .child(settings_kit::form_group().child(url).child(key).child(model_field).child(window_field))
        .child(text(||s().key_note).typo(Type::Subhead).text_color(color::muted()))
        .child(crate::ui::surface::reveal(
            help,
            text(|| copy("One request checks the model ID and tool calling. No tools run and no records or photos are sent. Image support is not tested.", "发送一次请求，核对模型 ID 和工具调用。不会执行工具或发送个人记录、照片，也不测试图片识别。"))
                .typo(Type::Subhead).text_color(color::muted()),
            test_row(test, run_test, help),
        ));
    let footer = task_footer(
        view()
            .gap_2()
            .child(note(
                move || {
                    (changed() && !active() && settings::ready_account().is_some()).then(|| {
                        copy(
                            "Saving does not switch the current default.",
                            "保存不会切换当前默认模型。",
                        )
                        .into()
                    })
                },
                || false,
            ))
            .child(when(blocked, || {
                text(|| {
                    copy(
                        "Wait for the current AI task to finish before changing the default model.",
                        "当前 AI 任务结束后即可修改默认模型。",
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::muted())
            }))
            .child(when(
                move || save_error.get().is_some(),
                move || {
                    text(move || save_error.get().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(color::danger())
                },
            ))
            .child(
                Btn::primary()
                    .label(|| crate::i18n::catalog::copy("Save", "保存").into())
                    .disabled(move || !changed() || !draft().is_ready() || blocked())
                    .on_save(move || {
                        tested.set(true);
                        let account = untracked(normalized);
                        if account.is_ready() {
                            match settings::save_model_profile(
                                editing.get_untracked().as_deref(),
                                &name.get_untracked(),
                                account,
                            ) {
                                Ok(id) => {
                                    editing.set(Some(id));
                                    dismiss_keyboard();
                                    save_error.set(None);
                                    crate::ui::toast::show_toast(
                                        crate::i18n::catalog::copy("Model saved", "模型已保存"),
                                        None,
                                    );
                                    return true;
                                }
                                Err(problem) => save_error.set(Some(problem)),
                            }
                        }
                        false
                    }),
            ),
    );
    let remove = when(
        move || saved().is_some(),
        move || {
            crate::shell::components::detail_kit::delete_action(
                || copy("Remove model", "移除模型").into(),
                blocked,
                move || {
                    let Some(profile) = untracked(saved) else {
                        return;
                    };
                    let message = if untracked(active) {
                        if !untracked(settings::model_profiles)
                            .iter()
                            .any(|other| other.id != profile.id && other.is_ready())
                        {
                            copy(
                                "AI features will be unavailable until you add another model. Saved records and conversations are kept.",
                                "添加新模型前 AI 功能暂不可用；已保存的记录与对话不受影响。",
                            )
                        } else {
                            copy(
                                "Another ready model will become the default. Saved records and conversations are kept.",
                                "将使用另一个可用模型作为默认模型；已保存的记录与对话不受影响。",
                            )
                        }
                    } else {
                        copy(
                            "This profile and its credential will be removed. Saved records and conversations are kept.",
                            "此配置及其密钥将被移除；已保存的记录与对话不受影响。",
                        )
                    };
                    spawn(async move {
                        if crate::ui::confirm::destructive(
                            format!("{} {}?", copy("Remove", "移除"), profile.name),
                            message,
                            s().cancel,
                            copy("Remove", "移除"),
                        )
                        .await
                        {
                            if let Some(task) = running.replace(None) {
                                task.cancel();
                            }
                            match settings::remove_model(&profile.id) {
                                Ok(()) => nav::pop(),
                                Err(problem) => save_error.set(Some(problem)),
                            }
                        }
                    });
                },
            )
        },
    );
    settings_kit::form_page(
        move || {
            if editing.get().is_some() {
                copy("Edit model", "编辑模型")
            } else {
                copy("Add model", "添加模型")
            }
        },
        back,
        settings_kit::groups()
            .child(when(
                move || !dirty() && saved().is_some_and(|p| !p.is_ready() || active()),
                move || {
                    status(
                        move || {
                            if saved().is_some_and(|p| !p.is_ready()) {
                                copy("Needs setup", "需完善").into()
                            } else {
                                copy("Current default", "当前默认").into()
                            }
                        },
                        move || {
                            if saved().is_some_and(|p| !p.is_ready()) {
                                color::caution()
                            } else {
                                color::muted()
                            }
                        },
                    )
                },
            ))
            .child(when(
                move || dirty() && saved().is_some(),
                || {
                    text(|| copy("Unsaved changes", "尚未保存"))
                        .typo(Type::Subhead)
                        .text_color(color::caution())
                },
            ))
            .child(form)
            .child(dynamic(move || {
                saved()
                    .filter(|profile| profile.account.service_key() == draft().service_key())
                    .map(|profile| untracked(|| service_access(profile.account).into_element()))
            }))
            .child(when(
                move || saved().is_some(),
                move || {
                    Btn::secondary()
                        .icon(Icon::Copy)
                        .label(|| copy("Copy without API key", "复制配置（不含密钥）").into())
                        .disabled(dirty)
                        .on_press(move || {
                            if let Some(id) = editing.get_untracked() {
                                nav::push(Route::ModelProfileEdit(ModelEditor::Copy(id)));
                            }
                        })
                },
            ))
            .child(remove),
        footer,
    )
}

pub(super) fn provider_label(provider: Provider) -> &'static str {
    match provider {
        Provider::Anthropic => s().anthropic,
        Provider::OpenAiCompatible => s().openai_compatible,
        Provider::OpenAiResponses => s().openai_responses,
    }
}

fn model_picker(
    model: Signal<String>,
    draft: impl Fn() -> ModelAccount + Copy + 'static,
) -> impl IntoElement {
    let ids = signal(Vec::<String>::new());
    let message = signal(String::new());
    let running = stored(None::<Spawned<()>>);
    let load = move |event: &nsh_base::SelectEvent| {
        let nsh_base::SelectEvent::OpenChange(open, _) = event else {
            return;
        };
        if let Some(task) = running.replace(None) {
            task.cancel();
        }
        ids.set(Vec::new());
        if !*open {
            return;
        }
        dismiss_keyboard();
        let account = untracked(draft);
        let errors = account.validate();
        if errors.contains(&AccountError::BaseUrl) {
            message.set(s().error_url.into());
            return;
        }
        if errors.contains(&AccountError::ApiKey) {
            message.set(s().error_key.into());
            return;
        }
        message.set(copy("Loading models…", "正在获取模型…").into());
        let query = async move {
            let result = vision::list_models(account.clone()).await;
            if untracked(draft) != account {
                return;
            }
            let hint = match result {
                Ok(list) if list.is_empty() => copy(
                    "No models returned. Enter a model ID manually.",
                    "服务未返回模型，请手动输入模型 ID。",
                ),
                Ok(list) => {
                    ids.set(list);
                    copy("No matching models", "没有匹配的模型")
                }
                Err(_) => copy(
                    "Could not load models. Check the URL and key, or enter a model ID manually.",
                    "无法获取模型列表，请检查地址和密钥，或手动输入模型 ID。",
                ),
            };
            message.set(hint.into());
        };
        running.replace(Some(spawn(query)));
    };
    select_surface()
        .trigger(
            view()
                .w(px(48.))
                .h(px(48.))
                .items_center()
                .justify_center()
                .child(icon(Icon::ChevronDown, 20., color::accent())),
        )
        .accessibility_label(|| Some(copy("Choose model", "选择模型").into()))
        .searchable(true)
        .search_placeholder(Some(copy("Search models", "搜索模型").into()))
        .items(move || {
            ids.with(|ids| {
                ids.iter()
                    .map(|id| SelectItem::new(id.clone(), id.clone()))
                    .collect::<Vec<_>>()
            })
        })
        .value(move || Some(model.get().into()))
        .empty(
            text(move || message.get())
                .typo(Type::Subhead)
                .text_color(color::muted())
                .p_4(),
        )
        .on_open_change(load)
        .on_change(move |value: &Option<SharedString>| {
            if let Some(id) = value {
                model.set(id.to_string());
            }
        })
}

fn connection_result(line: String, glyph: Icon, tint: AdaptiveColor) -> View {
    view()
        .flex_row()
        .items_start()
        .gap_2()
        .child(crate::ui::icon(glyph, 16.0, tint))
        .child(
            text(line)
                .typo(Type::Subhead)
                .text_color(tint)
                .flex_1()
                .min_w(px(0.0)),
        )
}

fn test_row(test: Signal<Test>, run: impl Fn() + 'static, help: Signal<bool>) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    Btn::ghost()
                        .icon(Icon::Refresh)
                        .label(move || {
                            if matches!(test.get(), Test::Failed(_)) {
                                copy("Test again", "重新测试").into()
                            } else {
                                s().test_model.into()
                            }
                        })
                        .busy(move || test.get() == Test::Testing)
                        .on_press(run)
                        .flex_1(),
                )
                .child(
                    IconBtn::new(Icon::Info, || {
                        copy("What the test checks", "模型测试说明").into()
                    })
                    .on_press(move || help.update(|open| *open = !*open))
                    .expanded(move || Some(help.get()))
                    .flex_shrink_0(),
                ),
        )
        .child(dynamic(move || {
            let state = test.get();
            untracked(|| match state {
                Test::Passed(line) => Some(connection_result(line, Icon::Check, color::positive())),
                Test::Unverified(line) => {
                    Some(connection_result(line, Icon::Alert, color::caution()))
                }
                Test::Failed(line) => Some(connection_result(line, Icon::Alert, color::danger())),
                Test::Idle | Test::Testing => None,
            })
        }))
}

fn service_access(account: ModelAccount) -> impl IntoElement {
    use crate::features::assistant::access::{self, Access};
    const OPTIONS: [Access; 5] = [
        Access::Ask,
        Access::Reviews,
        Access::Chat,
        Access::Shared,
        Access::AllTopics,
    ];
    let title = |access| match access {
        Access::Ask => copy("Ask on first use", "首次使用时询问"),
        Access::Reviews => copy("Reviews only", "仅复盘"),
        Access::Chat => copy("Chat and reviews", "对话与复盘"),
        Access::Shared => copy("Include other services’ history", "允许带入其他服务的历史"),
        Access::AllTopics => copy(
            "Search all topics and services",
            "可检索所有主题和服务的历史",
        ),
    };
    let endpoint = format!(
        "{} · {}",
        provider_label(account.provider),
        account.normalized_base_url()
    );
    let service = account.clone();
    let current = computed(move || access::get(&service));
    let label = || copy("Model access", "模型授权");
    let picker = form_picker(
        label,
        OPTIONS,
        move || current.get(),
        move |v| title(v).into(),
        move |next| {
            if settings::model_switch_blocked() {
                crate::ui::toast::show_toast(
                    copy("Finish the current task first.", "请先结束当前任务。"),
                    None,
                );
            } else if access::set(&account, next).is_err() {
                crate::ui::feedback::storage_error("Could not save model access");
            }
        },
    );
    let help = || {
        copy(
            "Models at this address share access. Reviews send selected figures and events. Chat adds messages, photos, memories and records. History stays within a thread unless you allow all topics. That lets this service search messages, tasks and saved skills across services. Choose Ask to revoke.",
            "同一协议和地址下的模型共用授权。复盘发送所选汇总或事件；对话还可发送消息、照片、相关记忆和记录。默认仅使用当前主题。选择所有主题后，此服务可跨服务检索各主题的消息、任务和已保存技能。选择「首次使用时询问」可撤销授权。",
        )
    };
    view()
        .gap_2()
        .child(settings_kit::form_group().child(picker))
        .child(
            text(endpoint)
                .typo(Type::Subhead)
                .text_color(color::muted()),
        )
        .child(text(help).typo(Type::Subhead).text_color(color::muted()))
}
