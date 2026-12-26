//! Reprice an already proposed meal locally. A payment, like a photo, is
//! evidence: linking it by itself must not replace the owner's portions.
use crate::{
    features::{
        assistant::memory::pricing,
        capture::model::{Draft, PortionBasis, Record, Status},
        dining::PaymentProposal,
    },
    i18n::{catalog::copy, format},
    ui::{Btn, Type, Typo, color, field::number_input, surface},
};
use navi_finance::{currency::Currency, money};
use navi_health::nutrition::allocate_grams;
use nsh_core::prelude::*;

pub(super) fn preview(
    record: &Record,
    index: usize,
    live: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> Option<AnyElement> {
    let Record::Meal {
        payment: Some(link),
        day,
        estimate,
        portion: None,
        ..
    } = record
    else {
        return None;
    };
    let (Currency::CNY, paid) = link.entry.purchase()? else {
        return None;
    };
    if estimate
        .foods
        .iter()
        .any(|f| f.estimated_grams.is_some_and(|g| g != f.grams))
    {
        return None;
    }
    let price = pricing::for_meal(&link.entry.payee, *day)?;
    let share = money::shared_cost(paid, link.diners, 1, 0)?;
    let original: Vec<_> = estimate.foods.iter().map(|f| f.grams).collect();
    let expected = record.clone();
    let whole = link.diners == 1 && !link.delivery;
    let open = signal(false);
    let charge = signal(if whole {
        money::format(share)
    } else {
        String::new()
    });
    let rate = format!("¥{} / {} g", money::format(price.minor), price.grams);
    let grams = move || {
        let amount = money::parse(&charge.get(), false).filter(|n| *n <= share)?;
        let tenths = money::weighed_tenths(amount, price.minor, price.grams)?;
        Some(format::field_number(f64::from(tenths) / 10.))
    };
    let body = view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(copy("Weighed food only", "仅称重餐费"))
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(view().w(px(124.)).child(number_input(
                    charge,
                    "CNY",
                    copy("Weighed food charge", "称重餐费"),
                ))),
        )
        .child(
            text(format!(
                "{rate} · {}",
                copy("Exclude drinks and fees", "不含饮料、配送费等")
            ))
            .typo(Type::Subhead)
            .text_color(color::muted()),
        )
        .child(
            Btn::inline()
                .label(move || match grams() {
                    Some(g) => format!("{} {g} g", copy("Apply", "应用")).into(),
                    None => format!("{} ¥{}", copy("Up to", "最多"), money::format(share)).into(),
                })
                .disabled(move || grams().is_none())
                .on_press(move || {
                    let mut next = live.get_untracked();
                    if next.status != Status::Ready
                        || next.pending_ask_user().is_some()
                        || next.extension_origin.is_some()
                        || next.records.get(index) != Some(&expected)
                    {
                        return;
                    }
                    let Record::Meal {
                        payment: Some(link),
                        estimate,
                        portion,
                        day,
                        ..
                    } = &mut next.records[index]
                    else {
                        return;
                    };
                    if pricing::for_meal(&link.entry.payee, *day).as_ref() != Some(&price)
                        || PaymentProposal::prepare(&link.entry.id, link.diners, link.delivery)
                            .as_deref()
                            != Ok(link.as_ref())
                    {
                        error.set(Some(
                            copy(
                                "Payment or price changed. Review it again.",
                                "付款或单价已变更，请重新核对。",
                            )
                            .into(),
                        ));
                        return;
                    }
                    let Some(amount) =
                        money::parse(&charge.get_untracked(), false).filter(|n| *n <= share)
                    else {
                        return;
                    };
                    let Some(weights) = money::weighed_tenths(amount, price.minor, price.grams)
                        .and_then(|g| allocate_grams(&original, g))
                    else {
                        error.set(Some(
                            copy(
                                "Check the charge and portion sizes.",
                                "请核对称重金额和各项分量。",
                            )
                            .into(),
                        ));
                        return;
                    };
                    for (food, g) in estimate.foods.iter_mut().zip(weights) {
                        food.grams = g;
                        food.estimated_grams = Some(g);
                    }
                    *portion = Some(Box::new(PortionBasis {
                        amount,
                        price: price.minor,
                        currency: Some(Currency::CNY),
                        basis_grams: price.grams,
                        from_payment: true,
                        original_grams: original.clone(),
                        memory_revision: Some(price.revision.clone()),
                    }));
                    next.mark_owner_field(index, "grams");
                    next.correction = input.get_untracked();
                    super::evidence::save_approval(next, live, error);
                })
                .self_start(),
        );
    Some(
        surface::reveal(
            open,
            body,
            surface::disclosure(open, move || {
                let label = copy("Estimate by price", "按单价换算");
                if let Some(g) = grams() {
                    format!("{label} · {g} g").into()
                } else {
                    label.into()
                }
            }),
        )
        .into_element(),
    )
}
