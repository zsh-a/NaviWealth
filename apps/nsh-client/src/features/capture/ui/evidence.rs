//! Field-level provenance and explicit acceptance of a proposed funding account.
use crate::{
    features::capture::{
        capture_evidence::{EvidenceSource, FieldEvidence, account},
        model::{Draft, Status},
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
pub(super) struct Sources<'a> {
    items: Vec<&'a FieldEvidence>,
    review: Option<Review<'a>>,
}

struct Review<'a> {
    draft: &'a Draft,
    index: usize,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
}

pub(super) struct AccountField<'a> {
    pub source: Option<&'a FieldEvidence>,
    pub approval: Option<AnyElement>,
}

fn uncertain(item: &FieldEvidence) -> bool {
    matches!(
        item.source,
        EvidenceSource::Inferred | EvidenceSource::History
    )
}

impl<'a> Sources<'a> {
    pub fn new(
        draft: &'a Draft,
        index: usize,
        live: Signal<Draft>,
        input: Signal<String>,
        error: Signal<Option<String>>,
    ) -> Self {
        Self {
            items: draft.evidence.get(index).into_iter().flatten().collect(),
            review: Some(Review {
                draft,
                index,
                live,
                input,
                error,
            }),
        }
    }

    pub fn account(&mut self, key: &'static str) -> AccountField<'a> {
        AccountField {
            source: self.take(key),
            approval: self.review.as_ref().and_then(|review| review.approval(key)),
        }
    }

    pub fn take(&mut self, key: &str) -> Option<&'a FieldEvidence> {
        let i = self
            .items
            .iter()
            .position(|item| item.field == key && uncertain(item))?;
        Some(self.items.remove(i))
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

pub(super) fn save_approval(next: Draft, live: Signal<Draft>, error: Signal<Option<String>>) {
    match capture::put(next.clone()) {
        Ok(()) => {
            crate::ui::haptics::selection();
            error.set(None);
            live.set(next);
        }
        Err(cause) => {
            log::error!("capture: could not keep approval: {cause}");
            error.set(Some(s().error_transaction_storage.into()));
        }
    }
}

pub(super) fn field_sources(fields: Sources<'_>) -> AnyElement {
    let mut pane = view().gap_1();
    if !fields.items.is_empty() {
        let (check, supplied): (Vec<_>, Vec<_>) =
            fields.items.into_iter().partition(|item| uncertain(item));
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
    pane.into_element()
}

impl Review<'_> {
    fn approval(&self, field: &'static str) -> Option<AnyElement> {
        let Self {
            draft,
            index,
            live,
            input,
            error,
        } = *self;
        let record = &draft.records[index];
        let proposed = account(record, field)?;
        let destination = field == "other_account";
        if !draft.account_needs_approval(
            index,
            field,
            &crate::features::finance::ledger::active_accounts(),
        ) || !capture::accepts_account(record, destination, proposed)
        {
            return None;
        }
        let name = crate::features::finance::ui::transactions::selected_account_label(proposed);
        let proposed = proposed.clone();
        Some(
            nsh_base::button()
                .accessibility_label(Some(
                    format!("{} · {name}", copy("Use this account", "使用此账户")).into(),
                ))
                .min_h(px(48.0))
                .min_w(px(48.0))
                .items_center()
                .justify_center()
                .active(|s| s.opacity(0.65))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::accent_ink()))
                .child(
                    view()
                        .rounded_full()
                        .bg(color::accent_soft())
                        .px_3()
                        .py_1()
                        .child(
                            text(copy("Use", "采用"))
                                .typo(Type::Label)
                                .text_color(color::accent_ink()),
                        ),
                )
                .on_press(move || {
                    let mut next = live.get_untracked();
                    let Some(current) = next.records.get(index) else {
                        return;
                    };
                    if next.status != Status::Ready
                        || next.pending_ask_user().is_some()
                        || account(current, field) != Some(&proposed)
                        || !next.account_needs_approval(
                            index,
                            field,
                            &crate::features::finance::ledger::active_accounts(),
                        )
                        || !capture::accepts_account(current, destination, &proposed)
                    {
                        return;
                    }
                    next.mark_owner_field(index, field);
                    next.correction = input.get_untracked();
                    save_approval(next, live, error);
                })
                .into_element(),
        )
    }
}
