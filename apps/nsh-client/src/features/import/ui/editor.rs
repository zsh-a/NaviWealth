use super::*;
pub(super) fn panel_actions(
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

pub(super) fn edit_panel(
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
                                crate::features::finance::ui::currency::signed(
                                    p.amount,
                                    p.account.currency()
                                )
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
                        .map(|p| {
                            crate::features::finance::ui::transactions::category_label(&p.account)
                        })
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
                                    crate::features::finance::ui::currency::signed(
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
                    let label =
                        crate::features::finance::ui::transactions::category_label(&category);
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

pub(super) fn new_account(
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
