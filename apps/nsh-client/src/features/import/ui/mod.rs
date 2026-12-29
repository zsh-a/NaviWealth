//! Structured files never use recognition. Review is durable and explicit.
use crate::{
    features::{
        finance::{
            ledger as finance,
            ui::transactions::{
                account_option_with_purpose, purpose_field, selected_account_label,
            },
        },
        import::statement_import as data,
    },
    i18n::{s, statement_import as tr},
    infrastructure::{clock, tasks},
    shell::{
        components::{
            detail_kit,
            parts::{status_bar, task_footer, top_bar},
        },
        nav,
    },
    ui::{
        Btn, Icon, Type, Typo, color, compact,
        confirm::destructive,
        feedback::{Tone, badge, empty_state},
        field::{field, text_input},
        icon,
        segmented::{Segment, segmented},
        sheet::{SheetMode, retained, sheet_back, sheet_header, task_sheet},
        space,
        surface::{card, hairline, row_button},
        toggle::bound_switch,
    },
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose, defaults},
    currency::Currency,
    import::{
        Candidate, ExactMatch, Status, Summary, matching_kept,
        store::{Correction, Draft, Receipt, Resolution},
    },
    statement::{self, Kind, Provider},
};
use navi_health::meal::Day;
use nsh_base::{checkbox, collapsible, nav_page};
use nsh_core::{element::NavPage, prelude::*};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc, sync::Arc};

fn confirm_import(draft: &Draft) -> Result<Option<Receipt>, String> {
    let result = data::confirm(draft);
    crate::ui::haptics::outcome(matches!(result, Ok(Some(_))));
    result
}

pub(crate) fn undo_capture(receipt: &Rc<Receipt>) {
    let message = if data::automatic::undo(receipt).is_ok() {
        tr::copy("Receipts returned to pending review", "凭证已退回待核对")
    } else {
        tr::copy(
            "Could not undo. Check the saved records.",
            "未能撤销，请核对已记账的记录。",
        )
    };
    crate::ui::toast::show_toast(message, None);
}

#[derive(Clone, PartialEq)]
enum Panel {
    Ocr,
    Method(String),
    RowMethod(usize, String),
    Row(usize),
    Other(usize),
}

impl Panel {
    fn parent(&self) -> Option<Self> {
        match self {
            Self::RowMethod(i, _) | Self::Other(i) => Some(Self::Row(*i)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReviewFilter {
    All,
    Outstanding,
    Matched,
    Ready,
    Conflicts,
    Attention,
    Duplicates,
    Skipped,
}

impl ReviewFilter {
    fn initial() -> Self {
        let rows = data::rows();
        if data::current().is_some_and(|d| !d.receipt_batch)
            && rows.iter().any(|c| Self::Matched.matches(c))
            && rows.iter().any(|c| Self::Outstanding.matches(c))
        {
            Self::Outstanding
        } else {
            Self::All
        }
    }

    fn matches(self, row: &Candidate) -> bool {
        match self {
            Self::All => true,
            Self::Outstanding => !Self::Matched.matches(row),
            Self::Matched => {
                row.status == Status::Duplicate && matches!(row.exact, Some(ExactMatch::Journal(_)))
            }
            Self::Ready => row.status == Status::New,
            Self::Conflicts => row.status == Status::Conflict,
            Self::Attention => matches!(row.status, Status::NeedsAccount | Status::NeedsAttention),
            Self::Duplicates => {
                row.status == Status::PossibleDuplicate
                    || (row.status == Status::Duplicate && !Self::Matched.matches(row))
            }
            Self::Skipped => false,
        }
    }
}

/// Take the first unresolved action when nothing can be imported yet.
/// Opening a possible match never selects it; the owner reviews the evidence.
fn next_review(rows: &[Candidate]) -> Option<(Panel, &'static str)> {
    let (index, row) = rows
        .iter()
        .enumerate()
        .min_by_key(|(_, row)| match row.status {
            Status::NeedsAccount => 0,
            Status::NeedsAttention => 1,
            Status::PossibleDuplicate => 2,
            Status::Conflict => 3,
            _ => 4,
        })?;
    match row.status {
        Status::NeedsAccount => Some((
            Panel::Method(row.method.clone()),
            tr::copy("Choose payment account", "选择付款账户"),
        )),
        Status::NeedsAttention => Some((Panel::Row(index), tr::copy("Review payment", "核对交易"))),
        Status::Conflict => Some((Panel::Row(index), tr::copy("Compare amounts", "核对金额"))),
        Status::PossibleDuplicate => Some((
            Panel::Row(index),
            tr::copy("Review possible duplicate", "核对疑似重复"),
        )),
        _ => None,
    }
}

#[derive(Clone, PartialEq)]
struct Confirmation {
    draft: Arc<Draft>,
    summary: Summary,
    outside_filter: usize,
}

/// The source of the confirmed batch owns the receipt and undo wording,
/// even when the review was opened from a different entry point.
#[derive(PartialEq)]
struct SavedBatch {
    saved: Receipt,
    payments: bool,
}

fn fail(error: Signal<Option<String>>, result: Result<(), String>) {
    if let Err(reason) = result {
        let message = if reason == "refund purchase changed" {
            tr::copy(
                "Check the linked purchase and remaining amount, or unlink the refund first.",
                "请核对原消费和剩余可退金额，或先取消退款关联。",
            )
        } else {
            tr::failed()
        };
        error.set(Some(message.into()));
    }
}

pub fn statement_import_page(receipts_first: bool, focus: Option<usize>) -> NavPage {
    let panel = signal(None::<Panel>);
    let confirmation = signal(None::<Confirmation>);
    let receipt = signal(None::<Rc<SavedBatch>>);
    let error = signal(None::<String>);
    let busy = signal(false);
    let filter = signal(untracked(ReviewFilter::initial));
    let readers_open = signal(false);
    let opened = RefCell::new((None::<Arc<statement::Report>>, BTreeSet::new()));
    effect(move || {
        let report = data::current()
            .filter(|draft| draft.receipt_batch)
            .and_then(|_| data::report());
        let mut opened = opened.borrow_mut();
        if let Some(report) = report {
            if opened
                .0
                .as_ref()
                .is_none_or(|old| !Arc::ptr_eq(old, &report))
            {
                data::review_opened(&report, &mut opened.1);
                opened.0 = Some(report);
            }
        } else {
            opened.0 = None;
            opened.1.clear();
        }
    });
    let review_receipts = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        tasks::spawn_app(async move {
            if data::refresh_receipt_batch().await.is_err() {
                error.try_set(Some(tr::failed().into()));
            } else if let Some(draft) = data::current()
                && data::ocr_source(&draft).is_some_and(|source| source.needs_review())
            {
                panel.try_set(Some(Panel::Ocr));
            } else if data::receipt_count() == 1
                && let Some(draft) = data::current().filter(|d| d.receipt_batch)
                && let [row] = data::rows().as_slice()
                && let Some(action) = data::review_action(row, &draft.rules, || {
                    draft.payment_candidates(0).next().is_some()
                })
            {
                let next = match action {
                    navi_extensions::ReceiptAction::Account => Panel::Method(row.method.clone()),
                    _ => Panel::Row(0),
                };
                panel.try_set(Some(next));
            }
            busy.try_set(false);
        });
    };
    if receipts_first && untracked(data::receipt_count) > 0 {
        crate::ui::toast::clear_notice();
        if let Some(index) = focus {
            if let Some(draft) = untracked(data::current) {
                if data::ocr_source(&draft).is_some_and(|source| source.needs_review()) {
                    panel.set(Some(Panel::Ocr));
                } else if draft.companions.is_empty() {
                    panel.set(Some(Panel::Row(index)));
                }
            }
        } else {
            review_receipts();
        }
    }
    let open_panel = move |next| {
        error.set(None);
        panel.set(Some(next));
    };
    let close_panel = move || {
        dismiss_keyboard();
        panel.set(None);
    };
    let resolve = move |draft: &Draft, i, decision| {
        let linked = decision == Resolution::Link;
        let resolved = match data::resolve_duplicate(draft, i, decision) {
            Ok(Some(resolved)) => resolved,
            Ok(None) => {
                close_panel();
                error.set(Some(tr::stale().into()));
                return;
            }
            Err(_) => {
                error.set(Some(
                    tr::copy(
                        "Could not update this receipt. Try again.",
                        "未能更新凭证，请重试。",
                    )
                    .into(),
                ));
                return;
            }
        };
        close_panel();
        filter.set(ReviewFilter::All);
        if !data::has_draft() {
            if data::receipt_count() == 0 {
                nav::pop();
            } else {
                review_receipts();
            }
        }
        crate::ui::toast::show_toast(
            if linked {
                tr::copy(
                    "Linked to existing payment. No new expense.",
                    "已关联原交易，未新增支出",
                )
            } else {
                tr::copy(
                    "Receipt removed. Journal unchanged.",
                    "已移出这张凭证，账本未变",
                )
            },
            Some((
                tr::copy("Undo", "撤销").into(),
                Rc::new(move || {
                    let message = if data::undo_resolution(&resolved).is_ok() {
                        if linked {
                            tr::copy("Payment link undone", "已撤销关联")
                        } else {
                            tr::copy("Receipt returned to pending review", "凭证已退回待核对")
                        }
                    } else {
                        tr::copy("Could not restore this receipt", "未能恢复这张凭证")
                    };
                    crate::ui::toast::show_toast(message, None);
                }),
            )),
        );
    };
    let back_panel = move || {
        dismiss_keyboard();
        panel.set(panel.get_untracked().and_then(|p| p.parent()));
    };
    let pick = move |reader: data::Reader| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        tasks::spawn_app(async move {
            let request = nsh_core::picker::FilePickRequest::default()
                .max_size(reader.max_file_bytes() as u64)
                .filter(nsh_core::file_dialog::FileFilter::new(
                    "Statement",
                    reader.suffixes(),
                ));
            let files = pick_files(request).await;
            if let Some(file) = files.first() {
                if file.status != nsh_core::picker::PickedStatus::Read {
                    error.try_set(Some(
                        tr::copy(
                            "The statement file exceeds the reader's size limit.",
                            "账单文件超出解析器允许的大小。",
                        )
                        .into(),
                    ));
                } else if let Err(failure) =
                    data::open_reader(reader, file.name.clone(), file.data.bytes().to_vec()).await
                {
                    readers_open.try_set(true);
                    error.try_set(Some(open_error(failure).into()));
                } else {
                    filter.try_set(ReviewFilter::initial());
                }
            }
            busy.try_set(false);
        });
    };
    let back = move || {
        if confirmation.get_untracked().is_some() {
            confirmation.set(None);
        } else if panel.get_untracked().is_some() {
            back_panel();
        } else if !busy.get_untracked() {
            nav::pop();
        }
    };
    let page_title = move || {
        if let Some(payments) = receipt.with(|batch| batch.as_ref().map(|r| r.payments)) {
            if payments {
                tr::copy("Payment summary", "记账结果")
            } else {
                tr::copy("Import summary", "导入结果")
            }
        } else if data::current().map_or(receipts_first, |draft| draft.receipt_batch) {
            tr::copy("Confirm payments", "确认记账")
        } else {
            tr::title()
        }
    };
    nav_page()
        .title(move || SharedString::from(page_title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(crate::ui::surface::viewport()
            .child(top_bar(move || page_title().into(), back, None))
            .child(crate::ui::surface::form_scroll().flex_1().min_h(px(0.0))
                .child(view().px(px(space::GUTTER)).pt_3().pb_6().gap_4()
                    .child(when(move || error.get().is_some(), move || error_message(error)))
                    .child(dynamic(move || {
                        if let Some(saved) = receipt.get() {
                            return receipt_body(saved, receipt, error).into_element();
                        }
                        if let Some(draft) = data::current() {
                            return review_body(draft, filter, open_panel, error).into_element();
                        }
                        if receipts_first && busy.get() {
                            return view().items_center().pt(px(24.0))
                                .child(crate::ui::feedback::spinner(18., color::accent()))
                                .into_element();
                        }
                        entry_body(pick, busy, review_receipts, readers_open).into_element()
                    }))))
            .child(when(move || panel.get().is_none() && confirmation.get().is_none(), || view().px(px(space::GUTTER)).child(crate::ui::toast::toast_inline())))
            .child(when(move || data::current().is_some() && receipt.get().is_none(), move || {
                dynamic(move || {
                    let summary = data::selected_summary();
                    let rows = data::rows();
                    let pending = rows.iter().filter(|c| ReviewFilter::Attention.matches(c) || c.status == Status::Conflict).count();
                    let count = summary.count;
                    let draft = data::current();
                    let is_receipt_batch = draft.as_ref().is_some_and(|draft| draft.receipt_batch);
                    let comparing = draft.as_ref().is_some_and(|d| !d.companions.is_empty());
                    let undecided = comparing && draft.as_ref().is_some_and(|d| d.combine.is_none());
                    let visible = filter.get();
                    let outside_filter = if visible == ReviewFilter::All { 0 } else {
                        data::current().map_or(0, |draft| rows.iter().enumerate()
                            .filter(|(i,c)| draft.is_selected(*i,c) && !visible.matches(c)).count())
                    };
                    let discard = move || {
                        tasks::spawn_app(async move {
                            if destructive(
                                if comparing { tr::copy("Discard the primary receipt?", "放弃主凭证？") } else if is_receipt_batch { tr::copy("Discard all receipts in this batch?", "放弃本批全部凭证？") } else { tr::copy("Discard import?", "放弃导入？") },
                                if comparing { tr::copy("Only the first receipt will be removed. The others stay pending.", "只移出第一张凭证，其他凭证仍待核对。") } else if is_receipt_batch { tr::copy("This removes even unselected receipts from pending review. Saved records stay unchanged.", "包括未勾选的凭证，都会从待核对中移除。已记账的记录不受影响。") } else { tr::copy("No transactions have been saved. The draft and its unconfirmed mappings will be removed.", "尚未记账。将删除草稿和未确认的账户关联。") },
                                s().cancel,
                                tr::copy("Discard", "放弃"),
                            ).await {
                                match data::discard() {
                                    Ok(()) => nav::pop(),
                                    Err(_) => error.set(Some(tr::failed().into())),
                                }
                            }
                        });
                    };
                    let single = is_receipt_batch && rows.len() == 1;
                    let required = if draft.as_deref().and_then(data::ocr_source).is_some_and(|source|source.needs_review()) {
                        Some((Panel::Ocr,tr::copy("Check screenshot", "核对截图")))
                    } else if count == 0 && !undecided { next_review(&rows) } else { None };
                    let primary_label = if let Some((_, label)) = &required { (*label).to_owned() }
                        else if undecided { tr::copy("Compare receipts first", "请先核对付款凭证").into() }
                        else if count == 0 && rows.iter().all(|c| c.status == Status::Duplicate) {
                            tr::copy("No new transactions", "没有新交易").into()
                        }
                        else if count == 0 { tr::copy("Select transactions", "请选择交易").into() }
                        else if draft.as_ref().is_some_and(|d| d.combine == Some(true)) { tr::copy("Save one payment", "确认记为一笔").into() }
                        else if single { tr::copy("Confirm payment", "确认记账").into() }
                        else { tr::count_label(if is_receipt_batch { tr::copy("Confirm", "确认记账") } else { tr::copy("Import", "导入") }, count) };
                    let can_confirm = count > 0 || required.is_some();
                    task_footer(view().gap_2().test_id("import-summary")
                            .child((!single && count > 0).then(|| view().flex_row().flex_wrap().items_center().gap_2()
                                .child(text(tr::count_label(tr::copy("Selected", "已选"), count)).typo(Type::Headline).tabular_nums().text_color(color::ink()))
                                .child(summary_lines(&summary).into_element())))
                            .child((!single && pending > 0).then(|| text(tr::pending(pending, count > 0)).typo(Type::Caption).text_color(color::caution())))
                            .child((is_receipt_batch && outside_filter > 0).then(|| text(tr::outside_filter(outside_filter)).typo(Type::Caption).text_color(color::caution())))
                            .child(view().flex_row().gap_2().items_center()
                                .child(Btn::ghost().label(|| tr::copy("Discard", "放弃").into()).on_press(discard))
                                .child(view().flex_1().child(Btn::primary().label(move || primary_label.clone().into())
                                    .disabled(move || !can_confirm || busy.get())
                                    .on_press_silent(move || {
                                        if let Some((panel, _)) = &required { open_panel(panel.clone()); return; }
                                        let Some(draft) = data::current() else { return };
                                        error.set(None);
                                        if draft.receipt_batch {
                                            match confirm_import(&draft) {
                                                Ok(Some(saved)) => {
                                                    let remaining = untracked(data::receipt_count);
                                                    if remaining > 0 {
                                                        crate::ui::toast::show_toast(
                                                            tr::saved(saved.entries().len()),
                                                            Some((tr::copy("Undo", "撤销记账").into(), Rc::new(move || {
                                                                let message = if data::undo(&saved).is_ok() {
                                                                    tr::copy("Receipts returned to pending review", "凭证已退回待核对")
                                                                } else {
                                                                    tr::copy("Could not undo. Check the saved records.", "未能撤销，请核对已记账的记录。")
                                                                };
                                                                crate::ui::toast::show_toast(message, None);
                                                            }))),
                                                        );
                                                        filter.set(ReviewFilter::All);
                                                        review_receipts();
                                                    } else {
                                                        receipt.set(Some(Rc::new(SavedBatch { saved, payments: true })));
                                                    }
                                                }
                                                Ok(None) => error.set(Some(tr::stale().into())),
                                                Err(_) => error.set(Some(tr::failed().into())),
                                            }
                                        } else {
                                            confirmation.set(Some(Confirmation { draft, summary: data::selected_summary(), outside_filter }));
                                        }
                                    }))))
                        )
                    .into_element()
                })
            }))
            .child(retained(move || panel.get(), move |p| {
                let editing = !matches!(p, Panel::Row(_));
                let title_panel = p.clone();
                let nested_back = p.parent().map(|_| sheet_back(|| s().back.into(), back_panel));
                // Mount the form and its footer together so the keyboard can
                // resize the scroll area without resetting the account name.
                let (content, actions) = if let Panel::Row(i) = p {
                    let edits_open = signal(false);
                    (view().child(dynamic(move || edit_row(i, panel, error, edits_open, resolve).into_element())),
                     view().child(dynamic(move || panel_actions(Panel::Row(i), panel, error, move |draft, i| resolve(draft, i, Resolution::Dismiss)).into_element())))
                } else if p == Panel::Ocr {
                    ocr::panel(panel)
                } else {
                    account_panel(p, panel, error)
                };
                task_sheet(move || panel.get().is_some(), back_panel,
                    move || if editing { SheetMode::Editor } else { SheetMode::Detail },
                    view().flex_row().items_center().gap_2().child(nested_back)
                    .child(sheet_header(move || match &title_panel {
                        Panel::Method(method) | Panel::RowMethod(_, method) => {
                            if data::current().is_some_and(|draft|draft.receipt_batch)
                                && let [row] = data::rows().as_slice() {
                                return format!("{method} · {}",row_amount(row)).into();
                            }
                            method.clone().into()
                        },
                        Panel::Ocr => tr::copy("Check screenshot", "核对截图").into(),
                        Panel::Other(_) => tr::other().into(),
                        Panel::Row(i) => data::rows().get(*i).map(row_name).unwrap_or_default().into(),
                    }, None, || s().close.into(), close_panel).flex_1()),
                    view().gap_3().child(when(move || error.get().is_some(), move || error_message(error)))
                        .child(content),
                    actions,
                ).into_element()
            }))
            .child(retained(move || confirmation.get(), move |review| {
                let close = move || confirmation.set(None);
                let count = review.summary.count;
                let summary = review.summary.clone();
                let accounts = summary.accounts.iter().map(selected_account_label).collect::<Vec<_>>().join(" · ");
                let outside_filter = review.outside_filter;
                task_sheet(move || confirmation.get().is_some(), close, || SheetMode::Compact,
                    sheet_header(move || tr::confirm_title(count).into(), None, || s().close.into(), close),
                    view().gap_4()
                        .child(card().p_3().child(summary_lines(&summary)))
                        .child(detail_kit::facts(tr::copy("Affected accounts", "写入账户"), vec![(tr::copy("Accounts", "账户").into(), accounts)]))
                        .child((outside_filter > 0).then(|| text(tr::outside_filter(outside_filter)).typo(Type::Body).text_color(color::caution())))
                    .child(text(tr::copy("Only selected records will be saved. You can undo the entire batch.", "仅写入已选记录，导入后可整批撤销。")).typo(Type::Subhead).text_color(color::muted())),
                    Btn::primary().label(|| tr::copy("Confirm import", "确认导入").into()).on_press_silent(move || {
                            match confirm_import(&review.draft) {
                                Ok(Some(saved)) => {
                                    receipt.set(Some(Rc::new(SavedBatch { saved, payments: false })));
                                    error.set(None);
                                    close();
                                }
                                Ok(None) => { error.set(Some(tr::stale().into())); close(); }
                                Err(_) => { error.set(Some(tr::failed().into())); close(); }
                            }
                        }),
                ).into_element()
            })))
}

mod source;
use source::*;
fn error_message(error: Signal<Option<String>>) -> impl IntoElement {
    text(move || error.get().unwrap_or_default())
        .typo(Type::Body)
        .text_color(color::danger())
}

/// The compact selection footer and the final receipt use the same exact,
/// per-currency totals. A transfer has no income or expense.
pub(crate) fn totals(summary: &Summary) -> impl Iterator<Item = (&'static str, String)> + '_ {
    summary.amounts.iter().flat_map(|(&currency, totals)| {
        [
            (tr::copy("Spending", "支出"), totals.spending),
            (tr::copy("Income", "收入"), totals.income),
        ]
        .into_iter()
        .filter(|(_, value)| *value != 0)
        .map(move |(label, value)| {
            (
                label,
                crate::features::finance::ui::currency::format_wide(value, currency),
            )
        })
    })
}

fn summary_lines(summary: &Summary) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_x(px(8.0))
        .gap_y(px(4.0))
        .children(totals(summary).map(|(label, amount)| {
            text(format!("{label} {amount}"))
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::body())
        }))
        .child((summary.transfers > 0).then(|| {
            text(format!(
                "{} {}",
                summary.transfers,
                tr::copy("transfers (not income or spending)", "笔转账（不计入收支）")
            ))
            .typo(Type::Caption)
            .text_color(color::muted())
        }))
}

fn receipt_body(
    batch: Rc<SavedBatch>,
    receipt: Signal<Option<Rc<SavedBatch>>>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let saved = &batch.saved;
    let summary = saved.summary();
    let payments = batch.payments;
    let context = if payments {
        match saved.entries() {
            [entry] => [
                entry.payee.clone(),
                s().axis_date(Day(entry.at.date()), true),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
            _ => tr::copy("Payment receipts", "支付凭证").into(),
        }
    } else {
        saved.name.clone()
    };
    let accounts = summary
        .accounts
        .iter()
        .map(selected_account_label)
        .collect::<Vec<_>>()
        .join(" · ");
    let note = if payments {
        tr::copy(
            "Undo returns these receipts to pending review and keeps your linked accounts.",
            "撤销后，凭证会回到待核对列表，已关联的账户保留。",
        )
    } else {
        tr::copy(
            "Only the selected transactions were saved. Undo keeps your accounts and payment mappings.",
            "只写入了已选交易。撤销后会保留账户和付款方式的关联。",
        )
    };
    let undo = if payments {
        tr::copy("Undo", "撤销记账")
    } else {
        tr::copy("Undo import", "撤销这次导入")
    };
    view()
        .gap_4()
        .child(detail_kit::identity(Icon::Check, tr::saved(summary.count), context))
        .child(card().px_4().py_2()
            .children(totals(&summary).map(|(label, amount)| detail_kit::fact(label, amount)))
            .child((summary.transfers > 0).then(|| detail_kit::fact(tr::copy("Transfers", "转账笔数"), summary.transfers.to_string())))
            .child((!accounts.is_empty()).then(|| detail_kit::fact(tr::copy("Accounts", "写入账户"), accounts))))
        .child(text(note).typo(Type::Subhead).text_color(color::muted()))
        .child(view().flex_row().gap_2().style_when(|| font_scale() > 1.2, |s| s.flex_col())
            .child(view().flex_1().child(Btn::secondary().label(move || undo.into()).on_press(move || match data::undo(&batch.saved) {
                Ok(()) => {
                    receipt.set(None);
                    crate::ui::toast::show_toast(if payments {
                        tr::copy("Receipts returned to pending review", "凭证已退回待核对")
                    } else {tr::copy("Import undone", "已撤销这次导入")}, None);
                    nav::pop();
                }
                Err(_) => error.set(Some(tr::copy("The records changed or could not be removed. No records were removed.", "记录已变更或无法删除，未撤销任何记录。").into())),
            })))
            .child(view().flex_1().child(Btn::primary().label(|| tr::copy("Done", "完成").into()).on_press(nav::pop))))
}

fn provider_title(provider: &Provider) -> String {
    match provider.key() {
        "jd" => tr::copy("JD Pay receipts", "京东支付凭证"),
        "alipay" => tr::copy("Alipay statement", "支付宝账单"),
        "wechat" => tr::copy("WeChat Pay statement", "微信支付账单"),
        "ccb" => tr::copy("CCB debit card statement", "建行储蓄卡账单"),
        "cmb-credit" => tr::copy("CMB credit card statement", "招行信用卡账单"),
        "bank-sms" => tr::copy("Bank SMS receipts", "银行短信凭证"),
        "generic" => tr::title(),
        _ => match provider {
            Provider::Extension(parser) => return parser.name.clone(),
            _ => unreachable!("canonical provider key"),
        },
    }
    .into()
}

fn mapped_account(draft: &Draft, provider: &Provider, method: &str) -> Option<Account> {
    draft.rules.resolve_method(provider, method)
}

fn method_purpose(provider: &Provider, method: &str) -> Option<AccountPurpose> {
    if provider.key() == "cmb-credit"
        || method.contains("信用卡")
        || method.contains("花呗")
        || matches!(method, "白条" | "京东白条" | "白条分期")
    {
        Some(AccountPurpose::Credit)
    } else if method.contains("储蓄卡") || method.contains("借记卡") {
        Some(AccountPurpose::Bank)
    } else if matches!(method, "余额" | "零钱") {
        Some(AccountPurpose::Wallet)
    } else {
        None
    }
}

fn row_name(c: &Candidate) -> String {
    c.row
        .payee
        .clone()
        .unwrap_or_else(|| c.row.description.clone())
}

fn row_date(c: &Candidate, full: bool) -> String {
    transaction_date(c.row.at, c.row.has_time, full)
}

fn transaction_date(at: jiff::civil::DateTime, has_time: bool, full: bool) -> String {
    let day = Day(at.date());
    let date = s().axis_date(day, full || day.0.year() != clock::today().0.year());
    if has_time {
        format!(
            "{date} {}",
            clock::clock_time(at.hour() as u8, at.minute() as u8)
        )
    } else {
        date
    }
}

fn row_amount(c: &Candidate) -> String {
    let signed = match c.row.kind {
        Kind::Expense | Kind::TransferOut => -i128::from(c.row.amount).abs(),
        Kind::Income | Kind::Refund | Kind::TransferIn => i128::from(c.row.amount).abs(),
        Kind::NeedsDirection => i128::from(c.row.amount),
    };
    Currency::parse(&c.row.currency).map_or_else(
        || {
            format!(
                "{} {}{}.{:02}",
                c.row.currency,
                if signed < 0 { "−" } else { "" },
                signed.unsigned_abs() / 100,
                signed.unsigned_abs() % 100
            )
        },
        |currency| {
            let amount = crate::features::finance::ui::currency::format_wide(signed, currency);
            if signed > 0 {
                format!("+{amount}")
            } else {
                amount
            }
        },
    )
}

mod ocr;
mod review;
use review::*;
mod editor;
use editor::*;
