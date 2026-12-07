//! Visual execution-chain disclosure for one conversation turn.
//! Projects native multi-round model steps, thinking, and tool outcomes
//! without exposing raw arguments, signatures, or provider error bodies.

use nsh_base::button;
use nsh_core::prelude::*;

use super::thread_view::DisplayRow;
use crate::{
    data::{
        assistant,
        assistant_store::{RoundOutcome, RunStep, ToolPhase},
    },
    domain::recognition::Lang,
    i18n::s,
    ui::{
        Icon, Type, Typo, color,
        feedback::spinner,
        icon,
        surface::{HAIRLINE, hairline},
        theme::{motion, radius, size},
    },
};

fn copy(en: &'static str, zh: &'static str) -> &'static str {
    if s().lang == Lang::Zh { zh } else { en }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TraceTone {
    Running,
    Failed,
    Settled,
}

fn trace_tone(steps: &[RunStep]) -> TraceTone {
    let mut failed = false;
    let mut running = false;
    for step in steps {
        match step {
            RunStep::Round { outcome, .. } => {
                running |= *outcome == RoundOutcome::Running;
                failed |= *outcome == RoundOutcome::Error;
            }
            RunStep::Tool { phase, .. } => {
                running |= *phase == ToolPhase::Running;
                failed |= *phase == ToolPhase::Failed;
            }
            RunStep::Thinking(_) | RunStep::Reply { .. } | RunStep::MoreStepsOmitted => {}
        }
    }
    if failed {
        TraceTone::Failed
    } else if running {
        TraceTone::Running
    } else {
        TraceTone::Settled
    }
}

pub(super) fn run_details(message: ReadSignal<DisplayRow>) -> impl IntoElement {
    let open = signal(false);
    let steps = computed(move || message.with(|row| row.message.run_steps.clone()));
    let tone = computed(move || steps.with(|steps| trace_tone(steps)));
    let tint = move || match tone.get() {
        TraceTone::Running => color::ACCENT_INK,
        TraceTone::Failed => color::DANGER,
        TraceTone::Settled => color::MUTED,
    };
    let slop = (size::TOUCH - 32.0) / 2.0;
    view()
        .gap_2()
        .child(
            button()
                .on_press(move || open.update(|open| *open = !*open))
                .self_start()
                .flex_row()
                .items_center()
                .gap_2()
                .min_h(px(32.0))
                .px_3()
                .py_1()
                .rounded_full()
                .bg(move || match tone.get() {
                    TraceTone::Failed => color::DANGER_SOFT,
                    TraceTone::Running => color::ACCENT_SOFT,
                    TraceTone::Settled => color::SURFACE_2,
                })
                .border(px(HAIRLINE))
                .border_color(move || match tone.get() {
                    TraceTone::Failed => color::DANGER.opacity(0.25),
                    TraceTone::Running => color::ACCENT.opacity(0.25),
                    TraceTone::Settled => color::LINE,
                })
                .hit_slop(EdgeInsets::all(px(slop)))
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::SUNKEN))
                .active(|s| s.opacity(0.75))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
                .child(dynamic(move || match tone.get() {
                    TraceTone::Running => spinner(13.0, color::ACCENT_INK).into_element(),
                    TraceTone::Failed => icon(Icon::Alert, 13.0, color::DANGER).into_element(),
                    TraceTone::Settled => icon(Icon::Chip, 13.0, color::MUTED).into_element(),
                }))
                .child(
                    text(move || steps.with(|steps| summary_label(steps)))
                        .typo(Type::Caption)
                        .text_color(tint)
                        .number_of_lines(1),
                )
                .child({
                    let angle = animated_value(if untracked(|| open.get()) {
                        std::f32::consts::PI
                    } else {
                        0.0
                    });
                    effect(move || {
                        let target = if open.get() {
                            std::f32::consts::PI
                        } else {
                            0.0
                        };
                        if untracked(reduce_motion) {
                            angle.set(target);
                        } else {
                            angle.timing(target, motion::FAST, motion::SETTLE);
                        }
                    });
                    view()
                        .bind_transform(nsh_core::TransformKind::Rotate, &angle)
                        .child(icon(Icon::ChevronDown, 14.0, tint))
                }),
        )
        .child(when(
            move || open.get(),
            move || {
                view()
                    .bg(color::SURFACE_2)
                    .rounded(px(radius::WELL))
                    .border(px(HAIRLINE))
                    .border_color(color::LINE)
                    .px_3()
                    .py_3()
                    .gap_2()
                    .child(dynamic(move || {
                        view()
                            .gap_2()
                            .children(steps.get().into_iter().map(step_node))
                            .into_element()
                    }))
            },
        ))
}

fn summary_label(steps: &[RunStep]) -> String {
    let mut rounds = 0usize;
    let mut tools = 0usize;
    let mut failures = 0usize;
    let mut running = false;
    for step in steps {
        match step {
            RunStep::Round { outcome, .. } => {
                rounds += 1;
                running |= *outcome == RoundOutcome::Running;
            }
            RunStep::Tool { phase, .. } => {
                tools += 1;
                failures += usize::from(*phase == ToolPhase::Failed);
                running |= *phase == ToolPhase::Running;
            }
            RunStep::Thinking(_) | RunStep::Reply { .. } | RunStep::MoreStepsOmitted => {}
        }
    }
    if s().lang == Lang::Zh {
        if failures > 0 {
            if rounds > 0 {
                format!("执行链路 · {rounds} 轮 · {failures} 次失败")
            } else {
                format!("执行链路 · {failures} 次失败")
            }
        } else if running {
            if rounds > 1 {
                format!("执行链路 · 第 {rounds} 轮进行中")
            } else {
                "执行链路 · 进行中".into()
            }
        } else if tools > 0 && rounds > 1 {
            format!("执行链路 · {rounds} 轮 · {tools} 次工具")
        } else if tools > 0 {
            format!("执行链路 · {tools} 次工具")
        } else {
            "执行链路".into()
        }
    } else if failures > 0 {
        if rounds > 1 {
            format!("Run details · {rounds} rounds · {failures} failed")
        } else {
            format!("Run details · {failures} failed")
        }
    } else if running {
        if rounds > 1 {
            format!("Run details · Round {rounds} running")
        } else {
            "Run details · Running".into()
        }
    } else if tools > 0 && rounds > 1 {
        format!("Run details · {rounds} rounds · {tools} tools")
    } else if tools == 1 {
        "Run details · 1 tool".into()
    } else if tools > 1 {
        format!("Run details · {tools} tools")
    } else {
        "Run details".into()
    }
}

fn step_node(step: RunStep) -> AnyElement {
    match step {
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
            .text_color(color::MUTED)
            .into_element(),
    }
}

fn round_node(number: usize, outcome: RoundOutcome) -> View {
    let (label, tint) = match outcome {
        RoundOutcome::Running => (copy("Running…", "进行中…"), color::ACCENT_INK),
        RoundOutcome::ToolUse => (copy("Tool call", "调用工具"), color::MUTED),
        RoundOutcome::Stop => (copy("Completed", "完成"), color::POSITIVE),
        RoundOutcome::Length => (copy("Output limit", "达到输出上限"), color::CAUTION),
        RoundOutcome::Error => (copy("Failed", "请求失败"), color::DANGER),
        RoundOutcome::Aborted => (copy("Stopped", "已中断"), color::CAUTION),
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
                        .text_color(color::INK),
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
        color::LINE_STRONG,
        view()
            .gap_1()
            .child(
                text(copy("Model thinking", "模型思考"))
                    .typo(Type::Caption)
                    .text_color(color::MUTED),
            )
            .child(text(preview).typo(Type::Subhead).text_color(color::BODY)),
    )
}

fn tool_node(name: String, call_id: String, phase: ToolPhase, error: Option<String>) -> View {
    let (glyph, tint) = match phase {
        ToolPhase::Running => (Icon::Refresh, color::ACCENT_INK),
        ToolPhase::Completed => (Icon::Check, color::POSITIVE),
        ToolPhase::Failed => (Icon::Alert, color::DANGER),
        ToolPhase::Interrupted | ToolPhase::NoResult => (Icon::Alert, color::CAUTION),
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
                    .child(text(action).typo(Type::Subhead).text_color(color::INK))
                    .child(text(name).typo(Type::Caption).text_color(color::FAINT)),
            )
            .child(text(outcome).typo(Type::Caption).text_color(tint))
            .child((!call_id.is_empty()).then(|| {
                text(format!("{} {call_id}", copy("Call ID", "调用 ID")))
                    .typo(Type::Caption)
                    .text_color(color::FAINT)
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
        color::POSITIVE,
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(icon(Icon::Check, 14.0, color::POSITIVE))
            .child(text(label).typo(Type::Caption).text_color(color::MUTED)),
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
