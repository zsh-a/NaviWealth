//! Structured files never use recognition. Review is durable and explicit.
use super::{
    detail_kit,
    parts::{status_bar, task_footer, top_bar},
};
use crate::{
    data::{clock, finance, statement_import as data, tasks},
    domain::meal::Day,
    i18n::{s, statement_import as tr},
    nav,
    pages::finance::{account_option_with_purpose, purpose_field, selected_account_label},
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
        toggle::switch_row,
    },
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose, defaults},
    currency::Currency,
    import::{
        Candidate, Status, Summary, matching_kept,
        store::{Correction, Draft, Receipt},
    },
    statement::{self, Kind, Provider},
};
use nsh_base::{checkbox, collapsible, nav_page};
use nsh_core::{Haptic, element::NavPage, prelude::*};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

#[derive(Clone, PartialEq)]
enum Panel {
    Method(String),
    Row(usize),
    Other(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReviewFilter {
    All,
    Attention,
    Duplicates,
    Skipped,
}

impl ReviewFilter {
    fn matches(self, status: Status) -> bool {
        match self {
            Self::All => true,
            Self::Attention => matches!(status, Status::NeedsAccount | Status::NeedsAttention),
            Self::Duplicates => matches!(status, Status::Duplicate | Status::PossibleDuplicate),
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
            _ => 3,
        })?;
    match row.status {
        Status::NeedsAccount => Some((
            Panel::Method(row.method.clone()),
            tr::copy("Choose payment account", "选择付款账户"),
        )),
        Status::NeedsAttention => Some((Panel::Row(index), tr::copy("Review payment", "核对交易"))),
        Status::PossibleDuplicate => Some((
            Panel::Row(index),
            tr::copy("Review possible duplicate", "核对疑似重复"),
        )),
        _ => None,
    }
}

#[derive(Clone, PartialEq)]
struct Confirmation {
    draft: Rc<Draft>,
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
    if result.is_err() {
        error.set(Some(tr::failed().into()));
    }
}

pub fn statement_import_page(receipts_first: bool) -> NavPage {
    let panel = signal(None::<Panel>);
    let confirmation = signal(None::<Confirmation>);
    let receipt = signal(None::<Rc<SavedBatch>>);
    let error = signal(None::<String>);
    let busy = signal(false);
    let filter = signal(ReviewFilter::All);
    let opened = RefCell::new((None::<Rc<statement::Report>>, BTreeSet::new()));
    effect(move || {
        let report = data::current()
            .filter(|draft| draft.receipt_batch)
            .and_then(|_| data::report());
        let mut opened = opened.borrow_mut();
        if let Some(report) = report {
            if opened
                .0
                .as_ref()
                .is_none_or(|old| !Rc::ptr_eq(old, &report))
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
            }
            busy.try_set(false);
        });
    };
    if receipts_first && untracked(data::receipt_count) > 0 {
        review_receipts();
    }
    let open_panel = move |next| {
        error.set(None);
        panel.set(Some(next));
    };
    let close_panel = move || panel.set(None);
    let back_panel = move || {
        if let Some(Panel::Other(index)) = panel.get_untracked() {
            panel.set(Some(Panel::Row(index)));
        } else {
            close_panel();
        }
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
                    error.try_set(Some(open_error(failure).into()));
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
                        if let Some(legacy) = data::legacy_draft() {
                            return legacy_body(&legacy.name, busy, error).into_element();
                        }
                        entry_body(pick, busy, review_receipts).into_element()
                    }))))
            .child(when(move || data::current().is_some() && receipt.get().is_none(), move || {
                dynamic(move || {
                    let summary = data::selected_summary();
                    let rows = data::rows();
                    let pending = rows.iter().filter(|c| ReviewFilter::Attention.matches(c.status)).count();
                    let count = summary.count;
                    let discard = move || {
                        tasks::spawn_app(async move {
                            if destructive(
                                tr::copy("Discard import?", "放弃导入？"),
                                tr::copy("No transactions have been saved. The draft and its unconfirmed mappings will be removed.", "尚未记账。将删除草稿和未确认的账户关联。"),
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
                    let is_receipt_batch = data::current().is_some_and(|draft| draft.receipt_batch);
                    let single = is_receipt_batch && rows.len() == 1;
                    let required = if count == 0 { next_review(&rows) } else { None };
                    let primary_label = if let Some((_, label)) = &required { (*label).to_owned() }
                        else if count == 0 && rows.iter().all(|c| c.status == Status::Duplicate) {
                            tr::copy("No new transactions", "没有新交易").into()
                        }
                        else if count == 0 { tr::copy("Select transactions", "请选择交易").into() }
                        else if single { tr::copy("Confirm payment", "确认记账").into() }
                        else { tr::count_label(if is_receipt_batch { tr::copy("Confirm", "确认记账") } else { tr::copy("Import", "导入") }, count) };
                    let can_confirm = count > 0 || required.is_some();
                    task_footer(view().gap_2().test_id("import-summary")
                            .child((!single && count > 0).then(|| view().flex_row().flex_wrap().items_center().gap_2()
                                .child(text(tr::count_label(tr::copy("Selected", "已选"), count)).typo(Type::Headline).tabular_nums().text_color(color::ink()))
                                .child(summary_lines(&summary).into_element())))
                            .child((!single && pending > 0).then(|| text(tr::pending(pending, count > 0)).typo(Type::Caption).text_color(color::caution())))
                            .child(view().flex_row().gap_2().items_center()
                                .child(Btn::ghost().label(|| tr::copy("Discard", "放弃").into()).on_press(discard))
                                .child(view().flex_1().child(Btn::primary().label(move || primary_label.clone().into())
                                    .disabled(move || !can_confirm || busy.get())
                                    .on_press(move || {
                                        if let Some((panel, _)) = &required { open_panel(panel.clone()); return; }
                                        let Some(draft) = data::current() else { return };
                                        error.set(None);
                                        if draft.receipt_batch {
                                            match data::confirm(&draft) {
                                                Ok(Some(saved)) => {
                                                    let remaining = untracked(data::receipt_count);
                                                    if remaining > 0 {
                                                        let saved_count = saved.summary().count;
                                                        crate::ui::toast::show_toast(
                                                            format!(
                                                                "{} {saved_count} · {} {remaining}",
                                                                tr::copy("Saved", "已记账"),
                                                                tr::copy("next pending", "继续审核剩余")
                                                            ),
                                                            None,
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
                                            let outside_filter = data::rows().iter().enumerate().filter(|(i,c)| draft.is_selected(*i,c) && !filter.get_untracked().matches(c.status)).count();
                                            confirmation.set(Some(Confirmation { draft, summary: data::selected_summary(), outside_filter }));
                                        }
                                    }))))
                        )
                    .into_element()
                })
            }))
            .child(retained(move || panel.get(), move |p| {
                let editing = matches!(p, Panel::Method(_) | Panel::Other(_));
                let title_panel = p.clone();
                let body_panel = p.clone();
                let nested_back = match p {
                    Panel::Other(index) => Some(sheet_back(|| s().back.into(), move || panel.set(Some(Panel::Row(index))))),
                    _ => None,
                };
                task_sheet(move || panel.get().is_some(), back_panel,
                    move || if editing { SheetMode::Editor } else { SheetMode::Detail },
                    view().flex_row().items_center().gap_2().child(nested_back)
                    .child(sheet_header(move || match &title_panel {
                        Panel::Method(method) => method.clone().into(),
                        Panel::Other(_) => tr::other().into(),
                        Panel::Row(i) => data::rows().get(*i).map(row_name).unwrap_or_default().into(),
                    }, None, || s().close.into(), close_panel).flex_1()),
                    view().gap_3().child(when(move || error.get().is_some(), move || error_message(error)))
                        .child(dynamic(move || edit_panel(body_panel.clone(), panel, error).into_element())),
                    dynamic(move || panel_actions(p.clone(), panel, error).into_element()),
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
                        .child((outside_filter > 0).then(|| text(format!("{} {outside_filter} {}", tr::copy("Includes", "包括"), tr::copy("selected records outside this filter.", "条当前筛选外的已选记录。"))).typo(Type::Body).text_color(color::caution())))
                    .child(text(tr::copy("Only selected records will be saved. You can undo the entire batch.", "仅写入已选记录，导入后可整批撤销。")).typo(Type::Subhead).text_color(color::muted())),
                    Btn::primary().label(|| tr::copy("Confirm import", "确认导入").into()).on_press(move || {
                            match data::confirm(&review.draft) {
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

fn open_error(failure: data::OpenFailure) -> &'static str {
    match failure {
        data::OpenFailure::Busy => tr::copy(
            "Resume or discard the current import first.",
            "请先继续核对或放弃当前导入。",
        ),
        data::OpenFailure::Unreadable => tr::unreadable(),
        data::OpenFailure::TooLarge => tr::copy(
            "The statement exceeds the reader's size limit. Choose a smaller export.",
            "账单超出解析器的大小限制，请选择较小的账单。",
        ),
        data::OpenFailure::ImporterUnavailable => tr::copy(
            "The built-in statement importer is unavailable. Enable it or restore it in Extensions, then choose the file again.",
            "内置账单导入器不可用。请在扩展中启用或恢复后重新选择文件。",
        ),
        data::OpenFailure::ReaderMismatch => tr::copy(
            "This file does not match the chosen statement reader. Choose the correct reader or use automatic detection.",
            "文件与所选账单解析器不匹配。请选择正确解析器或自动识别。",
        ),
        data::OpenFailure::ExtensionFailed => tr::copy(
            "The selected extension could not parse this file or is no longer allowed. Check its status and choose the file again.",
            "所选扩展无法解析此文件或授权已失效。请检查扩展状态后重新选择文件。",
        ),
        data::OpenFailure::Storage => tr::copy(
            "Could not keep the import draft. Try again.",
            "无法保留导入草稿，请重试。",
        ),
    }
}

fn legacy_body(name: &str, busy: Signal<bool>, error: Signal<Option<String>>) -> impl IntoElement {
    let recover = if data::canonical_available() {
        Btn::primary()
            .label(|| tr::copy("Reparse draft", "重新解析草稿").into())
            .busy(move || busy.get())
            .on_press(move || {
                if busy.get_untracked() { return; }
                busy.set(true);
                error.set(None);
                tasks::spawn_app(async move {
                    if destructive(
                        tr::copy("Reparse draft?", "重新解析草稿？"),
                        tr::copy("Unconfirmed mappings, row edits and selections will be reset only if parsing succeeds. Saved records and mappings are unchanged.", "重新解析成功后，会清除本次的账户关联、编辑和选择。已保存的交易和关联不变。"),
                        s().cancel,
                        tr::copy("Reparse", "重新解析"),
                    ).await && let Err(failure) = data::reparse_legacy().await {
                        error.try_set(Some(open_error(failure).into()));
                    }
                    busy.try_set(false);
                });
            }).into_element()
    } else {
        Btn::primary()
            .label(|| tr::copy("Manage extensions", "管理扩展").into())
            .on_press(|| nav::push(nav::Route::Extensions))
            .into_element()
    };
    view().gap_4()
        .child(empty_state(Icon::Receipt, || tr::copy("Retained statement draft", "保留的账单草稿").into())
            .body(|| tr::copy("This draft uses the retired statement reader. Review it again with the current importer before confirming any transactions.", "此草稿使用旧账单解析器。请用当前导入器重新核对后再确认交易。").into()))
        .child(text(name.to_owned()).typo(Type::Subhead).text_color(color::body()))
        .child(recover)
        .child(Btn::ghost()
            .label(|| tr::copy("Discard draft", "放弃草稿").into())
            .disabled(move || busy.get())
            .on_press(move || {
                tasks::spawn_app(async move {
                    if destructive(
                        tr::copy("Discard import?", "放弃导入？"),
                        tr::copy("The retained file and its unconfirmed edits will be removed. Saved records are unchanged.", "保留的文件及未确认的修改将被删除，已保存的记录不受影响。"),
                        s().cancel,
                        tr::copy("Discard", "放弃"),
                    ).await {
                        fail(error, data::discard());
                    }
                });
            }))
}

fn entry_body(
    pick: impl Fn(data::Reader) + Copy + 'static,
    busy: Signal<bool>,
    review_receipts: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let mut list = view();
    for (idx, reader) in data::readers()
        .into_iter()
        .filter(|reader| *reader != data::Reader::Automatic)
        .enumerate()
    {
        let formats = reader
            .suffixes()
            .iter()
            .map(|suffix| suffix.to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join(" · ");
        let (name, description, glyph): (String, String, Icon) = match &reader {
            data::Reader::Automatic => unreachable!("automatic action is above the reader list"),
            data::Reader::Alipay => (
                tr::copy("Alipay statement", "支付宝账单").into(),
                formats,
                Icon::Wallet,
            ),
            data::Reader::Wechat => (
                tr::copy("WeChat Pay statement", "微信支付账单").into(),
                formats,
                Icon::Conversation,
            ),
            data::Reader::Cmb => (
                tr::copy("CMB credit card statement", "招行信用卡账单").into(),
                formats,
                Icon::CreditCard,
            ),
            data::Reader::Extension { name, version, .. } => (
                name.clone(),
                format!(
                    "{} · {version} · {formats}",
                    tr::copy("Extension parser", "扩展解析器")
                ),
                Icon::Receipt,
            ),
        };
        let label = format!("{} {name}", tr::copy("Choose", "选择"));
        if idx > 0 {
            list = list.child(hairline(0.0));
        }
        list = list.child(
            row_button(move || pick(reader.clone()))
                .accessibility_label(Some(label.into()))
                .disabled(move || busy.get())
                .min_h(px(60.0))
                .gap_3()
                .py_2()
                .child(icon(glyph, 20.0, color::muted()))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(text(name).typo(Type::Headline).text_color(color::ink()))
                        .child(
                            text(description)
                                .typo(Type::Caption)
                                .text_color(color::muted()),
                        ),
                )
                .child(icon(Icon::ChevronRight, 14.0, color::faint())),
        );
    }
    let automatic = if data::canonical_available() {
        view()
            .gap_4()
            .pt_2()
            .child(
                text(tr::formats())
                    .typo(Type::Body)
                    .text_color(color::body()),
            )
            .child(
                Btn::primary()
                    .icon(Icon::Archive)
                    .label(|| tr::pick().into())
                    .busy(move || busy.get())
                    .on_press(move || pick(data::Reader::Automatic)),
            )
            .into_element()
    } else {
        empty_state(Icon::Receipt, || {
            tr::copy("Reader unavailable", "账单导入器不可用").into()
        })
        .body(|| open_error(data::OpenFailure::ImporterUnavailable).into())
        .action(
            Btn::primary()
                .label(|| tr::copy("Manage extensions", "管理扩展").into())
                .on_press(|| nav::push(nav::Route::Extensions)),
        )
        .into_element()
    };
    view().gap_4()
        .child(when(|| data::receipt_count() > 0, move || {
            row_button(review_receipts)
                .test_id("review-payment-receipts")
                .disabled(move || busy.get())
                .min_h(px(60.0))
                .gap_3()
                .child(icon(Icon::Receipt, 20.0, color::muted()))
                .child(view().flex_1().gap_1()
                    .child(text(|| format!("{} {}", data::receipt_count(), tr::copy("pending payments", "笔支付待确认"))).typo(Type::Headline).text_color(color::ink()))
                    .child(text(tr::copy("Review saved receipts", "核对已保留回执")).typo(Type::Caption).text_color(color::muted())))
                .child(icon(Icon::ChevronRight, 14.0, color::faint()))
        }))
        .child(automatic)
        .child(detail_kit::group(tr::copy("Choose a statement reader", "按账单来源导入"), list))
        .child(text(tr::copy(
            "Files stay on this device and are never sent to a model. Extensions only receive files you select for them.",
            "文件在本机处理，不发给模型。扩展只读所选文件。",
        )).typo(Type::Caption).text_color(color::muted()))
}

fn error_message(error: Signal<Option<String>>) -> impl IntoElement {
    text(move || error.get().unwrap_or_default())
        .typo(Type::Body)
        .text_color(color::danger())
}

/// The compact selection footer and the final receipt use the same exact,
/// per-currency totals. A transfer has no income or expense.
fn totals(summary: &Summary) -> impl Iterator<Item = (&'static str, String)> + '_ {
    summary.amounts.iter().flat_map(|(&currency, totals)| {
        [
            (tr::copy("Spending", "支出"), totals.spending),
            (tr::copy("Income", "收入"), totals.income),
        ]
        .into_iter()
        .filter(|(_, value)| *value != 0)
        .map(move |(label, value)| (label, crate::ui::currency::format_wide(value, currency)))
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
            "撤销后，凭证会回到待确认列表，已关联的账户保留。",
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
                        tr::copy("Receipts returned to pending review", "凭证已退回待确认")
                    } else {tr::copy("Import undone", "已撤销这次导入")}, None);
                    nav::pop();
                }
                Err(_) => error.set(Some(tr::copy("The records changed or could not be removed. No records were removed.", "记录已变更或无法删除，未撤销任何记录。").into())),
            })))
            .child(view().flex_1().child(Btn::primary().label(|| tr::copy("Done", "完成").into()).on_press(nav::pop))))
}

fn provider_title(provider: &Provider) -> String {
    match provider.key() {
        "alipay" => tr::copy("Alipay statement", "支付宝账单"),
        "wechat" => tr::copy("WeChat Pay statement", "微信支付账单"),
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
    if provider.key() == "cmb-credit" || method.contains("信用卡") || method.contains("花呗") {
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
    let day = Day(c.row.at.date());
    let date = s().axis_date(day, full || day.0.year() != clock::today().0.year());
    if c.row.has_time {
        format!(
            "{date} {}",
            clock::clock_time(c.row.at.hour() as u8, c.row.at.minute() as u8)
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
            let amount = crate::ui::currency::format_wide(signed, currency);
            if signed > 0 {
                format!("+{amount}")
            } else {
                amount
            }
        },
    )
}

fn review_body(
    draft: Rc<Draft>,
    filter: Signal<ReviewFilter>,
    open_panel: impl Fn(Panel) + Copy + 'static,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let Some(report) = data::report() else {
        return view();
    };
    let rows = data::rows();
    let attention = rows
        .iter()
        .filter(|c| ReviewFilter::Attention.matches(c.status))
        .count();
    let duplicates = rows
        .iter()
        .filter(|c| ReviewFilter::Duplicates.matches(c.status))
        .count();
    let total = report.candidates;
    let skipped = report.issues.len();
    let single_receipt = draft.receipt_batch && rows.len() == 1;
    let provider = &report.provider;
    let subtitle = if draft.receipt_batch {
        tr::receipt_batch(total, data::receipt_count())
    } else {
        tr::file_rows(&draft.name, total)
    };
    let header_note = match provider {
        Provider::Extension(parser) if parser.source.is_none() => format!(
            "{} {} · {}",
            tr::copy("Parsed locally by extension", "本机扩展解析"),
            parser.name,
            parser.version
        ),
        _ => tr::copy(
            "Processed locally · saved only on confirmation",
            "本地解析 · 确认后写入账本",
        )
        .into(),
    };
    let header = if single_receipt {
        let row = &rows[0];
        let source = match provider.key() {
            key @ ("wechat" | "alipay") => tr::provider_name(key),
            _ => provider_title(provider),
        };
        view()
            .gap_1()
            .child(
                text(row_name(row))
                    .typo(Type::Title)
                    .text_color(color::ink()),
            )
            .child(crate::ui::currency::headline(
                row_amount(row),
                Type::Lead,
                color::ink(),
            ))
            .child(
                text(format!("{source} · {}", row_date(row, true)))
                    .typo(Type::Caption)
                    .text_color(color::muted()),
            )
            .child(
                text(subtitle)
                    .typo(Type::Caption)
                    .text_color(color::muted()),
            )
            .into_element()
    } else {
        view()
            .gap_1()
            .child(detail_kit::identity(
                Icon::Receipt,
                provider_title(provider),
                subtitle,
            ))
            .child(
                text(header_note)
                    .typo(Type::Caption)
                    .text_color(color::muted()),
            )
            .into_element()
    };
    let mut body = view().gap_4().child(header);
    let methods: BTreeSet<_> = rows
        .iter()
        .filter(|c| c.status != Status::Duplicate)
        .map(|c| c.method.clone())
        .collect();
    // If one mapping will unblock the entire list, name it once above the
    // transactions. Mixed lists still identify exactly which rows need help.
    let row_layout = if single_receipt {
        RowLayout::Receipt
    } else if methods.len() == 1
        && rows.iter().all(|row| row.status == Status::NeedsAccount)
        && methods
            .first()
            .is_some_and(|m| mapped_account(&draft, provider, m).is_none())
    {
        RowLayout::SharedMapping
    } else {
        RowLayout::List
    };
    if !methods.is_empty() {
        let mut list = view();
        let mut methods = methods.into_iter().collect::<Vec<_>>();
        methods.sort_by_key(|method| mapped_account(&draft, provider, method).is_some());
        let unmapped_count = methods
            .iter()
            .filter(|method| mapped_account(&draft, provider, method).is_none())
            .count();
        let total_methods = methods.len();
        for (idx, method) in methods.into_iter().enumerate() {
            let account = mapped_account(&draft, provider, &method);
            let exact_mapped = draft
                .rules
                .methods
                .get(provider.key())
                .and_then(|m| m.get(&method));
            let remembered = exact_mapped.is_some()
                && draft
                    .baseline_rules
                    .methods
                    .get(provider.key())
                    .and_then(|m| m.get(&method))
                    == exact_mapped;
            let cross_matched = account.is_some() && exact_mapped.is_none();
            let sub = if remembered {
                Some(tr::copy("Remembered", "已记住"))
            } else if cross_matched {
                Some(tr::copy(
                    "Matched from another source",
                    "已跨渠道自动匹配同卡",
                ))
            } else if account.is_some() {
                Some(tr::copy("Linked for this import", "本次已关联"))
            } else if method_purpose(provider, &method) == Some(AccountPurpose::Credit) {
                Some(tr::copy(
                    "Consumer credit · liability account",
                    "消费信贷 · 负债账户",
                ))
            } else {
                None
            };
            let glyph = if method_purpose(provider, &method) == Some(AccountPurpose::Credit) {
                Icon::CreditCard
            } else {
                Icon::Wallet
            };
            let value = account
                .as_ref()
                .map(|a| format!("→ {}", selected_account_label(a)))
                .unwrap_or_else(|| tr::copy("Choose account", "请选择账户").into());
            let mapped = account.is_some();
            let m = method.clone();
            let method_label = method.clone();
            if idx > 0 {
                list = list.child(hairline(0.0));
            }
            list = list.child(
                compact::row(move || open_panel(Panel::Method(m.clone())))
                    .accessibility_label(move || {
                        Some(format!("{} {method_label}", tr::copy("Map", "关联账户")).into())
                    })
                    .px_0()
                    .child(compact::glyph(glyph))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(method.clone())
                                    .typo(Type::Headline)
                                    .text_color(color::ink()),
                            )
                            .child(sub.map(|note| {
                                text(note).typo(Type::Caption).text_color(color::muted())
                            })),
                    )
                    .child(
                        text(value)
                            .max_w(relative(0.45))
                            .typo(Type::Subhead)
                            .text_right()
                            .text_color(if mapped {
                                color::body()
                            } else {
                                color::caution()
                            }),
                    )
                    .child(icon(Icon::ChevronRight, 14.0, color::faint())),
            );
        }
        if unmapped_count > 0 || single_receipt {
            body = body.child(detail_kit::group(
                if single_receipt {
                    tr::copy("Payment account", "付款账户")
                } else {
                    tr::copy("Payment methods", "付款方式")
                },
                list,
            ));
        } else {
            let open_methods = signal(false);
            let mapped_summary = tr::linked_methods(total_methods);
            body = body.child(
                card().overflow_hidden().child(
                    collapsible()
                        .open(move || open_methods.get())
                        .reveal(true)
                        .content(
                            view()
                                .child(hairline(space::CARD))
                                .child(view().px(px(space::CARD)).py_2().child(list)),
                        )
                        .child(
                            compact::row(move || open_methods.update(|v| *v = !*v))
                                .child(compact::glyph(Icon::Wallet))
                                .child(compact::title_status(
                                    || tr::copy("Payment methods", "付款方式").into(),
                                    move || mapped_summary.clone(),
                                    color::positive,
                                ))
                                .child(crate::ui::surface::disclosure_chevron(open_methods)),
                        ),
                ),
            );
        }
    }
    let current_filter = filter.get();
    let mut filter_segments = vec![Segment::new(ReviewFilter::All, move || {
        format!("{} {total}", tr::copy("All", "全部")).into()
    })];
    if attention > 0 || current_filter == ReviewFilter::Attention {
        filter_segments.push(Segment::new(ReviewFilter::Attention, move || {
            format!("{} {attention}", tr::copy("Pending", "待处理")).into()
        }));
    }
    if duplicates > 0 || current_filter == ReviewFilter::Duplicates {
        filter_segments.push(Segment::new(ReviewFilter::Duplicates, move || {
            format!("{} {duplicates}", tr::copy("Duplicates", "重复")).into()
        }));
    }
    if skipped > 0 || current_filter == ReviewFilter::Skipped {
        filter_segments.push(Segment::new(ReviewFilter::Skipped, move || {
            // Avoid the Chinese literal "跳过" so ad-skipping accessibility tools
            // (e.g. GKD) never auto-click this filter tab.
            format!("{} {skipped}", tr::copy("Skipped", "忽略")).into()
        }));
    }
    let mut transactions = view().gap_2();
    if !single_receipt {
        transactions = transactions.child(
            text(tr::copy("Transactions", "交易"))
                .typo(Type::Headline)
                .text_color(color::ink()),
        );
    }
    if !single_receipt && filter_segments.len() > 1 {
        transactions = transactions.child(segmented(
            filter_segments,
            move || filter.get(),
            move |next| {
                filter.set(next);
            },
        ));
    }
    let indices: Rc<Vec<usize>> = Rc::new(
        rows.iter()
            .enumerate()
            .filter(|(_, c)| single_receipt || current_filter.matches(c.status))
            .map(|(i, _)| i)
            .collect(),
    );
    let show_issues = matches!(current_filter, ReviewFilter::All | ReviewFilter::Skipped);
    let issue_count = if show_issues { report.issues.len() } else { 0 };
    let row_count = indices.len();
    let count = row_count + issue_count;
    if count == 0 {
        transactions = transactions.child(
            text(tr::copy("No records in this view.", "当前筛选下没有记录。"))
                .typo(Type::Body)
                .text_color(color::muted())
                .py_4(),
        );
    } else {
        let keys = indices.clone();
        let report = report.clone();
        let list = nsh_core::element::list(
            move || count,
            move |at| {
                let indices = indices.clone();
                let report = report.clone();
                let rows = rows.clone();
                let draft = draft.clone();
                dynamic(move || {
                    let index = at.index();
                    let cell = if let Some(&i) = indices.get(index) {
                        review_row(
                            i,
                            rows[i].clone(),
                            &draft,
                            &report.provider,
                            row_layout,
                            open_panel,
                            error,
                        )
                        .into_element()
                    } else if let Some(issue) = report.issues.get(index.saturating_sub(row_count)) {
                        view()
                            .min_h(px(compact::ROW))
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .py_2()
                            .child(view().w(px(44.0)).items_center().child(icon(
                                Icon::Minus,
                                18.0,
                                color::faint(),
                            )))
                            .child(
                                view()
                                    .flex_1()
                                    .gap_1()
                                    .child(
                                        text(format!("{} {}", tr::copy("Line", "第"), issue.line))
                                            .typo(Type::Headline)
                                            .text_color(color::muted()),
                                    )
                                    .child(
                                        text(issue_reason(issue.code))
                                            .typo(Type::Caption)
                                            .text_color(color::muted()),
                                    ),
                            )
                            .child(badge(tr::copy("Skipped", "忽略"), Tone::Neutral, None))
                            .into_element()
                    } else {
                        view().into_element()
                    };
                    view().child((index > 0).then(|| hairline(0.0))).child(cell)
                })
            },
        )
        .keys(move || {
            keys.iter()
                .map(|i| format!("row:{i}"))
                .chain((0..issue_count).map(|i| format!("issue:{i}")))
                .collect::<Vec<_>>()
        })
        .key("statement-review-rows")
        .estimated_item_size(px(72.0))
        .viewport(nsh_core::ListViewport::Parent);
        transactions = transactions.child(card().px_2().py_1().child(list));
    }
    if duplicates > 0 && matches!(current_filter, ReviewFilter::Duplicates | ReviewFilter::All) {
        transactions = transactions.child(text(tr::copy("Possible duplicates match an amount on the same account within a day. Review the existing records before selecting them.", "同一账户相隔一天以内的相同金额为疑似重复。选中前请核对已有记录。")).typo(Type::Caption).text_color(color::muted()));
    }
    if show_issues && skipped > 0 {
        transactions = transactions.child(
            text(tr::issues())
                .typo(Type::Caption)
                .text_color(color::muted()),
        );
    }
    body.child(transactions)
}

fn issue_reason(code: statement::IssueCode) -> &'static str {
    match code {
        statement::IssueCode::InvalidDate => tr::copy("Invalid date", "日期无效"),
        statement::IssueCode::IgnoredStatus => tr::copy(
            "Not completed / refunded purchase",
            "未完成或已退款的原购买记录",
        ),
        statement::IssueCode::UnsupportedDirection => tr::attention(),
        statement::IssueCode::InvalidAmount => tr::copy("Invalid amount", "金额无效"),
        statement::IssueCode::ZeroAmount => tr::copy("Zero amount", "零金额"),
        statement::IssueCode::MalformedRow => tr::copy("Malformed row", "行格式无效"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowLayout {
    Receipt,
    SharedMapping,
    List,
}

fn review_row(
    i: usize,
    c: Candidate,
    draft: &Draft,
    provider: &Provider,
    layout: RowLayout,
    open_panel: impl Fn(Panel) + Copy + 'static,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let single_receipt = layout == RowLayout::Receipt;
    let name = row_name(&c);
    let amount = row_amount(&c);
    let selected = draft.is_selected(i, &c);
    let status = c.status;
    let selectable =
        matches!(status, Status::New | Status::PossibleDuplicate) && c.transaction.is_some();
    let status_tag = match status {
        Status::New => None,
        Status::Duplicate => Some((tr::duplicate(), Tone::Neutral)),
        Status::PossibleDuplicate => {
            Some((tr::copy("Possible duplicate", "疑似重复"), Tone::Caution))
        }
        Status::NeedsAccount if layout != RowLayout::List => None,
        Status::NeedsAccount => Some((tr::copy("Choose account", "请选择账户"), Tone::Caution)),
        Status::NeedsAttention => Some((tr::attention(), Tone::Caution)),
    };
    let mapping = mapped_account(draft, provider, &c.method)
        .as_ref()
        .map(|a| format!(" → {}", selected_account_label(a)))
        .unwrap_or_default();
    let category = match c.row.kind {
        Kind::TransferIn | Kind::TransferOut => tr::copy("Transfer", "转账").into(),
        Kind::NeedsDirection => tr::attention().into(),
        _ => super::finance::category_label(&c.category),
    };
    if single_receipt && status != Status::PossibleDuplicate && (selected || !selectable) {
        return view().test_id(&format!("import-row-{i}")).child(
            compact::row(move || open_panel(Panel::Row(i)))
                .disabled(move || status == Status::Duplicate)
                .accessibility_label(move || {
                    Some(format!("{} {name}", tr::copy("Review", "核对")).into())
                })
                .px_1()
                .child(
                    view()
                        .flex_1()
                        .gap_1()
                        .child(
                            text(tr::copy("Category & details", "分类与详情"))
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(
                            text(category)
                                .typo(Type::Caption)
                                .text_color(color::muted()),
                        ),
                )
                .child(status_tag.map(|(label, tone)| badge(label, tone, None)))
                .child(icon(Icon::ChevronRight, 14.0, color::faint())),
        );
    }
    let meta =
        if draft.receipt_batch && status == Status::Duplicate {
            draft.journal.iter().find(|entry| matches!(
            &entry.source, navi_finance::journal::Source::Statement { provider: key, id }
            if key == provider.key() && id == &c.id
        )).map(|entry| {
            let existing = entry.own_postings().map(|posting| {
                crate::ui::currency::signed(posting.amount, posting.account.currency())
            }).collect::<Vec<_>>().join(" · ");
            format!("{} {existing}", tr::copy("Already recorded", "账本已有"))
        }).unwrap_or_else(|| tr::duplicate().into())
        } else if status == Status::PossibleDuplicate {
            c.transaction
                .as_ref()
                .and_then(|t| matching_kept(t, &draft.journal).next())
                .map(|t| format!("{} {} · {}", tr::copy("Matches", "已有"), t.payee, t.at))
                .unwrap_or_else(|| {
                    tr::copy(
                        "Same account and amount on nearby dates in this batch",
                        "本批次含同账户、同金额、相近日期的凭证",
                    )
                    .into()
                })
        } else {
            format!(
                "{} · {}{mapping} · {category}",
                row_date(&c, false),
                c.method
            )
        };
    let meta = if c.row.is_payment_notice() {
        format!("{} · {meta}", tr::copy("Payment notice", "支付通知"))
    } else {
        meta
    };
    let select_name = name.clone();
    let detail_name = name.clone();
    let stacked = || window().width.0 / font_scale() < 345.0;
    let name_color = if status == Status::Duplicate {
        color::muted()
    } else {
        color::ink()
    };
    let amount_color = if status != Status::Duplicate
        && matches!(c.row.kind, Kind::Income | Kind::Refund | Kind::TransferIn)
    {
        color::positive()
    } else {
        name_color
    };
    view()
        .test_id(&format!("import-row-{i}"))
        .flex_row()
        .items_start()
        .gap_1()
        .child(
            (!single_receipt || status == Status::PossibleDuplicate || (selectable && !selected))
                .then(move || {
                    checkbox()
                        .checked(move || selected)
                        .disabled(move || !selectable)
                        .accessibility_label(move || {
                            Some(format!("{} {select_name}", tr::copy("Select", "选择")).into())
                        })
                        .on_change(move |next: &bool| {
                            if status == Status::PossibleDuplicate && *next && !selected {
                                open_panel(Panel::Row(i));
                            } else {
                                haptic(Haptic::Selection);
                                fail(
                                    error,
                                    data::update(|d| {
                                        d.selected.insert(i, *next);
                                    }),
                                );
                            }
                        })
                        .w(px(44.0))
                        .min_h(px(compact::ROW))
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .indicator_style(|s| {
                            s.size(px(23.0))
                                .rounded_full()
                                .border(px(1.5))
                                .border_color(color::line_strong())
                                .items_center()
                                .justify_center()
                                .checked(|s| s.bg(color::action()).border_color(color::action()))
                        })
                        .indicator(when(
                            move || selected,
                            || icon(Icon::Check, 15.0, color::on_action()),
                        ))
                }),
        )
        .child(
            row_button(move || open_panel(Panel::Row(i)))
                .accessibility_label(move || {
                    Some(format!("{} {detail_name}", tr::copy("Review", "核对")).into())
                })
                .disabled(move || status == Status::Duplicate)
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(compact::ROW))
                .py_2()
                .px_1()
                .gap_1()
                .flex_col()
                .items_stretch()
                .child(
                    view()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .style_when(stacked, |s| s.flex_col().gap_1().items_stretch())
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .style_when(stacked, |s| s.flex_grow(0.0).basis(auto()))
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .child(
                                    text(name)
                                        .typo(Type::Headline)
                                        .text_color(name_color)
                                        .max_w(relative(1.0)),
                                )
                                .child(status_tag.map(|(label, tone)| badge(label, tone, None))),
                        )
                        .child(
                            text(amount)
                                .typo(Type::Amount)
                                .tabular_nums()
                                .text_color(amount_color),
                        ),
                )
                .child(text(meta).typo(Type::Caption).text_color(color::muted())),
        )
}

fn panel_actions(
    p: Panel,
    panel: Signal<Option<Panel>>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let close = move || panel.set(None);
    if let Panel::Row(i) = p
        && data::rows()
            .get(i)
            .is_some_and(|c| c.status == Status::PossibleDuplicate)
    {
        return view()
            .flex_row()
            .gap_2()
            .child(
                Btn::ghost()
                    .label(|| tr::copy("Keep unselected", "保持不导入").into())
                    .on_press(move || {
                        fail(
                            error,
                            data::update(|d| {
                                d.selected.insert(i, false);
                            }),
                        );
                        close();
                    }),
            )
            .child(
                view().flex_1().child(
                    Btn::tonal()
                        .label(|| tr::copy("Import anyway", "仍然导入").into())
                        .on_press(move || {
                            fail(
                                error,
                                data::update(|d| {
                                    d.selected.insert(i, true);
                                }),
                            );
                            close();
                        }),
                ),
            );
    }
    view()
}

fn edit_panel(
    p: Panel,
    panel: Signal<Option<Panel>>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let Some(d) = data::current() else {
        return view();
    };
    let Some(report) = data::report() else {
        return view();
    };
    let provider = report.provider.clone();
    let mut body = view().gap_3();
    let mut accounts: Vec<_> = crate::ui::account_purpose::daily_accounts()
        .into_iter()
        .map(|a| {
            let purpose = finance::account_purpose(&a);
            (a, purpose)
        })
        .collect();
    let saved = finance::accounts_snapshot();
    accounts.extend(
        d.pending_purposes
            .iter()
            .filter(|(a, _)| !saved.contains(a))
            .map(|(a, p)| (a.clone(), Some(*p))),
    );
    match p {
        Panel::Method(method) => {
            let currencies: BTreeSet<_> = data::rows()
                .iter()
                .filter(|c| c.method == method)
                .filter_map(|c| Currency::parse(&c.row.currency))
                .collect();
            let purpose_hint = method_purpose(&provider, &method);
            body = body.child(
                text(tr::method())
                    .typo(Type::Body)
                    .text_color(color::muted()),
            );
            if purpose_hint == Some(AccountPurpose::Credit) {
                body = body.child(
                    text(tr::copy(
                        "Credit payments belong to a liability account.",
                        "请为消费信贷选择负债账户。",
                    ))
                    .typo(Type::Caption)
                    .text_color(color::muted()),
                );
            }
            if currencies.len() > 1 {
                body = body.child(text(tr::copy("A payment mapping uses one native currency. Other-currency rows need a matching account before importing.", "每种付款方式只关联一个币种。请为其他币种的交易另选账户。")).typo(Type::Caption).text_color(color::caution()));
            }
            let mut options = view();
            let mut shown = false;
            for (account, purpose) in accounts.into_iter().filter(|(a, _)| {
                currencies.contains(&a.currency())
                    && purpose_hint.is_none_or(|hint| a.kind() == hint.kind())
            }) {
                let selected = mapped_account(&d, &provider, &method).as_ref() == Some(&account);
                let method = method.clone();
                let provider = provider.clone();
                if shown {
                    options = options.child(hairline(0.0));
                }
                shown = true;
                options = options.child(account_option_with_purpose(
                    account,
                    purpose,
                    selected,
                    move |account| match data::update(|d| {
                        d.rules
                            .remember_method(provider.clone(), &method, account.clone())
                    }) {
                        Ok(()) => panel.set(None),
                        Err(_) => error.set(Some(tr::failed().into())),
                    },
                ));
            }
            if shown {
                body = body.child(detail_kit::group(
                    tr::copy("Existing accounts", "已有账户"),
                    options,
                ));
            }
            body = body.child(new_account(
                currencies.into_iter().collect(),
                None,
                purpose_hint,
                move |account, purpose| match data::update(|d| {
                    if let Some(purpose) = purpose {
                        d.pending_purposes.entry(account.clone()).or_insert(purpose);
                    }
                    d.rules.remember_method(provider.clone(), &method, account);
                }) {
                    Ok(()) => panel.set(None),
                    Err(_) => error.set(Some(tr::failed().into())),
                },
            ));
        }
        Panel::Other(i) => {
            let Some(row) = data::rows().get(i).cloned() else {
                return body;
            };
            let Some(source_currency) = Currency::parse(&row.row.currency) else {
                return body;
            };
            let own = mapped_account(&d, &provider, &row.method);
            body = body.child(
                text(tr::copy(
                    "Choose the other account to record both sides of the transfer.",
                    "选择转账的另一账户以记录两侧金额。",
                ))
                .typo(Type::Body)
                .text_color(color::muted()),
            );
            let mut options = view();
            let mut shown = false;
            for (account, purpose) in accounts
                .into_iter()
                .filter(|(a, _)| a.currency() == source_currency && Some(a) != own.as_ref())
            {
                let selected =
                    d.corrections.get(&i).and_then(|c| c.other.as_ref()) == Some(&account);
                if shown {
                    options = options.child(hairline(0.0));
                }
                shown = true;
                options = options.child(account_option_with_purpose(
                    account,
                    purpose,
                    selected,
                    move |account| match data::update(|d| {
                        if let Some(c) = d.corrections.get_mut(&i) {
                            c.other = Some(account.clone());
                        }
                    }) {
                        Ok(()) => panel.set(Some(Panel::Row(i))),
                        Err(_) => error.set(Some(tr::failed().into())),
                    },
                ));
            }
            if shown {
                body = body.child(detail_kit::group(
                    tr::copy("Existing accounts", "已有账户"),
                    options,
                ));
            }
            body = body.child(new_account(
                vec![source_currency],
                own,
                None,
                move |account, purpose| match data::update(|d| {
                    if let Some(c) = d.corrections.get_mut(&i) {
                        if let Some(purpose) = purpose {
                            d.pending_purposes.entry(account.clone()).or_insert(purpose);
                        }
                        c.other = Some(account);
                    }
                }) {
                    Ok(()) => panel.set(Some(Panel::Row(i))),
                    Err(_) => error.set(Some(tr::failed().into())),
                },
            ));
        }
        Panel::Row(i) => {
            let Some(c) = data::rows().get(i).cloned() else {
                return body;
            };
            let mapping = mapped_account(&d, &provider, &c.method);
            let mut facts = vec![
                (
                    if c.row.is_payment_notice() {
                        tr::copy("Notification time", "通知时间")
                    } else {
                        tr::copy("Date", "日期")
                    }
                    .into(),
                    row_date(&c, true),
                ),
                (tr::copy("Amount", "金额").into(), row_amount(&c)),
                (
                    tr::copy("Payment method", "付款方式").into(),
                    format!(
                        "{} → {}",
                        c.method,
                        mapping
                            .as_ref()
                            .map(selected_account_label)
                            .unwrap_or_else(|| tr::copy("Choose account", "请选择账户").into())
                    ),
                ),
            ];
            if let Some(item) = c.row.item.as_ref().filter(|item| !item.is_empty()) {
                facts.push((tr::copy("Description", "说明").into(), item.clone()));
            }
            if d.receipt_batch
                && let Some(reference) = &c.row.reference
            {
                facts.push((
                    if c.row.is_payment_notice() {
                        tr::copy("Local notice ID", "本地通知编号")
                    } else if reference.starts_with("auto-") {
                        tr::copy("Local receipt ID", "本地凭证编号")
                    } else {
                        tr::copy("Transaction reference", "交易单号")
                    }
                    .into(),
                    reference.clone(),
                ));
            }
            body = body.child(detail_kit::facts(
                if d.receipt_batch {
                    tr::copy("New receipt", "本次凭证")
                } else {
                    tr::copy("Statement row", "账单记录")
                },
                facts,
            ));
            if crate::data::extensions::enrich_available() {
                body = body.child(enrichment_panel(i, error));
            }
            let Some(source_currency) = Currency::parse(&c.row.currency) else {
                return body.child(
                    text(tr::copy(
                        "Unsupported statement currency. This row cannot be imported.",
                        "不支持此账单币种，无法导入该行。",
                    ))
                    .typo(Type::Body)
                    .text_color(color::caution()),
                );
            };
            if mapping.is_none_or(|a| a.currency() != source_currency) {
                let method = c.method.clone();
                body = body.child(
                    Btn::tonal()
                        .label(|| tr::copy("Map payment method", "关联付款账户").into())
                        .on_press(move || panel.set(Some(Panel::Method(method.clone())))),
                );
            }
            if c.status == Status::PossibleDuplicate
                && let Some(t) = &c.transaction
            {
                let matches: Vec<_> = matching_kept(t, &d.journal).collect();
                let mut list = view();
                for (idx, kept) in matches.iter().enumerate() {
                    let account_label = kept
                        .own_postings()
                        .map(|p| {
                            format!(
                                "{} {}",
                                selected_account_label(&p.account),
                                crate::ui::currency::signed(p.amount, p.account.currency())
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let categories = kept
                        .postings
                        .iter()
                        .filter(|p| {
                            matches!(
                                p.account.kind(),
                                AccountKind::Expenses | AccountKind::Income
                            )
                        })
                        .map(|p| super::finance::category_label(&p.account))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if idx > 0 {
                        list = list.child(hairline(0.0));
                    }
                    list = list.child(
                        view()
                            .py_2()
                            .gap_1()
                            .child(
                                text(if kept.payee.is_empty() {
                                    kept.note.clone()
                                } else {
                                    kept.payee.clone()
                                })
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                            )
                            .child(
                                text(kept.at.to_string())
                                    .typo(Type::Caption)
                                    .tabular_nums()
                                    .text_color(color::muted()),
                            )
                            .child(
                                text(account_label)
                                    .typo(Type::Body)
                                    .tabular_nums()
                                    .text_color(color::ink()),
                            )
                            .child((!categories.is_empty()).then(|| {
                                text(categories)
                                    .typo(Type::Caption)
                                    .text_color(color::muted())
                            })),
                    );
                }
                if !matches.is_empty() {
                    body = body.child(detail_kit::group(tr::copy("Existing records", "已有的记录"), list))
                        .child(text(tr::copy("Same own account, amount and day or neighbouring day. Select Import anyway only if these are different transactions.", "同一自有账户、相同金额、相隔一天以内。确认不是同一笔后再选择仍然导入。")).typo(Type::Subhead).text_color(color::muted()));
                }
                let other_receipts: Vec<_> = data::rows()
                    .iter()
                    .enumerate()
                    .filter(|(index, candidate)| {
                        *index != i && candidate.status == Status::PossibleDuplicate
                    })
                    .filter_map(|(_, candidate)| candidate.transaction.clone())
                    .collect();
                let related: Vec<_> = matching_kept(t, &other_receipts).collect();
                if !related.is_empty() {
                    let mut comparisons = view();
                    for (index, entry) in related.into_iter().enumerate() {
                        if index > 0 {
                            comparisons = comparisons.child(hairline(0.0));
                        }
                        let amounts = entry
                            .own_postings()
                            .map(|posting| {
                                format!(
                                    "{} {}",
                                    selected_account_label(&posting.account),
                                    crate::ui::currency::signed(
                                        posting.amount,
                                        posting.account.currency()
                                    )
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" · ");
                        comparisons = comparisons.child(
                            view()
                                .py_2()
                                .gap_1()
                                .child(
                                    text(entry.payee.clone())
                                        .typo(Type::Headline)
                                        .text_color(color::ink()),
                                )
                                .child(
                                    text(entry.at.to_string())
                                        .typo(Type::Caption)
                                        .text_color(color::muted()),
                                )
                                .child(text(amounts).typo(Type::Body).text_color(color::ink())),
                        );
                    }
                    body = body.child(detail_kit::group(
                        tr::copy("Other pending receipts", "同批待确认凭证"),
                        comparisons,
                    ));
                }
            }
            let mut types = view().flex_row().flex_wrap().gap_2();
            for (kind, label) in [
                (Kind::Expense, s().spending),
                (Kind::Income, s().income),
                (Kind::Refund, tr::refund()),
                (Kind::TransferIn, tr::incoming()),
                (Kind::TransferOut, tr::outgoing()),
            ] {
                let active = c.row.kind == kind;
                let original_category = c.category.clone();
                types = types.child(choice_chip(label.into(), active, move || {
                    haptic(Haptic::Selection);
                    let result = data::update(|d| {
                        let target = if kind == Kind::Income {
                            AccountKind::Income
                        } else {
                            AccountKind::Expenses
                        };
                        let category = if original_category.kind() == target {
                            original_category.clone()
                        } else if target == AccountKind::Income {
                            defaults::other_income().in_currency(source_currency)
                        } else {
                            defaults::other_expense().in_currency(source_currency)
                        };
                        let other = d
                            .corrections
                            .get(&i)
                            .filter(|edit| edit.kind == kind)
                            .and_then(|edit| edit.other.clone());
                        d.corrections.insert(
                            i,
                            Correction {
                                kind,
                                category,
                                other,
                            },
                        );
                    });
                    if result.is_ok() && matches!(kind, Kind::TransferIn | Kind::TransferOut) {
                        panel.set(Some(Panel::Other(i)));
                    }
                    fail(error, result);
                }));
            }
            body = body
                .child(
                    text(tr::copy("Type", "交易类型"))
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .child(types);
            if matches!(c.row.kind, Kind::TransferIn | Kind::TransferOut) {
                let kind = c.row.kind;
                let category = c.category.clone();
                let other = d.corrections.get(&i).and_then(|edit| edit.other.as_ref());
                body = body
                    .child((other.is_some()).then(|| {
                        text(format!(
                            "{} · {}",
                            tr::other(),
                            other.map(selected_account_label).unwrap_or_default()
                        ))
                        .typo(Type::Body)
                        .text_color(color::ink())
                    }))
                    .child(Btn::tonal().label(|| tr::other().into()).on_press(move || {
                        match data::update(|d| {
                            d.corrections.entry(i).or_insert(Correction {
                                kind,
                                category: category.clone(),
                                other: None,
                            });
                        }) {
                            Ok(()) => panel.set(Some(Panel::Other(i))),
                            Err(_) => error.set(Some(tr::failed().into())),
                        }
                    }));
            } else if c.row.kind != Kind::NeedsDirection {
                let remember = signal(false);
                let target_kind = if c.row.kind == Kind::Income {
                    AccountKind::Income
                } else {
                    AccountKind::Expenses
                };
                let mut categories: BTreeSet<Account> = defaults::all()
                    .into_iter()
                    .map(|a| a.in_currency(source_currency))
                    .filter(|a| a.kind() == target_kind)
                    .collect();
                categories.extend(
                    finance::accounts_snapshot()
                        .iter()
                        .filter(|a| a.kind() == target_kind && a.currency() == source_currency)
                        .cloned(),
                );
                let mut chips = view().flex_row().flex_wrap().gap_2();
                for category in categories {
                    let active = c.category == category;
                    let label = super::finance::category_label(&category);
                    let kind = c.row.kind;
                    let payee = c.row.payee.clone();
                    chips = chips.child(choice_chip(label, active, move || {
                        haptic(Haptic::Selection);
                        fail(
                            error,
                            data::update(|d| {
                                if remember.get_untracked()
                                    && let Some(p) = payee.as_deref()
                                {
                                    d.rules.remember_payee(p, category.clone());
                                }
                                d.corrections.insert(
                                    i,
                                    Correction {
                                        kind,
                                        category: category.clone(),
                                        other: None,
                                    },
                                );
                            }),
                        );
                    }));
                }
                body = body
                    .child(
                        text(tr::copy("Category", "分类"))
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                    )
                    .child(c.row.payee.is_some().then(|| {
                        switch_row(remember, || {
                            tr::copy(
                                "Remember category for this payee",
                                "选择分类时记住此交易对方",
                            )
                            .into()
                        })
                    }))
                    .child(chips);
                if c.row.payee.is_some() {
                    body = body.child(text(tr::copy("Remembered categories apply to this payee in later imports after confirmation.", "确认导入后会记住交易对方的分类，用于以后导入。" )).typo(Type::Caption).text_color(color::muted()));
                }
            }
        }
    }
    body
}

fn enrichment_panel(index: usize, error: Signal<Option<String>>) -> impl IntoElement {
    use crate::data::extensions::{self, EnrichmentCard};
    let busy = signal(false);
    let result = signal(None::<Result<Vec<EnrichmentCard>, String>>);
    view().gap_2()
        .child(Btn::tonal().label(||tr::copy("Get extension suggestions","获取扩展建议").into()).busy(move||busy.get()).on_press(move||{
            if busy.get_untracked(){return;}
            busy.set(true);result.set(None);
            tasks::spawn_app(async move {
                let outcome=extensions::enrich_row(index).await;
                result.try_set(Some(outcome));busy.try_set(false);
            });
        }))
        .child(dynamic(move||{
            let Some(outcome)=result.get()else{return view().into_element();};
            let cards=match outcome {
                Err(problem)=>return text(problem).typo(Type::Caption).text_color(color::danger()).into_element(),
                Ok(cards) if cards.is_empty()=>return text(tr::copy("No applicable extension suggestions for this row.","此账单行暂无可用扩展建议。")).typo(Type::Caption).text_color(color::muted()).into_element(),
                Ok(cards)=>cards,
            };
            view().gap_2().children(cards.into_iter().enumerate().map(|(i,card_value)|{
                let chosen=card_value.clone();
                let mut fields=Vec::new();
                if let Some(payee)=card_value.payee.as_ref(){fields.push(format!("{} → {payee}",tr::copy("Merchant","商户")));}
                if let Some(category)=card_value.category.as_ref(){fields.push(format!("{} → {}",tr::copy("Category","分类"),super::finance::category_label(category)));}
                card().test_id(&format!("import-enrichment-suggestion-{i}")).p(px(space::CARD)).gap_1()
                    .children(fields.into_iter().map(|field|text(field).typo(Type::Body).text_color(color::ink())))
                    .child(text(format!("{} {} · {}",tr::copy("Suggested by","建议来自"),card_value.name,card_value.reason)).typo(Type::Caption).text_color(color::muted()))
                    .child(Btn::tonal().label(||tr::copy("Apply suggestion","应用建议").into()).on_press(move||{
                        match extensions::apply_enrichment(&chosen){Ok(())=>{error.set(None);result.set(None);},Err(problem)=>error.set(Some(problem))}
                    }))
            })).child(text(tr::copy("Applies to this draft row only. Confirm the import separately to write records.","仅修改当前草稿行；账单仍需单独确认后才写入。")).typo(Type::Caption).text_color(color::muted())).into_element()
        }))
}

fn choice_chip(label: String, active: bool, press: impl Fn() + 'static) -> impl IntoElement {
    row_button(press)
        .min_h(px(crate::ui::theme::size::TOUCH))
        .px_3()
        .py_2()
        .rounded_full()
        .border(px(0.5))
        .border_color(if active {
            color::accent()
        } else {
            color::line_strong()
        })
        .bg(if active {
            color::accent_soft()
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .child(active.then(|| icon(Icon::Check, 14.0, color::accent_ink())))
        .child(text(label).typo(Type::Subhead).text_color(if active {
            color::accent_ink()
        } else {
            color::ink()
        }))
}

fn new_account(
    currencies: Vec<Currency>,
    excluded: Option<Account>,
    purpose_hint: Option<AccountPurpose>,
    save: impl Fn(Account, Option<AccountPurpose>) + 'static,
) -> View {
    use crate::ui::segmented::{Segment, segmented};
    let Some(first) = currencies.first().copied() else {
        return view();
    };
    let name = signal(String::new());
    let purpose = signal(purpose_hint.unwrap_or(AccountPurpose::Bank));
    let currency = signal(first);
    let candidate = computed(move || {
        Account::new_in(purpose.get().kind(), &name.get(), currency.get())
            .ok()
            .filter(|a| {
                a.is_cash()
                    && purpose_hint.is_none_or(|hint| a.kind() == hint.kind())
                    && Some(a) != excluded.as_ref()
                    && !finance::archived_accounts().contains(a)
            })
    });
    view()
        .gap_3()
        .pt_4()
        .child(
            text(tr::copy("New account", "新建账户"))
                .typo(Type::Headline)
                .text_color(color::ink()),
        )
        .child(purpose_field(purpose))
        .child(if currencies.len() == 1 {
            text(format!("{} · {first}", s().currency_label))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .into_element()
        } else {
            field(
                || s().currency_label,
                segmented(
                    currencies
                        .into_iter()
                        .map(|c| Segment::new(c, move || c.code().into()))
                        .collect(),
                    move || currency.get(),
                    move |c| currency.set(c),
                ),
            )
            .into_element()
        })
        .child(field(
            || tr::copy("Account name", "账户名称"),
            text_input(name).label(|| tr::copy("Account name", "账户名称")),
        ))
        .child(
            Btn::primary()
                .label(|| tr::copy("Use account", "使用此账户").into())
                .disabled(move || candidate.get().is_none())
                .on_press(move || {
                    if let Some(a) = candidate.get_untracked() {
                        let new_purpose = (!finance::accounts_snapshot().contains(&a))
                            .then(|| purpose.get_untracked());
                        dismiss_keyboard();
                        save(a, new_purpose);
                    }
                }),
        )
}
