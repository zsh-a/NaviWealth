//! Native consent and fact disclosure for the installed Review extension.
use crate::{
    features::review::{review_context::Context, review_reading, review_reading::Fact},
    i18n::{catalog::copy, s},
    ui::toast::show_toast,
};
use nsh_base::alert_dialog;
use nsh_core::{platform::Lifecycle, prelude::*};
pub(crate) fn ask_question(context: Option<Context>, question: &str) -> Result<(), String> {
    let context = context.ok_or_else(|| {
        copy(
            "The selected Review period is unavailable.",
            "所选回顾期间不可用。",
        )
        .to_owned()
    })?;
    crate::features::assistant::ui::ask_context(context.question(question), context.lens())
}

pub(crate) fn show_fact(fact: &Fact) {
    let answer = alert_dialog()
        .title(fact.label.clone())
        .description(format!(
            "{}\n\n{}\n{}",
            fact.value,
            fact.lines.join("\n"),
            copy(
                "Calculated by the app from your records.",
                "由应用根据你的记录计算。"
            )
        ))
        .action("ok", copy("Done", "好"))
        .show();
    spawn(async move {
        let _ = answer.await;
    });
}

/// The native summary disclosure protects Review model requests. The
/// caller's guard is checked again at Send, before the model can receive
/// anything; changing the configured account also cancels this consent.
pub(crate) fn start_guarded(
    key: String,
    label: String,
    facts: Vec<Fact>,
    current: impl Fn() -> bool + 'static,
) -> Result<(), String> {
    if !current() {
        return Err(copy(
            "The selected reading is no longer current.",
            "所选解读已不可用。",
        )
        .into());
    }
    let Some(account) = crate::features::settings::preferences::ready_account() else {
        // Native generation publishes the existing MODEL-NONE failure,
        // without opening a request or retaining any credentials.
        review_reading::generate(key, label, facts);
        return Ok(());
    };
    use crate::features::assistant::access::{self, Access};
    if access::get(&account) != Access::Ask {
        review_reading::generate(key, label, facts);
        return Ok(());
    }
    let target = format!("{} · {}", account.normalized_base_url(), account.model);
    let answer = alert_dialog()
        .title(copy("Send this period's summary to your model?", "将本期汇总发送给你的模型？"))
        .description(format!(
            "{target}\n\n{}",
            copy(
                "Allow reviews at this service. This request sends only period figures and labels. Future reviews may also include events you select. Change access in model settings.",
                "本次只发送本期汇总数字及名称。此后向该服务发送汇总或所选事件复盘时不再询问，可在模型设置中撤销。",
            )
        ))
        .cancel("cancel", s().cancel)
        .action("send", copy("Send", "发送"))
        .show();
    spawn(async move {
        if !answer
            .await
            .is_ok_and(|answer| answer.action.as_deref() == Some("send"))
        {
            return;
        }
        if lifecycle() != Lifecycle::Active
            || !current()
            || crate::features::settings::preferences::ready_account().as_ref() != Some(&account)
        {
            show_toast(
                copy(
                    "The reading or model account changed. Generate again.",
                    "解读或模型账户已变更，请重新生成。",
                ),
                None,
            );
            return;
        }
        if access::set(&account, Access::Reviews).is_err() {
            crate::ui::feedback::storage_error("Could not save model access");
            return;
        }
        review_reading::generate(key, label, facts);
    });
    Ok(())
}
