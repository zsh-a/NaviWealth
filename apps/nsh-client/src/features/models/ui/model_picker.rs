//! The assistant's global default model picker; it never starts a request.
use crate::{
    features::settings::preferences as settings,
    i18n::{catalog::copy, s},
    shell::{nav, nav::Route},
    ui::{
        Btn, Icon, Type, Typo, color, compact, icon,
        sheet::{SheetMode, retained_after_close, sheet_header, task_sheet},
        space,
        surface::{card, hairline},
    },
};
use nsh_core::prelude::*;

pub(crate) fn active_name() -> String {
    settings::active_model_id()
        .and_then(|id| settings::model_profile(&id))
        .filter(|profile| profile.is_ready())
        .map(|profile| profile.name)
        .unwrap_or_else(|| copy("No model configured", "未配置模型").into())
}

pub(crate) fn picker_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    let manage = signal(false);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| picker_form(open, manage).into_element(),
        move || {
            let open_manager = manage.get_untracked();
            closed();
            if open_manager {
                nav::push(Route::ModelSettings);
            }
        },
    )
}

fn picker_form(open: Signal<bool>, manage: Signal<bool>) -> impl IntoElement {
    let error = signal(None::<String>);
    let close = move || open.set(false);
    task_sheet(
        move || open.get(),
        close,
        || SheetMode::Compact,
        sheet_header(
            || copy("Switch model", "切换模型").into(),
            None,
            || s().close.into(),
            close,
        ),
        view()
            .gap_3()
            .child(
                text(|| {
                    copy(
                        "Default for new assistant, Review and extension requests.",
                        "默认模型用于个人助理、回顾与扩展的新请求。",
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::muted()),
            )
            .child(dynamic(move || {
                let models = settings::model_profiles();
                if models.is_empty() {
                    return text(|| copy("No saved models", "还没有保存的模型"))
                        .typo(Type::Body)
                        .text_color(color::muted())
                        .into_element();
                }
                card()
                    .overflow_hidden()
                    .children(models.into_iter().enumerate().map(move |(index, profile)| {
                        let id = profile.id.clone();
                        let selected_id = id.clone();
                        let name = profile.name.clone();
                        let name_for_label = name.clone();
                        let provider = match profile.account.provider {
                            crate::features::models::profile::Provider::Anthropic => s().anthropic,
                            crate::features::models::profile::Provider::OpenAiCompatible => {
                                s().openai_compatible
                            }
                            crate::features::models::profile::Provider::OpenAiResponses => {
                                s().openai_responses
                            }
                        };
                        let detail = if name == profile.account.model {
                            format!("{provider} · {}", profile.account.host())
                        } else {
                            format!(
                                "{provider} · {} · {}",
                                profile.account.model,
                                profile.account.host()
                            )
                        };
                        let selected = move || {
                            settings::active_model_id().as_deref() == Some(selected_id.as_str())
                        };
                        let ready = profile.is_ready();
                        let selected_for_label = selected.clone();
                        let detail = if ready {
                            detail
                        } else {
                            format!("{detail} · {}", copy("Needs setup", "待配置"))
                        };
                        view()
                            .children((index > 0).then(|| hairline(space::CARD)))
                            .child(
                                compact::row(move || match settings::select_model(&id) {
                                    Ok(()) => close(),
                                    Err(problem) => error.set(Some(problem)),
                                })
                                .disabled(move || !ready || settings::model_switch_blocked())
                                .accessibility_label(move || {
                                    Some(
                                        format!(
                                            "{}, {}{}",
                                            copy("Use model", "使用模型"),
                                            name_for_label,
                                            if selected_for_label() {
                                                copy(", current default", "，当前默认")
                                            } else {
                                                ""
                                            }
                                        )
                                        .into(),
                                    )
                                })
                                .child(
                                    view()
                                        .min_w(px(0.0))
                                        .flex_1()
                                        .gap_1()
                                        .child(
                                            text(name)
                                                .typo(Type::Headline)
                                                .text_color(color::ink()),
                                        )
                                        .child(
                                            text(detail)
                                                .typo(Type::Subhead)
                                                .text_color(color::muted()),
                                        ),
                                )
                                .child(when(selected, || {
                                    icon(Icon::Check, 20.0, color::accent_ink())
                                })),
                            )
                    }))
                    .into_element()
            }))
            .child(when(
                move || error.get().is_some(),
                move || {
                    text(move || error.get().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(color::danger())
                },
            ))
            .child(when(settings::model_switch_blocked, || {
                text(|| {
                    copy(
                        "Wait for the current model task to finish.",
                        "请等待当前模型任务结束。",
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::muted())
            })),
        Btn::secondary()
            .label(|| copy("Manage models", "管理模型").into())
            .on_press(move || {
                manage.set(true);
                close();
            }),
    )
}
