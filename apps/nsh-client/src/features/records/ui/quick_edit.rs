//! Optional targets share a compact editor. A blank value clears the
//! target; each caller supplies its own parser and range.

use crate::{
    features::{finance::ledger as finance, settings::preferences as settings},
    i18n::{
        catalog::copy,
        format::{field_number, parse_number},
        s,
    },
    ui::{
        Btn,
        field::{note, solo_number},
        sheet::{SheetMode, initial_focus, retained_after_close, sheet_header, task_sheet},
        toast::show_toast,
    },
};
use nsh_core::prelude::*;

struct Target {
    title: &'static str,
    unit: &'static str,
    hint: &'static str,
    error: &'static str,
    saved: &'static str,
}

fn form<T: PartialEq + 'static>(
    open: Signal<bool>,
    target: Target,
    current: Option<String>,
    parse: impl Fn(&str) -> Option<T> + Copy + 'static,
    apply: impl Fn(Option<T>) -> Result<(), String> + Copy + 'static,
) -> impl IntoElement {
    let draft = signal(current.unwrap_or_default());
    let value = move || {
        draft.with(|text| {
            if text.trim().is_empty() {
                Ok(None)
            } else {
                parse(text).map(Some).ok_or(())
            }
        })
    };
    let invalid = move || value().is_err();
    let initial = stored(untracked(value));
    let changed = move || initial.with(|saved| *saved != value());
    let asking = signal(false);
    let close = move || {
        dismiss_keyboard();
        open.set(false);
    };
    let cancel = move || {
        if untracked(changed) {
            crate::ui::feedback::confirm_discard(asking, close);
        } else {
            close();
        }
    };
    let Target {
        title,
        unit,
        hint,
        error,
        saved,
    } = target;
    let save = move || {
        if !open.get_untracked() || asking.get_untracked() || !untracked(changed) {
            return false;
        }
        let Ok(next) = untracked(value) else {
            return false;
        };
        if let Err(error) = apply(next) {
            show_toast(error, None);
            return false;
        }
        show_toast(saved, None);
        close();
        true
    };
    task_sheet(
        move || open.get(),
        cancel,
        || SheetMode::Compact,
        sheet_header(move || title.into(), None, || s().close.into(), cancel),
        view()
            .gap_2()
            .child(solo_number(
                draft,
                move || unit,
                move || title,
                initial_focus(),
                invalid,
                save,
            ))
            .child(note(
                move || Some(if invalid() { error } else { hint }.into()),
                invalid,
            )),
        Btn::primary()
            .label(|| copy("Save", "保存").into())
            .disabled(move || invalid() || !changed())
            .on_save(save),
    )
}

/// The daily intake goal, from Today's goal line.
pub fn goal_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| goal_form(open).into_element(),
        closed,
    )
}

fn goal_form(open: Signal<bool>) -> impl IntoElement {
    form(
        open,
        Target {
            title: s().daily_goal,
            unit: s().kcal,
            hint: s().goal_note,
            error: s().error_goal,
            saved: copy("Daily goal saved", "每日目标已保存"),
        },
        untracked(settings::goal).map(field_number),
        |text| parse_number(text).filter(|v| settings::GOAL_RANGE.contains(v)),
        |value| settings::edit(|s| s.goal_kcal = value),
    )
}

/// The optional goal weight, from the body profile Settings page.
pub fn weight_goal_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| weight_goal_form(open).into_element(),
        closed,
    )
}

fn weight_goal_form(open: Signal<bool>) -> impl IntoElement {
    form(
        open,
        Target {
            title: s().goal_weight,
            unit: "kg",
            hint: s().goal_weight_note,
            error: s().error_weight,
            saved: copy("Goal weight saved", "目标体重已保存"),
        },
        untracked(settings::goal_kg).map(field_number),
        |text| parse_number(text).filter(|v| navi_health::weight::records::valid_kg(*v)),
        |value| settings::edit(|s| s.goal_kg = value),
    )
}

/// The monthly spending budget, from Review's budget line.
pub fn budget_sheet(closed: impl Fn() + 'static) -> impl IntoElement {
    let open = signal(true);
    retained_after_close(
        move || open.get().then_some(()),
        move |_| budget_form(open).into_element(),
        closed,
    )
}

fn budget_form(open: Signal<bool>) -> impl IntoElement {
    form(
        open,
        Target {
            title: copy("Monthly budget", "每月预算"),
            unit: "CNY",
            hint: copy(
                "Spending in CNY each calendar month. Leave empty to remove it.",
                "每个自然月的人民币支出。留空则移除。",
            ),
            error: copy(
                "Enter an amount like 6000 or 6000.50.",
                "请输入金额，例如 6000 或 6000.50。",
            ),
            saved: copy("Monthly budget saved", "每月预算已保存"),
        },
        untracked(finance::monthly_budget).map(navi_finance::money::format),
        |text| {
            navi_finance::money::parse(text.trim(), false)
                .filter(|v| navi_finance::repository::valid_budget(*v))
        },
        finance::set_monthly_budget,
    )
}
