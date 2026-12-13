//! Field-level provenance and explicit acceptance of a proposed funding account.
use crate::{
    features::capture::{
        capture_evidence::{EvidenceSource, FieldEvidence},
        model::{Draft, Record, Status},
        workflow as capture,
    },
    i18n::{catalog::copy, s},
    ui::{Btn, Type, Typo, color},
};
use navi_health::meal::Day;
use nsh_core::prelude::*;

fn source_label(source: &EvidenceSource) -> &'static str {
    match source {
        EvidenceSource::Text => copy("Your words", "你说的"),
        EvidenceSource::Image => copy("Photo", "图片"),
        EvidenceSource::Inferred => copy("Inferred", "推断"),
        EvidenceSource::History => copy("Recent records", "最近记录"),
        EvidenceSource::Favorite => s().favorites,
        EvidenceSource::Owner => copy("You confirmed", "你确认的"),
    }
}

fn label(field: &str) -> &str {
    match field {
        "day" => s().transaction_date,
        "kind" => copy("Record type", "记录类型"),
        "amount" => s().money_amount,
        "account" => s().own_account,
        "other_account" => s().to_account,
        "cash" => s().cash_account,
        "time" => copy("Time", "时间"),
        "grams" => copy("Portion", "分量"),
        "nutrition" => copy("Nutrition", "营养"),
        "currency" => copy("Currency", "币种"),
        "category" => s().category,
        "payee" => s().capture_payee,
        "note" | "text" => copy("Note", "备注"),
        "weight_kg" => s().weight,
        "title" => s().name,
        "slot" => copy("Meal time", "餐次"),
        "foods" => copy("Foods", "食物"),
        "quantity" => s().quantity,
        "price" => s().holding_price,
        "security" => s().security_name,
        "fee" => s().fee,
        "actual" => s().actual_balance,
        "name" => s().account_name,
        "purpose" => s().account_type,
        "opening" => s().opening_balance,
        "monthly" => copy("Monthly budget", "每月预算"),
        _ => field,
    }
}

fn reason(item: &FieldEvidence) -> String {
    if !item.reason.trim().is_empty() {
        return item.reason.clone();
    }
    match item.source {
        EvidenceSource::Owner => copy(
            "You selected or edited this value in the draft.",
            "你在这份草稿里选择或修改了这个值。",
        ),
        EvidenceSource::Text => copy(
            "The model attributed this field to your message.",
            "模型将这个字段归因于你的描述。",
        ),
        EvidenceSource::Image => copy(
            "The model attributed this field to an attached image.",
            "模型将这个字段归因于所附图片。",
        ),
        EvidenceSource::History => copy(
            "The model used the recent records shared for this request.",
            "模型参考了本次识别获准使用的最近记录。",
        ),
        EvidenceSource::Favorite => copy(
            "The model used favorites shared for this request.",
            "模型参考了本次识别获准使用的常吃餐食。",
        ),
        EvidenceSource::Inferred => copy(
            "The model inferred this value. Check it before saving.",
            "这是模型的推断，请在保存前核对。",
        ),
    }
    .into()
}

/// A review consumes uncertain fields alongside their pickers. Everything
/// without a matching control stays visible in the source list below.
#[derive(Default)]
pub(super) struct Sources<'a>(Vec<&'a FieldEvidence>);

fn uncertain(item: &FieldEvidence) -> bool {
    matches!(
        item.source,
        EvidenceSource::Inferred | EvidenceSource::History
    )
}

impl<'a> Sources<'a> {
    pub fn new(draft: &'a Draft, index: usize) -> Self {
        Self(draft.evidence.get(index).into_iter().flatten().collect())
    }

    pub fn take(&mut self, key: &str) -> Option<&'a FieldEvidence> {
        let i = self
            .0
            .iter()
            .position(|item| item.field == key && uncertain(item))?;
        Some(self.0.remove(i))
    }
}

/// The explanation and the picker are siblings, never nested tap targets.
pub(super) fn source_row(
    item: &FieldEvidence,
    field: &str,
    choice: Option<AnyElement>,
) -> AnyElement {
    let field = field.to_owned();
    let source = source_label(&item.source);
    let title = format!("{field} · {source}");
    let open = signal(false);
    let inline = choice.is_some();
    let source_tint = if uncertain(item) {
        color::caution()
    } else {
        color::muted()
    };
    let trigger = nsh_base::button()
        .accessibility_label(Some(title.into()))
        .expanded(move || Some(open.get()))
        .on_press(move || open.update(|v| *v = !*v))
        .min_h(px(48.0))
        .flex_row()
        .gap_2()
        .items_center()
        .active(|s| s.opacity(0.65))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .when(inline, |s| s.max_w(relative(0.5)))
        .when(!inline, |s| s.flex_1())
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .when(!inline, |s| s.flex_1().justify_between())
                .child(
                    text(field)
                        .typo(if inline { Type::Body } else { Type::Subhead })
                        .text_color(if inline {
                            color::muted()
                        } else {
                            color::body()
                        }),
                )
                .child(text(source).typo(Type::Subhead).text_color(source_tint)),
        )
        .child(crate::ui::surface::disclosure_chevron(open));
    crate::ui::surface::reveal(
        open,
        text(reason(item))
            .pb_2()
            .typo(Type::Subhead)
            .text_color(color::body()),
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(trigger)
            .child(choice),
    )
    .into_element()
}

fn sources(fields: Vec<&FieldEvidence>) -> View {
    view().children(
        fields
            .into_iter()
            .map(|item| source_row(item, label(&item.field), None)),
    )
}

pub(super) fn choose_day(
    requested: Day,
    proposed: Day,
    index: usize,
    live: Signal<Draft>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let with_year = requested.0.year() != proposed.0.year()
        || requested.0.year() != crate::infrastructure::clock::today().0.year();
    let option = move |label: &'static str, day: Day| {
        Btn::secondary()
            .size(crate::ui::Size::Small)
            .label(move || format!("{label} · {}", s().axis_date(day, with_year)).into())
            .disabled(crate::features::assistant::busy)
            .on_press(move || {
                let mut next = live.get_untracked();
                if next.status != Status::Ready
                    || next.conflicting_day(index, Some(requested)).is_none()
                    || next.records[index].day() != proposed
                {
                    return;
                }
                if !next.choose_day(index, day) {
                    error.set(Some(super::editor::day_conflict_error()));
                    return;
                }
                save_approval(next, live, error);
            })
            .min_h(px(48.0))
            .flex_grow(1.0)
    };
    view()
        .gap_1()
        .child(
            text(copy("Which date should this use?", "请选择记入日期"))
                .typo(Type::Callout)
                .text_color(color::ink()),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(option(copy("Selected", "补记"), requested))
                .child(option(copy("Draft", "草稿"), proposed)),
        )
}

fn save_approval(next: Draft, live: Signal<Draft>, error: Signal<Option<String>>) {
    match capture::put(next.clone()) {
        Ok(()) => {
            haptic(nsh_core::Haptic::Selection);
            error.set(None);
            live.set(next);
        }
        Err(cause) => {
            log::error!("capture: could not keep approval: {cause}");
            error.set(Some(s().error_transaction_storage.into()));
        }
    }
}

pub(super) fn field_sources(
    fields: Sources<'_>,
    draft: &Draft,
    index: usize,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> AnyElement {
    let mut pane = view().gap_1();
    if !fields.0.is_empty() {
        let (check, supplied): (Vec<_>, Vec<_>) =
            fields.0.into_iter().partition(|item| uncertain(item));
        if !check.is_empty() {
            pane = pane.child(sources(check));
        }
        if !supplied.is_empty() {
            let open = signal(false);
            pane = pane.child(crate::ui::surface::reveal(
                open,
                sources(supplied),
                nsh_base::button()
                    .expanded(move || Some(open.get()))
                    .on_press(move || open.update(|value| *value = !*value))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .min_h(px(48.0))
                    .active(|s| s.opacity(0.65))
                    .child(
                        text(copy("Field sources", "查看来源"))
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                    )
                    .child(crate::ui::surface::disclosure_chevron(open)),
            ));
        }
    }
    let record = &draft.records[index];
    for (field, proposed) in match record {
        Record::Money { draft: d, .. } => vec![
            ("account", d.account.as_ref()),
            ("other_account", d.other_account.as_ref()),
        ],
        Record::Trade { cash, .. } => vec![("cash", cash.as_ref())],
        Record::Balance { account, .. } => vec![("account", Some(account))],
        _ => vec![],
    } {
        let destination = field == "other_account";
        if let Some(account) = proposed.filter(|a| {
            draft.account_needs_approval(
                index,
                field,
                &crate::features::finance::ledger::active_accounts(),
            ) && capture::accepts_account(record, destination, a)
        }) {
            let proposed = account.clone();
            let name = crate::features::finance::ui::transactions::selected_account_label(account);
            pane = pane.child(
                Btn::secondary()
                    .label(move || {
                        format!("{} · {}", copy("Use this account", "使用此账户"), name).into()
                    })
                    .on_press(move || {
                        let mut next = live.get_untracked();
                        if next.status != Status::Ready
                            || !next.account_needs_approval(
                                index,
                                field,
                                &crate::features::finance::ledger::active_accounts(),
                            )
                        {
                            return;
                        }
                        let current = match (next.records.get(index), field) {
                            (Some(Record::Money { draft, .. }), "account") => {
                                draft.account.as_ref()
                            }
                            (Some(Record::Money { draft, .. }), "other_account") => {
                                draft.other_account.as_ref()
                            }
                            (Some(Record::Trade { cash, .. }), "cash") => cash.as_ref(),
                            (Some(Record::Balance { account, .. }), "account") => Some(account),
                            _ => None,
                        };
                        if current != Some(&proposed)
                            || !capture::accepts_account(
                                &next.records[index],
                                destination,
                                &proposed,
                            )
                        {
                            return;
                        }
                        next.mark_owner_field(index, field);
                        next.correction = input.get_untracked();
                        save_approval(next, live, error);
                    }),
            );
        }
    }
    pane.into_element()
}
