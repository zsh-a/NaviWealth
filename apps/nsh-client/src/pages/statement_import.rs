//! Structured files never use recognition. Review is durable and explicit.
use super::parts::{bottom_bar, bottom_clearance, status_bar, top_bar};
use crate::{
    data::{finance, statement_import as data, tasks},
    i18n::{s, statement_import as tr},
    nav,
    pages::{
        finance::{account_option_with_purpose, purpose_field, selected_account_label},
        rows::PRESS_BLEED,
    },
    ui::{
        Btn, Icon, Size, Type, Typo, Variant, color,
        confirm::destructive,
        feedback::{Tone, badge, empty_state},
        field::{field, text_input},
        icon, radius,
        segmented::{Segment, segmented},
        space,
        surface::{hairline, row_button},
        toggle::switch_row,
    },
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose, defaults},
    currency::Currency,
    import::{Status, store::Correction},
    statement::{self, Kind},
};
use nsh_base::{button, nav_page};
use nsh_core::{Haptic, element::NavPage, prelude::*};
use std::collections::BTreeSet;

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
    PossibleDuplicate,
}

impl ReviewFilter {
    fn matches(self, status: Status) -> bool {
        match self {
            Self::All => true,
            Self::Attention => matches!(status, Status::NeedsAccount | Status::NeedsAttention),
            Self::PossibleDuplicate => status == Status::PossibleDuplicate,
        }
    }
}
fn fail(error: Signal<Option<String>>, result: Result<(), String>) {
    if result.is_err() {
        error.set(Some(tr::failed().into()));
    }
}

pub fn statement_import_page() -> NavPage {
    let panel = signal(None::<Panel>);
    let error = signal(None::<String>);
    let busy = signal(false);
    let shown = signal(50usize);
    let shown_issues = signal(50usize);
    let filter = signal(ReviewFilter::All);
    let pick = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        tasks::spawn_app(async move {
            let request = nsh_core::picker::FilePickRequest::default().filter(
                nsh_core::file_dialog::FileFilter::new("Statement", ["csv", "xlsx", "txt"]),
            );
            let files = pick_files(request).await;
            if let Some(file) = files.first()
                && data::open_file(file.name.clone(), file.data.bytes().to_vec())
                    .await
                    .is_err()
            {
                error.try_set(Some(tr::unreadable().into()));
            }
            busy.try_set(false);
        });
    };
    nav_page().title(||SharedString::from(tr::title())).header_visible(false).status_bar(status_bar).child(
        view().flex_1().bg(color::CANVAS)
        .child(top_bar(
            || tr::title().into(),
            move || match panel.get_untracked() {
                Some(Panel::Other(i)) => panel.set(Some(Panel::Row(i))),
                Some(_) => panel.set(None),
                None => nav::pop(),
            },
            None,
        ))
        .child(scroll().flex_1().keyboard_dismiss_mode(KeyboardDismissMode::OnDrag).child(
            view().px(px(space::GUTTER)).pt_3().pb(move||px(bottom_clearance() + 56.0)).gap_4()
            .child(when(move||error.get().is_some(),move||text(move||error.get().unwrap_or_default()).typo(Type::Body).text_color(color::DANGER)))
            .child(dynamic(move||{
                if let Some(p)=panel.get(){return untracked(||edit_panel(p,panel,error).into_element())}
                let Some(draft)=data::current()else{
                    return empty_state(Icon::Receipt, || tr::title().into())
                        .body(|| tr::formats().into())
                        .action(
                            Btn::primary()
                                .label(|| tr::pick().into())
                                .busy(move || busy.get())
                                .on_press(pick),
                        )
                        .into_element();
                };
                let report=data::report().unwrap();let rows=data::rows();
                let count=|status|rows.iter().filter(|r|r.status==status).count();
                let ready_count = count(Status::New);
                let possible = count(Status::PossibleDuplicate);
                let duplicate_count = count(Status::Duplicate);
                let attention = count(Status::NeedsAccount) + count(Status::NeedsAttention);
                let skipped_count = report.issues.len();
                let summary_strip = view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(badge(
                        format!("{ready_count} {}", tr::ready()),
                        if ready_count > 0 { Tone::Positive } else { Tone::Neutral },
                        None,
                    ))
                    .child((attention > 0).then(|| {
                        badge(
                            format!("{attention} {}", tr::attention()),
                            Tone::Caution,
                            Some(Icon::Alert),
                        )
                    }))
                    .child((possible > 0).then(|| {
                        badge(
                            format!("{possible} {}", tr::copy("possible duplicates", "疑似重复")),
                            Tone::Caution,
                            None,
                        )
                    }))
                    .child((duplicate_count > 0).then(|| {
                        badge(
                            format!("{duplicate_count} {}", tr::duplicate()),
                            Tone::Neutral,
                            None,
                        )
                    }))
                    .child((skipped_count > 0).then(|| {
                        badge(
                            format!("{skipped_count} {}", tr::copy("skipped", "跳过")),
                            Tone::Neutral,
                            None,
                        )
                    }));
                let mut body=view()
                    .gap_3()
                    .child(
                        view()
                            .gap_2()
                            .child(text(draft.name.clone()).typo(Type::Title).text_color(color::INK))
                            .child(summary_strip),
                    );
                let methods:BTreeSet<_>=rows.iter().map(|c|c.method.clone()).collect();
                if !methods.is_empty() {
                    body = body.child(
                        text(tr::copy("Payment methods", "付款方式映射"))
                            .typo(Type::Label)
                            .text_color(color::MUTED)
                            .pt_2(),
                    );
                    let mut method_list = view();
                    for (idx, method) in methods.into_iter().enumerate() {
                        let account = draft.rules.methods.get(report.provider.key()).and_then(|m| m.get(&method));
                        let mapped = account.is_some();
                        let label = format!(
                            "{} · {}",
                            method,
                            account.map(selected_account_label).unwrap_or_else(|| tr::method().to_owned())
                        );
                        let m = method.clone();
                        if idx > 0 {
                            method_list = method_list.child(hairline(0.0));
                        }
                        method_list = method_list.child(
                            row_button(move || panel.set(Some(Panel::Method(m.clone()))))
                                .mx(px(-PRESS_BLEED))
                                .px(px(PRESS_BLEED))
                                .min_h(px(52.0))
                                .py_2()
                                .rounded(px(radius::FIELD))
                                .child(
                                    view()
                                        .size(px(7.0))
                                        .rounded_full()
                                        .flex_shrink_0()
                                        .bg(if mapped { color::POSITIVE } else { color::CAUTION }),
                                )
                                .child(
                                    text(label)
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .typo(Type::Body)
                                        .text_color(if mapped { color::INK } else { color::CAUTION }),
                                )
                                .child(icon(Icon::ChevronRight, 16.0, color::FAINT)),
                        );
                    }
                    body = body.child(method_list);
                }
                body=body.child(text(tr::remember()).typo(Type::Caption).text_color(color::MUTED)).child(hairline(0.0));
                let all_row_count=rows.len();
                body=body.child(segmented(vec![
                    Segment::new(ReviewFilter::All, move || format!("{} ({all_row_count})", tr::copy("All", "全部")).into()),
                    Segment::new(ReviewFilter::Attention, move || format!("{} ({attention})", tr::copy("Needs attention", "待处理")).into()),
                    Segment::new(ReviewFilter::PossibleDuplicate, move || format!("{} ({possible})", tr::copy("Possible duplicates", "疑似重复")).into()),
                ], move || filter.get(), move |next| { filter.set(next); shown.set(50); }));
                let row_count=rows.iter().filter(|c|filter.get().matches(c.status)).count();
                if row_count==0 { body=body.child(text(tr::copy("No records in this view.", "当前筛选下没有记录。")).typo(Type::Body).text_color(color::MUTED).py_4()); }
                for (i,c) in rows.into_iter().enumerate().filter(|(_,c)|filter.get().matches(c.status)).take(shown.get()){
                    let selected=draft.is_selected(i,&c);
                    let is_dup = c.status == Status::Duplicate;
                    let (status_label, status_tone) = match c.status {
                        Status::New => (tr::ready(), Tone::Positive),
                        Status::Duplicate => (tr::duplicate(), Tone::Neutral),
                        Status::PossibleDuplicate => (tr::possible(), Tone::Caution),
                        Status::NeedsAccount => (tr::method(), Tone::Caution),
                        Status::NeedsAttention => (tr::attention(), Tone::Caution),
                    };
                    let name = c.row.payee.clone().unwrap_or_else(|| c.row.description.clone());
                    let cur = Currency::parse(&c.row.currency).unwrap_or_default();
                    let signed = match c.row.kind {
                        Kind::Expense | Kind::TransferOut => -c.row.amount.abs(),
                        Kind::Income | Kind::Refund | Kind::TransferIn => c.row.amount.abs(),
                        Kind::NeedsDirection => c.row.amount,
                    };
                    let amount_text = crate::ui::currency::format(signed, cur);
                    let meta_text = format!(
                        "{} · {}",
                        c.row.at.date(),
                        super::finance::category_label(&c.category)
                    );
                    let selectable=matches!(c.status,Status::New|Status::PossibleDuplicate)&&c.transaction.is_some();
                    let top_line = view()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap_3()
                        .child(
                            text(name)
                                .flex_1()
                                .min_w(px(0.0))
                                .typo(Type::Headline)
                                .text_color(if is_dup { color::MUTED } else { color::INK })
                                .number_of_lines(1),
                        )
                        .child(
                            text(amount_text)
                                .flex_shrink_0()
                                .typo(Type::Headline)
                                .tabular_nums()
                                .text_color(if is_dup { color::MUTED } else { color::INK }),
                        );
                    let meta_line = view()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            text(meta_text)
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .text_color(color::MUTED),
                        )
                        .child(badge(status_label, status_tone, None));
                    let mut row=view()
                        .test_id(&format!("import-row-{i}"))
                        .gap_2()
                        .py_3()
                        .style_when(move || is_dup, |s| s.opacity(0.62))
                        .child(top_line)
                        .child(meta_line);
                    if !is_dup {
                        let select_pill = selectable.then(|| {
                            button()
                                .on_press(move || {
                                    haptic(Haptic::Selection);
                                    fail(error, data::update(|d| { d.selected.insert(i, !selected); }));
                                })
                                .flex_row()
                                .items_center()
                                .gap(px(5.0))
                                .min_h(px(34.0))
                                .px_3()
                                .rounded_full()
                                .hit_slop(EdgeInsets {
                                    top: px(7.0),
                                    bottom: px(7.0),
                                    left: px(4.0),
                                    right: px(4.0),
                                })
                                .bg(if selected { color::ACCENT_SOFT } else { color::SURFACE_2 })
                                .active(|s| s.bg(color::SUNKEN))
                                .child(selected.then(|| icon(Icon::Check, 14.0, color::ACCENT_INK)))
                                .child(
                                    text(tr::copy(
                                        if selected { "Selected" } else { "Select" },
                                        if selected { "已选" } else { "选择" },
                                    ))
                                    .typo(Type::Label)
                                    .text_color(if selected { color::ACCENT_INK } else { color::BODY }),
                                )
                        });
                        row = row.child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(select_pill)
                                .child(
                                    Btn::ghost()
                                        .size(Size::Small)
                                        .label(|| tr::copy("Correct", "修改").into())
                                        .on_press(move || panel.set(Some(Panel::Row(i)))),
                                ),
                        );
                    }
                    body=body.child(row).child(hairline(0.0));
                }
                if row_count>shown.get(){body=body.child(Btn::secondary().label(||tr::copy("Show 50 more rows","再显示 50 条").into()).on_press(move||shown.update(|n|*n+=50)));}
                if filter.get()==ReviewFilter::All && !report.issues.is_empty(){
                    body=body.child(text(tr::skip()).typo(Type::Headline).text_color(color::INK).pt_2()).child(text(tr::issues()).typo(Type::Subhead).text_color(color::MUTED));
                    for issue in report.issues.into_iter().take(shown_issues.get()){
                        let reason=match issue.code{statement::IssueCode::InvalidDate=>tr::copy("Invalid date","日期无效"),statement::IssueCode::IgnoredStatus=>tr::copy("Not completed / refunded purchase","未完成或已退款的原购买记录"),statement::IssueCode::UnsupportedDirection=>tr::attention(),statement::IssueCode::InvalidAmount=>tr::copy("Invalid amount","金额无效"),statement::IssueCode::ZeroAmount=>tr::copy("Zero amount","零金额"),statement::IssueCode::MalformedRow=>tr::copy("Malformed row","行格式无效")};
                        body=body.child(text(format!("{} {} · {}",tr::copy("Line","第"),issue.line,reason)).typo(Type::Subhead).tabular_nums().text_color(color::MUTED));
                    }
                }
                if filter.get()==ReviewFilter::All && report.candidates.saturating_sub(all_row_count)>shown_issues.get(){body=body.child(Btn::secondary().label(||tr::copy("Show 50 more skipped lines","再显示 50 条跳过行").into()).on_press(move||shown_issues.update(|n|*n+=50)));}
                body.child(
                    Btn::new(Variant::Danger)
                        .label(|| tr::copy("Discard this review", "放弃本次核对").into())
                        .on_press(move || {
                            tasks::spawn_app(async move {
                                if destructive(
                                    tr::copy("Discard import?", "放弃导入？"),
                                    tr::copy("No transactions have been saved.", "尚未保存任何交易。"),
                                    s().cancel,
                                    tr::copy("Discard", "放弃"),
                                )
                                .await
                                {
                                    fail(error, data::discard());
                                }
                            });
                        }),
                )
                .into_element()
            }))
        ))
        .child(when(move||data::has_draft()&&panel.get().is_none(),move||bottom_bar(
            view().gap_2()
            .child(text(move || {
                let selected=data::selected_count();
                let pending=data::rows().iter().filter(|c|ReviewFilter::Attention.matches(c.status)).count();
                format!("{} {selected} · {} {pending}",tr::copy("Selected", "已选"),tr::copy("Needs attention", "待处理"))
            }).typo(Type::Caption).text_color(color::MUTED))
            .child(when(move || filter.get()!=ReviewFilter::All, || text(tr::copy("Imports all selected records, including those outside this filter.", "将导入全部已选记录，包括当前筛选外的记录。")).typo(Type::Caption).text_color(color::MUTED)))
            .child(Btn::primary().size(Size::Large).label(move||{
                let count=data::selected_count();
                format!("{} {count}",tr::copy("Import","导入")).into()
            }).disabled(move||data::selected_count()==0)
            .on_press(move||match data::confirm(){Ok(Some(count))=>{crate::ui::toast::show_toast(format!("{} {count}",tr::copy("Imported","已导入")),None);nav::pop();},Ok(None)=>error.set(Some(tr::stale().into())),Err(_)=>error.set(Some(tr::failed().into()))}))
        )))
    )
}

fn edit_panel(
    p: Panel,
    panel: Signal<Option<Panel>>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let Some(d) = data::current() else {
        return view();
    };
    let provider = data::report()
        .map(|r| r.provider)
        .unwrap_or_else(|| statement::review(&d.text, "CNY").provider);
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
            body = body.child(
                text(method.clone())
                    .typo(Type::Title)
                    .text_color(color::INK),
            );
            for (account, purpose) in accounts
                .into_iter()
                .filter(|(a, _)| currencies.contains(&a.currency()))
            {
                let selected = d
                    .rules
                    .methods
                    .get(provider.key())
                    .and_then(|rules| rules.get(&method))
                    == Some(&account);
                let method = method.clone();
                body = body.child(account_option_with_purpose(
                    account,
                    purpose,
                    selected,
                    move |account| {
                        fail(
                            error,
                            data::update(|d| {
                                d.rules.remember_method(provider, &method, account.clone())
                            }),
                        );
                        panel.set(None);
                    },
                ));
            }
            body = body.child(new_account(
                currencies.into_iter().collect(),
                None,
                move |account, purpose| {
                    let m = method.clone();
                    fail(
                        error,
                        data::update(|d| {
                            if let Some(purpose) = purpose {
                                d.pending_purposes.entry(account.clone()).or_insert(purpose);
                            }
                            d.rules.remember_method(provider, &m, account)
                        }),
                    );
                    panel.set(None)
                },
            ));
        }
        Panel::Other(i) => {
            let Some(row) = data::rows().get(i).cloned() else {
                return body;
            };
            let source_currency = Currency::parse(&row.row.currency).unwrap_or_default();
            let own = d
                .rules
                .methods
                .get(provider.key())
                .and_then(|m| m.get(&row.method))
                .cloned();
            body = body.child(text(tr::other()).typo(Type::Title).text_color(color::INK));
            for (account, purpose) in accounts
                .into_iter()
                .filter(|(a, _)| a.currency() == source_currency && Some(a) != own.as_ref())
            {
                let selected =
                    d.corrections.get(&i).and_then(|c| c.other.as_ref()) == Some(&account);
                body = body.child(account_option_with_purpose(
                    account,
                    purpose,
                    selected,
                    move |account| {
                        fail(
                            error,
                            data::update(|d| {
                                if let Some(c) = d.corrections.get_mut(&i) {
                                    c.other = Some(account.clone())
                                }
                            }),
                        );
                        panel.set(Some(Panel::Row(i)));
                    },
                ));
            }
            body = body.child(new_account(
                vec![source_currency],
                own,
                move |account, purpose| {
                    fail(
                        error,
                        data::update(|d| {
                            if let Some(c) = d.corrections.get_mut(&i) {
                                if let Some(purpose) = purpose {
                                    d.pending_purposes.entry(account.clone()).or_insert(purpose);
                                }
                                c.other = Some(account)
                            }
                        }),
                    );
                    panel.set(Some(Panel::Row(i)))
                },
            ));
        }
        Panel::Row(i) => {
            let Some(c) = data::rows().get(i).cloned() else {
                return body;
            };
            let source_currency = Currency::parse(&c.row.currency).unwrap_or_default();
            let signed = match c.row.kind {
                Kind::Expense | Kind::TransferOut => -c.row.amount.abs(),
                Kind::Income | Kind::Refund | Kind::TransferIn => c.row.amount.abs(),
                Kind::NeedsDirection => c.row.amount,
            };
            let title = c
                .row
                .payee
                .clone()
                .unwrap_or_else(|| c.row.description.clone());
            body = body
                .child(
                    view()
                        .gap_1()
                        .pb_3()
                        .border_b(px(0.5))
                        .border_color(color::LINE)
                        .child(
                            view()
                                .flex_row()
                                .items_baseline()
                                .justify_between()
                                .gap_3()
                                .child(
                                    text(title)
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .typo(Type::Title)
                                        .text_color(color::INK),
                                )
                                .child(
                                    text(crate::ui::currency::format(signed, source_currency))
                                        .flex_shrink_0()
                                        .typo(Type::Title)
                                        .tabular_nums()
                                        .text_color(color::INK),
                                ),
                        )
                        .child(
                            text(format!("{} · {}", c.row.at.date(), c.method))
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .text_color(color::MUTED),
                        ),
                )
                .child(
                    text(tr::copy("Type", "交易类型"))
                        .typo(Type::Label)
                        .text_color(color::MUTED)
                        .pt_1(),
                );
            let mut kind_list = view();
            for (idx, (kind, label)) in [
                (Kind::Expense, s().spending),
                (Kind::Income, s().income),
                (Kind::Refund, tr::refund()),
                (Kind::TransferIn, tr::incoming()),
                (Kind::TransferOut, tr::outgoing()),
            ]
            .into_iter()
            .enumerate()
            {
                let active = c.row.kind == kind;
                if idx > 0 {
                    kind_list = kind_list.child(hairline(0.0));
                }
                kind_list = kind_list.child(
                    row_button(move || {
                        haptic(Haptic::Selection);
                        fail(
                            error,
                            data::update(|d| {
                                let category = if kind == Kind::Income {
                                    defaults::other_income()
                                } else {
                                    defaults::other_expense()
                                }
                                .in_currency(source_currency);
                                d.corrections.insert(
                                    i,
                                    Correction {
                                        kind,
                                        category,
                                        other: None,
                                    },
                                );
                                d.selected.remove(&i);
                            }),
                        );
                        if matches!(kind, Kind::TransferIn | Kind::TransferOut) {
                            panel.set(Some(Panel::Other(i)));
                        } else {
                            panel.set(Some(Panel::Row(i)));
                        }
                    })
                    .mx(px(-PRESS_BLEED))
                    .px(px(PRESS_BLEED))
                    .min_h(px(52.0))
                    .py_2()
                    .rounded(px(radius::FIELD))
                    .child(text(label).flex_1().typo(Type::Body).text_color(if active {
                        color::ACCENT_INK
                    } else {
                        color::INK
                    }))
                    .child(active.then(|| icon(Icon::Check, 18.0, color::ACCENT_INK))),
                );
            }
            body = body.child(kind_list);
            if matches!(c.row.kind, Kind::TransferIn | Kind::TransferOut) {
                body = body.child(Btn::tonal().label(|| tr::other().into()).on_press(move || {
                    let _ = data::update(|d| {
                        d.corrections.entry(i).or_insert(Correction {
                            kind: c.row.kind,
                            category: c.category.clone(),
                            other: None,
                        });
                    });
                    panel.set(Some(Panel::Other(i)))
                }));
            } else {
                let remember_payee = signal(false);
                if c.row.payee.is_some() {
                    body = body.child(switch_row(remember_payee, || {
                        tr::copy(
                            "Remember category for this payee",
                            "选择分类时记住此交易对方",
                        )
                        .into()
                    }));
                }
                body = body.child(
                    text(tr::copy("Category", "分类"))
                        .typo(Type::Label)
                        .text_color(color::MUTED)
                        .pt_1(),
                );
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
                for custom in finance::accounts_snapshot()
                    .iter()
                    .filter(|a| a.kind() == target_kind && a.currency() == source_currency)
                    .cloned()
                {
                    categories.insert(custom);
                }
                let mut cat_list = view();
                for (idx, category) in categories.into_iter().enumerate() {
                    let active = c.category == category;
                    let label = super::finance::category_label(&category);
                    let kind = c.row.kind;
                    let payee = c.row.payee.clone();
                    if idx > 0 {
                        cat_list = cat_list.child(hairline(0.0));
                    }
                    cat_list = cat_list.child(
                        row_button(move || {
                            haptic(Haptic::Selection);
                            let remember = remember_payee.get_untracked();
                            let payee = payee.clone();
                            fail(
                                error,
                                data::update(|d| {
                                    if remember && let Some(p) = payee.as_deref() {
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
                            panel.set(None)
                        })
                        .mx(px(-PRESS_BLEED))
                        .px(px(PRESS_BLEED))
                        .min_h(px(52.0))
                        .py_2()
                        .rounded(px(radius::FIELD))
                        .child(text(label).flex_1().typo(Type::Body).text_color(if active {
                            color::ACCENT_INK
                        } else {
                            color::INK
                        }))
                        .child(active.then(|| icon(Icon::Check, 18.0, color::ACCENT_INK))),
                    );
                }
                body = body.child(cat_list);
            }
        }
    }
    body
}
fn new_account(
    currencies: Vec<Currency>,
    excluded: Option<Account>,
    save: impl Fn(Account, Option<AccountPurpose>) + 'static,
) -> View {
    use crate::ui::segmented::{Segment, segmented};
    let Some(first) = currencies.first().copied() else {
        return view();
    };
    let name = signal(String::new());
    let purpose = signal(AccountPurpose::Bank);
    let currency = signal(first);
    let candidate = computed(move || {
        Account::new_in(purpose.get().kind(), &name.get(), currency.get())
            .ok()
            .filter(|a| {
                a.is_cash()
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
                .text_color(color::INK),
        )
        .child(purpose_field(purpose))
        .child(if currencies.len() == 1 {
            text(format!("{} · {first}", s().currency_label))
                .typo(Type::Subhead)
                .text_color(color::MUTED)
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
            Btn::secondary()
                .label(|| tr::copy("Use account", "使用此账户").into())
                .disabled(move || candidate.get().is_none())
                .on_press(move || {
                    if let Some(a) = candidate.get_untracked() {
                        let new_purpose = (!finance::accounts_snapshot().contains(&a))
                            .then(|| purpose.get_untracked());
                        save(a, new_purpose);
                    }
                }),
        )
}
