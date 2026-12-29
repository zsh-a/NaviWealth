use super::*;
use navi_finance::journal::Transaction;
pub(super) fn panel_actions(
    p: Panel,
    panel: Signal<Option<Panel>>,
    error: Signal<Option<String>>,
    dismiss: impl Fn(&Draft, usize) + 'static,
) -> impl IntoElement {
    let close = move || panel.set(None);
    if let Panel::Row(i) = p
        && let Some(draft) = data::current()
        && draft.receipt_batch
        && data::rows()
            .get(i)
            .is_some_and(|c| matches!(c.exact, Some(ExactMatch::Journal(_))))
    {
        return view().child(
            Btn::secondary()
                .label(|| tr::copy("Remove receipt only", "仅移出凭证").into())
                .on_press(move || dismiss(&draft, i)),
        );
    }
    if let Panel::Row(i) = p
        && let Some(draft) = data::current()
        && let Some(row) = data::rows().get(i)
        && row.status == Status::PossibleDuplicate
    {
        let receipt = draft.receipt_batch;
        let saved_match = receipt
            && row
                .transaction
                .as_ref()
                .is_some_and(|t| matching_kept(t, &draft.journal).next().is_some());
        return view()
            .flex_row()
            .style_when(|| window().width.0 / font_scale() < 370.0, |s| s.flex_col())
            .gap_2()
            .child(
                Btn::ghost()
                    .label(move || {
                        if saved_match {
                            tr::copy("Already recorded", "已记过，移出").into()
                        } else {
                            tr::copy("Keep unselected", "保持不导入").into()
                        }
                    })
                    .on_press(move || {
                        if saved_match {
                            dismiss(&draft, i);
                            return;
                        }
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
                        .label(move || {
                            if receipt {
                                tr::copy("Select payment", "选为另一笔").into()
                            } else {
                                tr::copy("Import anyway", "仍然导入").into()
                            }
                        })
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

pub(super) fn account_panel(
    p: Panel,
    panel: Signal<Option<Panel>>,
    error: Signal<Option<String>>,
) -> (View, View) {
    let actions;
    let Some(d) = data::current() else {
        return (view(), view());
    };
    let Some(report) = data::report() else {
        return (view(), view());
    };
    let provider = report.provider.clone();
    let mut body = view().gap_3();
    let mut accounts: Vec<_> = crate::features::finance::ui::account_purpose::daily_accounts()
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
    let parent = p.parent();
    match p {
        Panel::Method(method) | Panel::RowMethod(_, method) => {
            let done = move || {
                dismiss_keyboard();
                panel.set(parent.clone());
            };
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
            // Offer both rules together only when this method has one unambiguous
            // merchant in the review. A suggestion never makes a row eligible by itself.
            let rows = data::rows();
            let mut matching = rows
                .iter()
                .enumerate()
                .filter(|(_, c)| c.method == method && c.exact.is_none());
            if let Some((i, c)) = matching.next()
                && matching.next().is_none()
                && c.status == Status::NeedsAccount
                && !d.corrections.contains_key(&i)
                && c.row.payment_method.is_some()
                && !d
                    .rules
                    .methods
                    .get(provider.key())
                    .is_some_and(|m| m.contains_key(&method))
                && let Some(payee) = c.row.payee.clone()
                && !d.rules.payees.contains_key(&payee)
                && let Some(suggestion) =
                    navi_finance::import::suggested_category(&d.journal, &c.row)
                && let Some(account) = suggestion.payment
                && accounts.iter().any(|(a, _)| a == &account)
                && purpose_hint.is_none_or(|hint| account.kind() == hint.kind())
                && !finance::archived_accounts().contains(&suggestion.account)
            {
                let category = suggestion.account;
                let label = format!(
                    "{} · {} · {}",
                    tr::copy("Use & remember", "采用并记住"),
                    selected_account_label(&account),
                    crate::features::finance::ui::transactions::category_label(&category)
                );
                let method = method.clone();
                let provider = provider.clone();
                let done = done.clone();
                body = body
                    .child(
                        text(format!(
                            "{payee} · {} {}",
                            suggestion.purchases,
                            tr::copy("consistent purchases", "笔历史消费一致")
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    )
                    .child(
                        Btn::tonal()
                            .label(move || label.clone().into())
                            .on_press(move || {
                                match data::update(|d| {
                                    d.rules.remember_method(
                                        provider.clone(),
                                        &method,
                                        account.clone(),
                                    );
                                    d.rules.remember_payee(&payee, category.clone());
                                }) {
                                    Ok(()) => done(),
                                    Err(_) => error.set(Some(tr::failed().into())),
                                }
                            }),
                    );
            }
            let mut options = view();
            let mut shown = false;
            for (account, purpose) in accounts.into_iter().filter(|(a, _)| {
                currencies.contains(&a.currency())
                    && purpose_hint.is_none_or(|hint| a.kind() == hint.kind())
            }) {
                let selected = mapped_account(&d, &provider, &method).as_ref() == Some(&account);
                let done = done.clone();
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
                        Ok(()) => done(),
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
            let (form, button) = new_account(
                currencies.into_iter().collect(),
                None,
                purpose_hint,
                move |account, purpose| match data::update(|d| {
                    if let Some(purpose) = purpose {
                        d.pending_purposes.entry(account.clone()).or_insert(purpose);
                    }
                    d.rules.remember_method(provider.clone(), &method, account);
                }) {
                    Ok(()) => done(),
                    Err(_) => error.set(Some(tr::failed().into())),
                },
            );
            body = body.child(form);
            actions = button;
        }
        Panel::Other(i) => {
            let Some(row) = data::rows().get(i).cloned() else {
                return (body, view());
            };
            let Some(source_currency) = Currency::parse(&row.row.currency) else {
                return (body, view());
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
                        Ok(()) => {
                            dismiss_keyboard();
                            panel.set(Some(Panel::Row(i)));
                        }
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
            let (form, button) =
                new_account(vec![source_currency], own, None, move |account, purpose| {
                    match data::update(|d| {
                        if let Some(c) = d.corrections.get_mut(&i) {
                            if let Some(purpose) = purpose {
                                d.pending_purposes.entry(account.clone()).or_insert(purpose);
                            }
                            c.other = Some(account);
                        }
                    }) {
                        Ok(()) => {
                            dismiss_keyboard();
                            panel.set(Some(Panel::Row(i)));
                        }
                        Err(_) => error.set(Some(tr::failed().into())),
                    }
                });
            body = body.child(form);
            actions = button;
        }
        Panel::Row(_) | Panel::Ocr => unreachable!("not an account panel"),
    }
    (body, actions)
}

pub(super) fn edit_row(
    i: usize,
    panel: Signal<Option<Panel>>,
    error: Signal<Option<String>>,
    edits_open: Signal<bool>,
    resolve: impl Fn(&Draft, usize, Resolution) + 'static,
) -> View {
    let Some(d) = data::current() else {
        return view();
    };
    let Some(report) = data::report() else {
        return view();
    };
    let provider = report.provider.clone();
    let mut body = view().gap_3();

    let Some(c) = data::rows().get(i).cloned() else {
        return body;
    };
    let mapping = mapped_account(&d, &provider, &c.method);
    let date_label = if c.row.is_payment_notice() {
        tr::copy("Notification time", "通知时间")
    } else {
        tr::copy("Date", "日期")
    };
    let account = mapping
        .as_ref()
        .map(selected_account_label)
        .unwrap_or_else(|| tr::copy("Choose account", "请选择账户").into());
    let comparing = d.receipt_batch && c.status == Status::PossibleDuplicate;
    let mut facts = if comparing {
        Vec::new()
    } else {
        vec![
            (date_label.into(), row_date(&c, true)),
            (tr::copy("Amount", "金额").into(), row_amount(&c)),
            (
                tr::copy("Payment method", "付款方式").into(),
                format!("{} → {account}", c.method),
            ),
        ]
    };
    if let Some(item) = c.row.item.as_ref().filter(|item| !item.is_empty()) {
        facts.push((tr::copy("Description", "说明").into(), item.clone()));
    }
    if (d.receipt_batch || c.exact.is_some())
        && let Some(reference) = &c.row.reference
        && !c.row.is_payment_notice()
        && !reference.starts_with("auto-")
        && provider.key() != "bank-sms"
    {
        facts.push((
            tr::copy("Transaction reference", "交易单号").into(),
            reference.clone(),
        ));
    }
    let source = if d.receipt_batch {
        match provider.key() {
            "bank-sms" => tr::copy("Bank SMS", "银行短信"),
            "jd" => tr::copy("JD Pay", "京东支付"),
            "alipay" => tr::copy("Alipay", "支付宝"),
            "wechat" => tr::copy("WeChat Pay", "微信支付"),
            _ => tr::copy("New receipt", "本次凭证"),
        }
    } else {
        tr::copy("Statement row", "账单记录")
    };
    if comparing {
        let date = row_date(&c, true);
        let context = if c.row.is_payment_notice() {
            format!("{date_label} · {date}")
        } else {
            date
        };
        // Match the saved entry's reading order; keep the whole account
        // name and amount independent when either needs a second line.
        let mut incoming = view()
            .gap_1()
            .child(
                text(context)
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_color(color::muted()),
            )
            .child(
                text(c.method.clone())
                    .typo(Type::Callout)
                    .text_color(color::ink()),
            )
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(text(account).typo(Type::Body).text_color(color::ink()))
                    .child(
                        text(row_amount(&c))
                            .typo(Type::Body)
                            .tabular_nums()
                            .text_color(color::ink()),
                    ),
            );
        for (label, value) in facts {
            incoming = incoming.child(detail_kit::fact(label, value));
        }
        body = body.child(detail_kit::group(source, incoming));
    } else {
        body = body.child(detail_kit::facts(source, facts));
    }
    if let Some(exact) = c.exact {
        let title = match exact {
            ExactMatch::Journal(_) => tr::copy("Existing record", "账本记录"),
            ExactMatch::File(_) => tr::copy("Same reference in file", "文件内相同单号"),
        };
        let note = if !d.receipt_batch
            && data::current_audit().is_some_and(|a| a.account_changes.contains(&i))
        {
            tr::copy(
                "The payment rule points to another account. Check the rule or the original payment. Do not import twice.",
                "当前付款规则指向其他账户，请核实映射或原交易。此行不会重复导入。",
            )
        } else if !d.receipt_batch
            && data::current_audit().is_some_and(|a| a.date_changes.contains(&i))
        {
            tr::copy(
                "Same reference, different date. Check the original payment. This row won’t be imported again.",
                "单号相同，但日期不同。请核实原交易，本行不会重复导入。",
            )
        } else if c.status == Status::Conflict {
            tr::copy(
                "Same reference, different amount, direction or currency. Check the original. This row won’t be imported.",
                "单号相同，但金额、方向或币种不同。请核对原交易，本行不会导入。",
            )
        } else {
            tr::copy(
                "This row is already accounted for and won’t be imported again.",
                "已匹配到相同记录，本行不会重复导入。",
            )
        };
        return body
            .child(detail_kit::fact(title, match_detail(&d, exact)))
            .child(text(note).typo(Type::Body).text_color(color::body()));
    }
    let target = if matches!(c.status, Status::PossibleDuplicate | Status::NeedsAccount) {
        d.payment_target(i)
    } else {
        None
    };
    if let Some(entry) = target {
        let expected = d.clone();
        body = body.child(detail_kit::group(
            tr::copy("Same amount within two minutes", "两分钟内的同额交易"),
            comparisons(c.transaction.as_ref(), &[entry]).child(
                Btn::primary()
                    .label(|| tr::copy("Link to saved payment", "关联这笔交易，不再入账").into())
                    .on_press(move || resolve(&expected, i, Resolution::Link)),
            ),
        ));
    }
    if c.status == Status::NeedsAccount && target.is_none() {
        let nearby = d.payment_candidates(i).collect::<Vec<_>>();
        if nearby.len() > 1 {
            body = body.child(detail_kit::group(
                tr::copy("Multiple possible matches", "有多笔可能匹配的交易"),
                comparisons(None, &nearby),
            )).child(
                text(tr::copy(
                    "Compare the accounts and times. Only select this as another payment if it is separate.",
                    "请核对账户和时间。只有确认是另一笔交易，才另行记账。",
                )).typo(Type::Subhead).text_color(color::caution()),
            );
        }
    }
    if crate::extension_host::enrich_available() {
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
                .on_press(move || panel.set(Some(Panel::RowMethod(i, method.clone())))),
        );
    }
    if c.status == Status::PossibleDuplicate
        && let Some(t) = &c.transaction
    {
        let matches = matching_kept(t, &d.journal)
            .filter(|other| target.is_none_or(|entry| entry.id != other.id))
            .collect::<Vec<_>>();
        if !matches.is_empty() {
            let note = if d.receipt_batch {
                tr::copy(
                    "Already recorded removes this receipt only. The saved record stays unchanged.",
                    "移出这张凭证不会改动已有记录。",
                )
            } else {
                tr::copy(
                    "Check the account and time. Import only if this is a different transaction.",
                    "请核对账户和时间，确认是另一笔交易后再导入。",
                )
            };
            body = body
                .child(detail_kit::group(
                    tr::copy("Existing records", "已有的记录"),
                    comparisons(Some(t), &matches),
                ))
                .child(text(note).typo(Type::Subhead).text_color(color::muted()));
        }
        let rows = data::rows();
        let related = rows
            .iter()
            .enumerate()
            .filter(|(index, row)| *index != i && row.status == Status::PossibleDuplicate)
            .filter_map(|(_, row)| row.transaction.as_ref())
            .filter(|entry| navi_finance::import::possible_match(t, entry))
            .collect::<Vec<_>>();
        if !related.is_empty() {
            body = body.child(detail_kit::group(
                tr::copy("Other pending receipts", "同批待核对凭证"),
                comparisons(Some(t), &related),
            ));
        }
    }
    if !d.receipt_batch
        && c.status == Status::New
        && let Some(t) = &c.transaction
    {
        let rows = data::rows();
        let mut matches = rows
            .iter()
            .filter(|row| row.status == Status::New)
            .filter_map(|row| row.transaction.as_ref())
            .filter(|other| navi_finance::import::possible_transfer(t, other));
        if let Some(other) = matches.next()
            && matches.next().is_none()
        {
            body = body.child(detail_kit::group(
                tr::copy("Possible transfer in this file", "同批可能的转账"),
                comparisons(None, &[other]).child(text(tr::copy(
                    "If these are two sides of one transfer, record one row as a transfer and deselect the other.",
                    "若为同一笔转账，请将一行改为转账，取消勾选另一行。",
                )).typo(Type::Subhead).text_color(color::caution())),
            ));
        }
    }
    let mut fields = view().gap_3();
    if !d.receipt_batch && c.row.kind == Kind::Refund && c.transaction.is_some() {
        fields = fields.child(refund_choices(&d, i, error));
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
            let result = data::update(|d| {
                if kind != Kind::Refund {
                    d.refunds.remove(&i);
                }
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
    fields = fields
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
        fields =
            fields
                .child((other.is_some()).then(|| {
                    text(format!(
                        "{} · {}",
                        tr::other(),
                        other.map(selected_account_label).unwrap_or_default()
                    ))
                    .typo(Type::Body)
                    .text_color(color::ink())
                }))
                .child(Btn::tonal().label(|| tr::other().into()).on_press(
                    move || match data::update(|d| {
                        d.corrections.entry(i).or_insert(Correction {
                            kind,
                            category: category.clone(),
                            other: None,
                        });
                    }) {
                        Ok(()) => panel.set(Some(Panel::Other(i))),
                        Err(_) => error.set(Some(tr::failed().into())),
                    },
                ));
    } else if c.row.kind != Kind::NeedsDirection {
        let remember = pending_rule(&d, &c);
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
            let label = crate::features::finance::ui::transactions::category_label(&category);
            let kind = c.row.kind;
            let payee = c.row.payee.clone();
            chips = chips.child(choice_chip(label, active, move || {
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
            }));
        }
        fields = fields
            .child(
                text(tr::copy("Category", "分类"))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            )
            .child(remember_category(&d, i, &c, error))
            .child(chips);
    }

    if target.is_some() || c.status == Status::PossibleDuplicate {
        use crate::ui::surface::{disclosure, reveal};
        body.child(hairline(0.0)).child(reveal(
            edits_open,
            fields,
            disclosure(edits_open, || {
                tr::copy("Type and category", "交易类型与分类").into()
            }),
        ))
    } else {
        body.child(fields)
    }
}

// Once a rule is confirmed, a one-off correction must not silently change it.
fn pending_rule(draft: &Draft, row: &Candidate) -> bool {
    row.row.payee.as_ref().is_some_and(|payee| {
        draft.rules.payees.get(payee) == Some(&row.category)
            && draft.baseline_rules.payees.get(payee) != Some(&row.category)
    })
}

pub(super) fn remember_category(
    draft: &Draft,
    i: usize,
    row: &Candidate,
    error: Signal<Option<String>>,
) -> Option<AnyElement> {
    let payee = row.row.payee.clone()?;
    let category = row.category.clone();
    let remember = pending_rule(draft, row);
    if !draft.rules.payees.contains_key(&payee)
        && !draft.corrections.contains_key(&i)
        && let Some(suggestion) = navi_finance::import::suggested_category(&draft.journal, &row.row)
        && !finance::archived_accounts().contains(&suggestion.account)
    {
        let suggested = suggestion.account;
        let alias = if suggestion.includes_variants {
            use navi_finance::import::merchant_key;
            let names: BTreeSet<_> = draft
                .journal
                .iter()
                .filter(|t| {
                    !t.payee.is_empty()
                        && merchant_key(&t.payee).eq(merchant_key(&payee))
                        && t.postings
                            .iter()
                            .any(|p| p.account == suggested && p.amount > 0)
                })
                .map(|t| t.payee.clone())
                .chain([payee.clone()])
                .collect();
            let category = suggested.clone();
            (names.len() > 1
                && names.len() <= 5
                && names
                    .iter()
                    .all(|n| draft.rules.payees.get(n).is_none_or(|a| *a == category)))
            .then(|| {
                let label = format!(
                    "{} · {}",
                    tr::copy("Remember these spellings too", "同时记住以下商户名"),
                    names.iter().cloned().collect::<Vec<_>>().join(" / ")
                );
                Btn::tonal()
                    .label(move || label.clone().into())
                    .on_press(move || {
                        fail(
                            error,
                            data::update(|d| {
                                for name in &names {
                                    d.rules.remember_payee(name, category.clone());
                                }
                                d.corrections.insert(
                                    i,
                                    Correction {
                                        kind: Kind::Expense,
                                        category: category.clone(),
                                        other: None,
                                    },
                                );
                            }),
                        )
                    })
            })
        } else {
            None
        };
        let n = suggestion.purchases;
        let name = crate::features::finance::ui::transactions::category_label(&suggested);
        let title = if suggestion.includes_variants {
            if crate::i18n::catalog::is_zh() {
                format!("相近商户名的 {n} 笔消费都记为「{name}」。")
            } else {
                format!("{n} purchases with similar names used {name}.")
            }
        } else if crate::i18n::catalog::is_zh() {
            format!("此前 {n} 笔都记为「{name}」")
        } else {
            format!("{n} past purchases were marked {name}")
        };
        return Some(
            view()
                .gap_2()
                .child(text(title).typo(Type::Subhead).text_color(color::body()))
                .child(
                    Btn::tonal()
                        .label(|| tr::copy("Apply and remember category", "采用并记住分类").into())
                        .on_press(move || {
                            fail(
                                error,
                                data::update(|d| {
                                    d.rules.remember_payee(&payee, suggested.clone());
                                    d.corrections.insert(
                                        i,
                                        Correction {
                                            kind: Kind::Expense,
                                            category: suggested.clone(),
                                            other: None,
                                        },
                                    );
                                }),
                            )
                        }),
                )
                .child(alias)
                .into_element(),
        );
    }
    if draft.baseline_rules.payees.get(&payee) == Some(&category)
        && draft.rules.payees.get(&payee) == Some(&category)
    {
        return Some(
            text(tr::copy("Category remembered", "已记住此商户的分类"))
                .typo(Type::Caption)
                .text_color(color::muted())
                .into_element(),
        );
    }
    Some(
        bound_switch(
            move || remember,
            move |on| {
                fail(
                    error,
                    data::update(|d| {
                        if on {
                            d.rules.remember_payee(&payee, category.clone());
                        } else if let Some(original) = d.baseline_rules.payees.get(&payee) {
                            d.rules.remember_payee(&payee, original.clone());
                        } else {
                            d.rules.payees.remove(&payee);
                        }
                    }),
                );
            },
            || tr::copy("Remember category for this payee", "记住此商户的分类").into(),
        )
        .into_element(),
    )
}

pub(super) fn match_detail(draft: &Draft, exact: ExactMatch) -> String {
    match exact {
        ExactMatch::Journal(i) => {
            let entry = &draft.journal[i];
            let amounts = entry
                .own_postings()
                .map(|p| {
                    format!(
                        "{} {}",
                        selected_account_label(&p.account),
                        crate::features::finance::ui::currency::signed(
                            p.amount,
                            p.account.currency()
                        )
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ");
            format!("{} · {amounts}", transaction_date(entry.at, true, false))
        }
        ExactMatch::File(i) => {
            let rows = data::rows();
            let other = &rows[i];
            format!(
                "{} {} · {}",
                tr::copy("Line", "来源行"),
                other.row.line.unwrap_or(i + 1),
                row_amount(other)
            )
        }
    }
}

fn refund_choices(draft: &Draft, i: usize, error: Signal<Option<String>>) -> Option<AnyElement> {
    use navi_finance::import::refunds;
    let rows = data::rows();
    let used = crate::infrastructure::database::with(refunds::returned)?.ok()?;
    let candidates = refunds::candidates(draft, &rows, i, used);
    let current = draft.refunds.get(&i);
    if candidates.is_empty() && current.is_none() {
        return None;
    }
    let mut options = Vec::with_capacity(candidates.len());
    for entry in candidates {
        let id = entry.id.clone();
        let selected = current == Some(&id);
        let category = refunds::category(entry)?.clone();
        let name = crate::features::finance::ui::transactions::category_label(&category);
        let posting = entry.own_postings().next()?;
        let amount = crate::features::finance::ui::currency::signed(
            posting.amount,
            posting.account.currency(),
        );
        let label = format!(
            "{} · {amount} · {name}",
            transaction_date(entry.at, true, false)
        );
        options.push((id, category, label, selected));
    }
    options.sort_by_key(|option| !option.3);
    let stale = current.is_some() && !options.iter().any(|option| option.3);
    let limit = signal(5);
    let choices = view()
        .gap_2()
        .child(stale.then(|| {
            Btn::ghost()
                .label(|| tr::copy("Unlink purchase", "取消原消费关联").into())
                .on_press(move || {
                    fail(
                        error,
                        data::update(|d| {
                            d.refunds.remove(&i);
                        }),
                    )
                })
        }))
        .child(dynamic(move || {
            let visible = limit.get();
            let mut list = view().gap_2();
            for (id, category, label, selected) in options.iter().take(visible).cloned() {
                list = list.child(choice_chip(label, selected, move || {
                    // Unlike single-choice chips, a refund link can be deselected.
                    if selected {
                        crate::ui::haptics::selection();
                    }
                    fail(
                        error,
                        data::update(|d| {
                            if selected {
                                d.refunds.remove(&i);
                            } else {
                                d.refunds.insert(i, id.clone());
                                d.corrections.insert(
                                    i,
                                    Correction {
                                        kind: Kind::Refund,
                                        category: category.clone(),
                                        other: None,
                                    },
                                );
                            }
                        }),
                    )
                }));
            }
            list.child((visible < options.len()).then(|| {
                Btn::ghost()
                    .label(|| tr::copy("Earlier purchases", "更早的消费").into())
                    .on_press(move || limit.set(visible + 5))
            }))
        }));
    Some(detail_kit::group(tr::copy("Link to purchase", "关联原消费"), choices).into_element())
}

fn comparisons(candidate: Option<&Transaction>, entries: &[&Transaction]) -> View {
    use crate::features::finance::ui::{currency::signed, transactions::category_label};
    let mut list = view();
    for (i, entry) in entries.iter().enumerate() {
        let accounts = entry
            .own_postings()
            .map(|p| {
                format!(
                    "{} {}",
                    selected_account_label(&p.account),
                    signed(p.amount, p.account.currency())
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let categories = entry
            .postings
            .iter()
            .filter(|p| {
                matches!(
                    p.account.kind(),
                    AccountKind::Expenses | AccountKind::Income
                )
            })
            .map(|p| category_label(&p.account))
            .collect::<Vec<_>>()
            .join(" · ");
        let date = transaction_date(entry.at, true, true);
        let context = match &entry.source {
            navi_finance::journal::Source::Statement { provider, .. } => {
                format!("{} · {date}", tr::provider_name(provider))
            }
            _ => date,
        };
        let name = if entry.payee.is_empty() {
            &entry.note
        } else {
            &entry.payee
        };
        let different_account =
            candidate.is_some_and(|t| !navi_finance::import::same_posting(t, entry));
        if i > 0 {
            list = list.child(hairline(0.0));
        }
        list = list.child(
            view()
                .py_2()
                .gap_1()
                .child((!name.is_empty()).then(|| {
                    text(name.clone())
                        .typo(Type::Headline)
                        .text_color(color::ink())
                }))
                .child(
                    text(context)
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::muted()),
                )
                .child(
                    text(accounts)
                        .typo(Type::Body)
                        .tabular_nums()
                        .text_color(color::ink()),
                )
                .child((!categories.is_empty()).then(|| {
                    text(categories)
                        .typo(Type::Caption)
                        .text_color(color::muted())
                }))
                .child(different_account.then(|| {
                    text(tr::copy(
                        "Same amount within two minutes, different accounts",
                        "同额，间隔不超过 2 分钟，账户不同",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::caution())
                })),
        );
    }
    list
}

pub(super) fn enrichment_panel(index: usize, error: Signal<Option<String>>) -> impl IntoElement {
    use crate::{extension_host as extensions, extension_host::EnrichmentCard};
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
                if let Some(category)=card_value.category.as_ref(){fields.push(format!("{} → {}",tr::copy("Category","分类"),crate::features::finance::ui::transactions::category_label(category)));}
                card().test_id(&format!("import-enrichment-suggestion-{i}")).p(px(space::CARD)).gap_1()
                    .children(fields.into_iter().map(|field|text(field).typo(Type::Body).text_color(color::ink())))
                    .child(text(format!("{} {} · {}",tr::copy("Suggested by","建议来自"),card_value.name,card_value.reason)).typo(Type::Caption).text_color(color::muted()))
                    .child(Btn::tonal().label(||tr::copy("Apply suggestion","应用建议").into()).on_press(move||{
                        match extensions::apply_enrichment(&chosen){Ok(())=>{error.set(None);result.set(None);},Err(problem)=>error.set(Some(problem))}
                    }))
            })).child(text(tr::copy("Applies to this draft row only. Confirm the import separately to write records.","仅修改当前草稿行；账单仍需单独确认后才写入。")).typo(Type::Caption).text_color(color::muted())).into_element()
        }))
}

pub(super) fn choice_chip(
    label: String,
    active: bool,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    row_button(move || {
        if !active {
            crate::ui::haptics::selection();
        }
        press();
    })
    .selected(move || active)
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
) -> (View, View) {
    use crate::ui::segmented::{Segment, segmented};
    let Some(first) = currencies.first().copied() else {
        return (view(), view());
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
    let form = view()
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
        ));
    let actions = view().child(
        Btn::primary()
            .label(|| tr::copy("Use account", "使用此账户").into())
            .disabled(move || candidate.get().is_none())
            .on_press(move || {
                if let Some(a) = candidate.get_untracked() {
                    let new_purpose = (!finance::accounts_snapshot().contains(&a))
                        .then(|| purpose.get_untracked());
                    save(a, new_purpose);
                }
            }),
    );
    (form, actions)
}
