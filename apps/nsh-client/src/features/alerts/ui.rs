use super::*;
use crate::{
    i18n::s,
    ui::{
        Btn, Type, Typo, color,
        field::text_input,
        sheet::{self, SheetMode},
    },
};
fn direction(above: bool) -> &'static str {
    if above {
        copy("At least", "达到或高于")
    } else {
        copy("At most", "降至或低于")
    }
}
fn button(label: String, run: impl Fn() + 'static) -> impl IntoElement {
    Btn::ghost()
        .label(move || label.clone().into())
        .on_press(run)
}
fn list(error: Signal<bool>) -> AnyElement {
    let Ok(rows) = rules() else {
        return text(s().error_transaction_storage).into_element();
    };
    let mut body = view().gap_3().child(
        text(copy(
            "Checked when local data changes. Quotes may be delayed.",
            "本机数据更新时检查，行情可能延迟。",
        ))
        .text_color(color::muted()),
    );
    let choices = metrics();
    for row in rows {
        let Some((_, label)) = choices.iter().find(|(m, _)| m == &row.metric) else {
            continue;
        };
        let value = observed(&row.metric)
            .map(holdings::format_units)
            .unwrap_or_else(|| "—".into());
        let status = row
            .fired
            .map(|d| format!("{} {d}", copy("Triggered", "已触发")))
            .unwrap_or_else(|| copy("Watching", "监测中").into());
        body = body.child(
            view()
                .gap_1()
                .child(text(label.clone()).typo(Type::Headline))
                .child(text(format!(
                    "{} {} · {} {}",
                    direction(row.above),
                    holdings::format_units(row.threshold),
                    copy("Current", "当前"),
                    value
                )))
                .child(
                    text(format!(
                        "{} · {}",
                        status,
                        if row.recurring {
                            copy("Repeating", "重复")
                        } else {
                            copy("Once", "单次")
                        }
                    ))
                    .text_color(color::muted()),
                )
                .child(button(
                    copy("Remove alert", "移除提醒").into(),
                    move || {
                        if matches!(
                            db::with(
                                |c| c.execute("DELETE FROM condition_alerts WHERE id=?1", [row.id])
                            ),
                            Some(Ok(1))
                        ) {
                            changed()
                        } else {
                            error.set(true)
                        }
                    },
                )),
        );
    }
    body.child(
        Btn::primary()
            .label(|| copy("New alert", "新建提醒").into())
            .on_press(|| show(Panel::Choose)),
    )
    .into_element()
}
fn draft(
    metric: String,
    threshold: String,
    above: bool,
    repeat: bool,
    error: Signal<bool>,
) -> AnyElement {
    let Some((_, name)) = metrics().into_iter().find(|(m, _)| m == &metric) else {
        return text(s().error_transaction_storage).into_element();
    };
    let threshold = signal(threshold);
    let above = signal(above);
    let repeat = signal(repeat);
    let notify = signal(false);
    let value = observed(&metric)
        .map(holdings::format_units)
        .unwrap_or_else(|| "—".into());
    let save = move || {
        let Some(value) = holdings::parse_units(threshold.get().trim()).filter(|v| *v > 0) else {
            error.set(true);
            return;
        };
        let result = db::with(|c| {
            c.execute(
            "INSERT INTO condition_alerts(metric,threshold,above,recurring,notify) VALUES(?1,?2,?3,?4,?5)",
            params![metric,value,above.get(),repeat.get(),notify.get()])
        });
        if matches!(result, Some(Ok(1))) {
            if notify.get() {
                tasks::spawn_app(async {
                    let _ = host_call("alerts.request", Value::Null).await;
                });
            }
            changed();
            open();
        } else {
            error.set(true)
        }
    };
    view()
        .gap_2()
        .child(text(name).typo(Type::Headline))
        .child(text(format!("{} {value}", copy("Current", "当前"))))
        .child(
            Btn::secondary()
                .label(move || direction(above.get()).into())
                .on_press(move || above.update(|v| *v = !*v)),
        )
        .child(
            text_input(threshold)
                .label(|| copy("Threshold", "阈值"))
                .placeholder(|| copy("Threshold", "阈值")),
        )
        .child(
            Btn::ghost()
                .label(move || {
                    if repeat.get() {
                        copy("On each crossing", "每次跨过阈值时提醒").into()
                    } else {
                        copy("Once", "仅提醒一次").into()
                    }
                })
                .on_press(move || repeat.update(|v| *v = !*v)),
        )
        .child(
            Btn::ghost()
                .label(move || {
                    if notify.get() {
                        copy("Request system notifications", "使用系统通知").into()
                    } else {
                        copy("In app only", "仅应用内提醒").into()
                    }
                })
                .on_press(move || notify.update(|v| *v = !*v)),
        )
        .child(
            Btn::primary()
                .label(|| copy("Save alert", "保存提醒").into())
                .on_press(save),
        )
        .into_element()
}
pub(crate) fn host() -> impl IntoElement {
    on_host_event("alerts.open", |_| open());
    effect(evaluate);
    let state = global::<State>();
    sheet::retained_after_close(
        move || state.get().0,
        move |panel| {
            let error = signal(false);
            let root = panel == Panel::List;
            let close = move || if root { state.set(State(None)) } else { open() };
            let body = match panel {
                Panel::List => dynamic(move || list(error)).into_element(),
                Panel::Choose => view()
                    .children(metrics().into_iter().map(|(key, name)| {
                        button(name, move || {
                            show(Panel::Draft(key.clone(), String::new(), true, false))
                        })
                    }))
                    .into_element(),
                Panel::Draft(key, value, above, repeat) => draft(key, value, above, repeat, error),
            };
            sheet::task_sheet(
                move || state.with(|s| s.0.is_some()),
                close,
                || SheetMode::Detail,
                sheet::step_header(|| copy("Alerts", "条件提醒").into(), move || !root, close),
                body,
                when(
                    move || error.get(),
                    || {
                        text(copy(
                            "Check the value or an existing alert.",
                            "请检查阈值或是否已有相同提醒。",
                        ))
                    },
                ),
            )
            .into_element()
        },
        || {},
    )
}
