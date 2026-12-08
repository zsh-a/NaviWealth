//! Generic credential task for an authorized integration manifest. The secret
//! never enters module inputs, private extension state or a backup.
use super::{
    detail_kit,
    parts::{guarded_back, task_footer},
    settings_connections::{connection_task_page, status},
};
use crate::{
    data::{
        clock,
        extensions::{
            self,
            integrations::{self, Owner},
        },
    },
    i18n::catalog::copy,
    nav,
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color,
        field::{field, note, text_input},
        surface::card,
        theme::space,
    },
};
use nsh_core::{
    element::{AutoCapitalize, NavPage},
    prelude::*,
};

fn failure(message: &str) -> String {
    if let Some(status) = message
        .strip_prefix("http-")
        .and_then(|value| value.rsplit_once('-'))
        .and_then(|(_, status)| status.parse::<u16>().ok())
        .filter(|status| (100..=599).contains(status))
    {
        return format!(
            "{} (HTTP {status})",
            copy("The service request failed.", "服务请求失败。")
        );
    }
    match message {
        "key-rejected" => copy(
            "The service rejected this key. Verify it or create a new one.",
            "服务拒绝了此密钥，请检查或创建新密钥。",
        )
        .into(),
        "rate-limited" => copy(
            "The service is rate limited. Try again later.",
            "服务请求受限，请稍后重试。",
        )
        .into(),
        "network" => copy(
            "The network request failed. Try again.",
            "网络请求失败，请重试。",
        )
        .into(),
        code if code == "unreadable" || code.ends_with("-format") => copy(
            "The service returned an unreadable result.",
            "服务返回了无法读取的结果。",
        )
        .into(),
        _ => copy(
            "The integration could not complete the task.",
            "扩展未能完成任务。",
        )
        .into(),
    }
}
pub fn credentials_page(owner: Owner) -> NavPage {
    let title = || copy("Connection credentials", "连接凭证");
    let Some(ext) = extensions::get(&owner.id) else {
        return connection_task_page(
            title,
            nav::pop,
            note(
                || Some(copy("Integration unavailable", "扩展不可用").into()),
                || false,
            ),
            view(),
        );
    };
    let Some(spec) = ext.manifest().integration.clone() else {
        return connection_task_page(
            title,
            nav::pop,
            note(
                || Some(copy("Integration unavailable", "扩展不可用").into()),
                || false,
            ),
            view(),
        );
    };
    let name = ext.manifest().name.clone();
    let credential = signal(spec.credential);
    let owner = signal(owner);
    let current = computed(move || integrations::current(&owner.get()));
    let state = computed(move || integrations::status(&owner.get().id));
    let connecting = computed(move || integrations::connecting(&owner.get().id));
    let key = signal(String::new());
    let show = signal(false);
    let replacing = signal(false);
    let submitted = signal(false);
    let local_error = signal(None::<String>);
    effect(move || {
        if !current.get() {
            key.set(String::new());
            show.set(false);
            return;
        }
        if submitted.get() && !connecting.get() {
            submitted.set(false);
            if state.get().connected && state.get().error.is_none() {
                key.set(String::new());
                replacing.set(false);
                show.set(false);
            }
        }
    });
    let needs_key = move || {
        let value = state.get();
        !value.connected || replacing.get() || value.error.as_deref() == Some("key-rejected")
    };
    let connect = move || {
        if !current.get_untracked() || connecting.get_untracked() {
            return;
        }
        local_error.set(None);
        match integrations::connect(&owner.get_untracked(), key.get_untracked()) {
            Ok(()) => submitted.set(true),
            Err(e) => local_error.set(Some(e)),
        };
    };
    let back = guarded_back(
        move || current.get() && key.with(|v| !v.is_empty()),
        move || current.get() && connecting.get(),
        move || {
            if current.get_untracked() && replacing.get_untracked() {
                replacing.set(false);
                key.set(String::new());
                local_error.set(None);
            } else {
                nav::pop();
            }
        },
    );
    let footer = when(
        move || current.get() && needs_key(),
        move || {
            task_footer(
                Btn::primary()
                    .label(move || {
                        if state.get().connected {
                            copy("Reconnect", "重新连接").into()
                        } else {
                            copy("Connect", "连接").into()
                        }
                    })
                    .busy(move || connecting.get())
                    .disabled(move || key.with(|v| v.trim().is_empty()))
                    .on_press(connect),
            )
        },
    );
    connection_task_page(title,back,when(move||current.get(),move||{
        view().gap_3()
            .child(detail_kit::identity(Icon::Bolt,name.clone(),copy("Authorized extension service","已授权扩展服务").into()))
            .child(status(move||{let value=state.get();if connecting.get(){copy("Connecting","正在连接").into()}else if value.connected{copy("Connected","已连接").into()}else{copy("Not connected","未连接").into()}},move||if state.get().error.is_some(){color::DANGER}else if state.get().connected{color::POSITIVE}else{color::MUTED}))
            .child(dynamic(move||{
                let value=state.get();
                view().gap_2().children(value.last_success_ms.map(|ms|detail_kit::facts(copy("Data","数据"),vec![(copy("Last synced","上次同步").into(),format!("{} {}",clock::day_of(ms),clock::time_label(ms)))])))
            }))
            .child(note(move||local_error.get().or_else(||state.get().error.as_deref().map(failure)).map(Into::into),||true))
            .child(when(needs_key, move || {
                let control = view().flex_row().items_center().gap_2()
                    .child(text_input(key)
                        .label(move || SharedString::from(credential.with(|c| c.label.clone())))
                        .masked(move || !show.get())
                        .auto_capitalize(AutoCapitalize::None)
                        .auto_correct(false)
                        .placeholder(move || credential.with(|c| c.placeholder.clone()))
                        .flex_1().min_w(px(0.0)))
                    .child(dynamic(move || {
                        let shown = show.get();
                        untracked(|| IconBtn::new(
                            if shown { Icon::EyeOff } else { Icon::Eye },
                            move || if shown { copy("Hide key", "隐藏密钥") } else { copy("Show key", "显示密钥") }.into(),
                        ).on_press(move || show.set(!shown)))
                    }));
                card().p(px(space::CARD)).gap_3()
                    .child(field(move || SharedString::from(credential.with(|c| c.label.clone())), control))
                    .child(note(move || Some(credential.with(|c| c.hint.clone()).into()), || false))
            }))
            .child(when(move||state.get().connected&&!needs_key(),move||Btn::ghost().label(||copy("Replace key","更换密钥").into()).disabled(move||connecting.get()).on_press(move||replacing.set(true))))
            .child(when(move||state.get().connected,move||Btn::ghost().label(||copy("Disconnect","断开连接").into()).disabled(move||connecting.get()).on_press(move||{
                if let Err(e)=integrations::disconnect(&owner.get_untracked()){local_error.set(Some(e));}else{key.set(String::new());replacing.set(false);local_error.set(None);}
            })))
            .child(text(||copy("Previously saved observations stay on this device after disconnecting.","断开连接后，已保存的观测仍保留在本机。")).typo(Type::Caption).text_color(color::MUTED))
    }).otherwise(||note(||Some(copy("The integration is no longer authorized.","扩展已无权管理此连接。").into()),||false)),footer)
}
