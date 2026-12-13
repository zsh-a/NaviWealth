//! Visual execution-chain disclosure for one conversation turn.
//! Projects native multi-round model steps, thinking, and tool outcomes
//! without exposing raw arguments, signatures, or provider error bodies.

use nsh_base::button;
use nsh_core::prelude::*;

use super::thread_view::DisplayRow;
use crate::{
    features::{
        assistant,
        assistant::model::{RoundOutcome, RunStep, ToolPhase},
    },
    i18n::s,
    ui::{
        Icon, Type, Typo, color,
        feedback::spinner,
        icon,
        surface::{disclosure_chevron, hairline},
        theme::{motion, radius},
    },
};
use navi_health::recognition::Lang;

fn copy(en: &'static str, zh: &'static str) -> &'static str {
    if s().lang == Lang::Zh { zh } else { en }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TraceTone {
    Running,
    Failed,
    Interrupted,
    Settled,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct TraceSummary {
    rounds: usize,
    tools: usize,
    failures: usize,
    running: bool,
    interrupted: bool,
}

impl TraceSummary {
    fn from_steps(steps: &[RunStep]) -> Self {
        let mut summary = Self::default();
        for step in steps {
            match step {
                RunStep::Round { outcome, .. } => {
                    summary.rounds += 1;
                    summary.running |= *outcome == RoundOutcome::Running;
                    summary.failures += usize::from(*outcome == RoundOutcome::Error);
                    summary.interrupted |=
                        matches!(outcome, RoundOutcome::Aborted | RoundOutcome::Length);
                }
                RunStep::Tool { phase, .. } => {
                    summary.tools += 1;
                    summary.running |= *phase == ToolPhase::Running;
                    summary.failures += usize::from(*phase == ToolPhase::Failed);
                    summary.interrupted |=
                        matches!(phase, ToolPhase::Interrupted | ToolPhase::NoResult);
                }
                RunStep::Outline(_)
                | RunStep::Thinking(_)
                | RunStep::Reply { .. }
                | RunStep::MoreStepsOmitted => {}
            }
        }
        summary
    }

    fn tone(self) -> TraceTone {
        if self.running {
            TraceTone::Running
        } else if self.failures > 0 {
            TraceTone::Failed
        } else if self.interrupted {
            TraceTone::Interrupted
        } else {
            TraceTone::Settled
        }
    }
}

/// Successful native tool results advance the outline. A revision can
/// replace only its unfinished tail. A completed proposal still needs approval.
fn progress(steps: &[RunStep]) -> Option<String> {
    let mut order: Vec<&assistant::orchestration::Step> = Vec::new();
    let mut done = 0;
    let mut failed = false;
    for step in steps {
        match step {
            RunStep::Outline(items) => {
                order.truncate(done);
                order.extend(items);
                failed = false;
            }
            RunStep::Tool { name, phase, .. }
                if order.get(done).is_some_and(|s| s.tool == *name) =>
            {
                failed = matches!(
                    phase,
                    ToolPhase::Failed | ToolPhase::NoResult | ToolPhase::Interrupted
                );
                if *phase == ToolPhase::Completed {
                    done += 1;
                }
            }
            _ => {}
        }
    }
    if order.is_empty() {
        return None;
    }
    let label = match order.get(done) {
        Some(step) if failed => format!("{} · {}", copy("Needs attention", "需处理"), step.purpose),
        Some(step) => step.purpose.clone(),
        None => copy("Finished planned steps", "已完成计划步骤").to_owned(),
    };
    Some(format!("{done}/{} · {label}", order.len()))
}

pub(super) fn run_details(message: ReadSignal<DisplayRow>) -> impl IntoElement {
    let open = signal(false);
    let steps = computed(move || message.with(|row| row.message.run_steps.clone()));
    let summary = computed(move || {
        let mut result = steps.with(|steps| TraceSummary::from_steps(steps));
        if message.with(|row| {
            row.message.metrics.is_none()
                && assistant::state()
                    .with(|s| s.running.is_some() && s.attempt_id == row.message.id)
        }) {
            result.running = true;
        }
        result
    });
    let status = computed(move || steps.with(|v| progress(v)));
    let completed = computed(move || {
        steps.with(|items| {
            items
                .iter()
                .rev()
                .filter_map(|step| match step {
                    RunStep::Tool {
                        name,
                        phase: ToolPhase::Completed,
                        ..
                    } => Some(assistant::tool_label(name)),
                    _ => None,
                })
                .take(2)
                .collect::<Vec<_>>()
        })
    });
    let live_list = when(
        move || summary.get().running && !open.get(),
        move || {
            dynamic(move || {
                view()
                    .gap_1()
                    .children(completed.get().into_iter().rev().map(|label| {
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(Icon::Check, 13., color::positive()))
                            .child(
                                text(label.trim_start_matches("正在").to_owned())
                                    .typo(Type::Caption)
                                    .text_color(color::muted()),
                            )
                    }))
            })
        },
    );
    let tone = computed(move || summary.get().tone());
    effect(move || {
        if tone.get() != TraceTone::Running {
            open.set(false);
        }
    });
    let tint = move || match tone.get() {
        TraceTone::Running => color::accent_ink(),
        TraceTone::Failed => color::danger(),
        TraceTone::Interrupted => color::caution(),
        TraceTone::Settled => color::muted(),
    };
    view()
        .gap_1()
        .child(live_list)
        .child(dynamic(move || {
            status
                .get()
                .filter(|_| summary.get().running || open.get())
                .map(|v| {
                    text(v)
                        .typo(Type::Subhead)
                        .text_color(color::ink())
                        .tabular_nums()
                })
        }))
        .child(crate::ui::surface::reveal(
            open,
            when(
                move || open.get(),
                move || {
                    view().px_2().pb_3().gap_3().child(dynamic(move || {
                        view()
                            .gap_3()
                            .child(message.with(|r| r.message.metrics).map(|metrics| {
                                let mut parts = vec![format!(
                                    "{} {} · {} ms",
                                    copy("Requests", "请求次数"),
                                    metrics.requests,
                                    metrics.elapsed_ms
                                )];
                                if let Some(t) = metrics.first_text_ms {
                                    parts
                                        .push(format!("{} {t} ms", copy("First text", "首段文字")));
                                }
                                if let Some(t) = metrics.tokens {
                                    parts.push(format!("{t} tokens"))
                                }
                                text(parts.join(" · "))
                                    .typo(Type::Caption)
                                    .text_color(color::muted())
                                    .tabular_nums()
                            }))
                            .children(steps.get().into_iter().map(step_node))
                            .into_element()
                    }))
                },
            ),
            button()
                .on_press(move || {
                    haptic(nsh_core::Haptic::Selection);
                    open.update(|open| *open = !*open)
                })
                .flex_row()
                .items_center()
                .gap_2()
                .min_h(px(48.0))
                .py_1()
                .expanded(move || Some(open.get()))
                .rounded(px(radius::FIELD))
                .style_when(move || open.get(), |s| s.bg(color::surface_2()).px_3())
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::sunken()))
                .active(|s| s.opacity(0.75))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                .child(dynamic(move || match tone.get() {
                    TraceTone::Running => spinner(13.0, color::accent_ink()).into_element(),
                    TraceTone::Failed => icon(Icon::Alert, 13.0, color::danger()).into_element(),
                    TraceTone::Interrupted => {
                        icon(Icon::Alert, 13.0, color::caution()).into_element()
                    }
                    TraceTone::Settled => icon(Icon::Check, 13.0, color::muted()).into_element(),
                }))
                .child(
                    text(move || {
                        let summary = summary.get();
                        let mut label = summary_label(summary);
                        if summary.tone() == TraceTone::Settled {
                            if let Some(action) = completed.with(|list| list.first().cloned()) {
                                label = action.trim_start_matches("正在").to_owned();
                            }
                            if let Some(ms) =
                                message.with(|row| row.message.metrics.map(|m| m.elapsed_ms))
                            {
                                label.push_str(&format!(
                                    " · {}.{}{}",
                                    ms / 1000,
                                    (ms % 1000) / 100,
                                    copy(" s", " 秒")
                                ));
                            }
                        }
                        label
                    })
                    .typo(Type::Caption)
                    .text_color(tint)
                    .flex_1()
                    .min_w(px(0.0))
                    .number_of_lines(2),
                )
                .child(disclosure_chevron(open)),
        ))
}

fn summary_label(summary: TraceSummary) -> String {
    if summary.running {
        let activity = assistant::status_text();
        return if activity.is_empty() {
            copy("Working…", "正在处理…").into()
        } else {
            activity
        };
    }
    if summary.failures > 0 {
        return format!(
            "{} · {}",
            copy("Steps that failed", "未成功的步骤"),
            summary.failures
        );
    }
    if summary.interrupted {
        return copy("Stopped", "已中断").into();
    }
    if summary.tools == 0 {
        return copy("Reply details", "回复详情").into();
    }
    format!(
        "{} · {} {}",
        copy("Done", "已完成"),
        summary.tools,
        copy("tool calls", "次工具调用")
    )
}

fn step_node(step: RunStep) -> AnyElement {
    match step {
        RunStep::Outline(items) => view()
            .gap_1()
            .children(items.into_iter().map(|s| {
                text(s.purpose)
                    .typo(Type::Subhead)
                    .text_color(color::body())
            }))
            .into_element(),
        RunStep::Round { number, outcome } => round_node(number, outcome).into_element(),
        RunStep::Thinking(preview) => thinking_node(preview).into_element(),
        RunStep::Tool {
            name,
            call_id,
            phase,
            error,
        } => tool_node(name, call_id, phase, error).into_element(),
        RunStep::Reply { chars } => reply_node(chars).into_element(),
        RunStep::MoreStepsOmitted => text(copy("Further steps omitted", "更多步骤已省略"))
            .typo(Type::Caption)
            .text_color(color::muted())
            .into_element(),
    }
}

fn round_node(number: usize, outcome: RoundOutcome) -> View {
    let (label, tint) = match outcome {
        RoundOutcome::Running => (copy("Running…", "进行中…"), color::accent_ink()),
        RoundOutcome::ToolUse => (copy("Tool call", "调用工具"), color::muted()),
        RoundOutcome::Stop => (copy("Completed", "完成"), color::positive()),
        RoundOutcome::Length => (copy("Output limit", "达到输出上限"), color::caution()),
        RoundOutcome::Error => (copy("Failed", "请求失败"), color::danger()),
        RoundOutcome::Aborted => (copy("Stopped", "已中断"), color::caution()),
    };
    let heading = if s().lang == Lang::Zh {
        format!("第 {number} 轮模型")
    } else {
        format!("Round {number}")
    };
    view()
        .gap_2()
        .child((number > 1).then(|| hairline(0.0)))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(Icon::Chip, 14.0, tint))
                .child(
                    text(heading)
                        .typo(Type::Caption)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::ink()),
                )
                .child(text(label).typo(Type::Caption).text_color(tint)),
        )
}

fn rail(tint: AdaptiveColor, body: View) -> View {
    view()
        .flex_row()
        .items_stretch()
        .gap_2()
        .pl(px(6.0))
        .child(view().w(px(1.0)).rounded(px(0.5)).bg(tint))
        .child(body.flex_1().min_w(px(0.0)))
}

fn thinking_node(preview: String) -> View {
    rail(
        color::line_strong(),
        view()
            .gap_1()
            .child(
                text(copy("Model thinking", "模型思考"))
                    .typo(Type::Caption)
                    .text_color(color::muted()),
            )
            .child(text(preview).typo(Type::Subhead).text_color(color::body())),
    )
}

fn tool_node(name: String, call_id: String, phase: ToolPhase, error: Option<String>) -> View {
    let (glyph, tint) = match phase {
        ToolPhase::Running => (Icon::Refresh, color::accent_ink()),
        ToolPhase::Completed => (Icon::Check, color::positive()),
        ToolPhase::Failed => (Icon::Alert, color::danger()),
        ToolPhase::Interrupted | ToolPhase::NoResult => (Icon::Alert, color::caution()),
    };
    let action = assistant::tool_label(&name);
    let outcome = tool_outcome(phase, error.as_deref());
    rail(
        tint,
        view()
            .gap_1()
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(icon(glyph, 14.0, tint))
                    .child(text(action).typo(Type::Subhead).text_color(color::ink()))
                    .child(text(name).typo(Type::Caption).text_color(color::muted())),
            )
            .child(text(outcome).typo(Type::Caption).text_color(tint))
            .child((!call_id.is_empty()).then(|| {
                text(format!("{} {call_id}", copy("Call ID", "调用 ID")))
                    .typo(Type::Caption)
                    .text_color(color::muted())
            })),
    )
}

fn reply_node(chars: usize) -> View {
    let label = if s().lang == Lang::Zh {
        format!("生成回复 · {chars} 字")
    } else {
        format!("Reply · {chars} chars")
    };
    rail(
        color::positive(),
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(icon(Icon::Check, 14.0, color::positive()))
            .child(text(label).typo(Type::Caption).text_color(color::muted())),
    )
}

fn tool_outcome(phase: ToolPhase, error: Option<&str>) -> &'static str {
    if phase == ToolPhase::Running {
        return copy("Running…", "正在执行…");
    }
    match error {
        None => copy("Completed", "已完成"),
        Some("tool_no_result") => copy("No result received", "尚未收到结果"),
        Some("tool_interrupted") => copy(
            "Interrupted before the result was received",
            "调用中断，结果未知",
        ),
        Some("invalid_tool_arguments") => copy("Invalid tool arguments", "调用参数格式不正确"),
        Some("capture_invalid_fields") => {
            copy("Unexpected fields in record draft", "草稿包含未定义字段")
        }
        Some("capture_invalid_text") => copy("Invalid draft summary text", "草稿摘要文本无效"),
        Some("capture_invalid_meal_slot") => copy("Invalid meal slot", "餐次字段无效"),
        Some("capture_invalid_meal_catalog") => copy("Unknown food catalog ID", "食物目录编号无效"),
        Some("capture_invalid_meal_nutrients") => copy(
            "Meal nutrition values failed validation",
            "餐食营养素数值未通过校验",
        ),
        Some("capture_invalid_meal_image") => {
            copy("Invalid meal image reference", "餐食图片编号无效")
        }
        Some("capture_invalid_meal_empty") => {
            copy("Meal has no food items", "餐食中未包含任何食物")
        }
        Some("capture_invalid_meal_too_many_foods") => {
            copy("Meal exceeds 30 food items", "单餐食物超过 30 项上限")
        }
        Some("capture_duplicate_records") => {
            copy("Duplicate records in one batch", "同一批次包含重复记录")
        }
        Some("capture_invalid_records") => {
            copy("Draft failed record validation", "草稿内容未通过记录校验")
        }
        Some("draft_already_proposed") => copy(
            "Draft already created in this turn",
            "本轮已创建草稿，请合并提交或更新现有草稿",
        ),
        Some("draft_images_not_in_request") => copy(
            "Draft photos missing from this request",
            "本次请求缺少草稿引用的图片",
        ),
        Some("draft_changed") => copy(
            "Draft changed or is no longer pending",
            "草稿已变更或已结束审核",
        ),
        Some("too_many_proposals") => copy("Pending draft limit reached", "待确认草稿已达上限"),
        Some("search_not_configured") => copy("Search key missing", "未配置搜索密钥"),
        _ => copy("Tool call failed", "工具调用失败"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_summary_distinguishes_active_failed_and_incomplete_runs() {
        let prior_failure = RunStep::Tool {
            name: "example".into(),
            call_id: "1".into(),
            phase: ToolPhase::Failed,
            error: None,
        };
        let round = |outcome| RunStep::Round { number: 2, outcome };
        let active =
            TraceSummary::from_steps(&[prior_failure.clone(), round(RoundOutcome::Running)]);
        assert_eq!(active.tone(), TraceTone::Running);
        assert_eq!(active.failures, 1);
        assert_eq!(
            TraceSummary::from_steps(&[prior_failure, round(RoundOutcome::Stop)]).tone(),
            TraceTone::Failed
        );
        assert_eq!(
            TraceSummary::from_steps(&[round(RoundOutcome::Aborted)]).tone(),
            TraceTone::Interrupted
        );
        assert_eq!(
            TraceSummary::from_steps(&[round(RoundOutcome::Stop)]).tone(),
            TraceTone::Settled
        );
    }
}
