use super::*;
fn review_hint(draft: &Draft, row: &Candidate) -> Option<&'static str> {
    use navi_finance::import::store::automatic::{ReviewReason, review_reason};
    if row.exact.is_some() || row.status == Status::PossibleDuplicate {
        return None;
    }
    if row.status == Status::NeedsAccount && draft.payment_candidates(0).next().is_some() {
        return Some(tr::copy(
            "A saved payment may match. Compare it before choosing an account.",
            "已找到同额交易，可先核对是否为同一笔。",
        ));
    }
    let receipt = &row.row;
    Some(
        match review_reason(
            &draft.parsed.provider,
            receipt,
            &draft.rules,
            clock::today().0,
        )? {
            ReviewReason::Method if receipt.payment_method.is_none() => tr::copy(
                "The receipt has no payment method. Check the account.",
                "凭证未注明付款方式，请核对扣款账户。",
            ),
            ReviewReason::Method => tr::copy(
                "This payment method has no exact account rule.",
                "此付款方式还没有精确匹配的账户规则。",
            ),
            ReviewReason::Merchant if receipt.payee.is_none() => tr::copy(
                "No merchant was provided. Check the category.",
                "凭证未注明商户，请核对分类。",
            ),
            ReviewReason::Merchant => tr::copy(
                "No saved category for this merchant yet.",
                "此商户还没有记住的分类。",
            ),
            ReviewReason::Conflict => tr::copy(
                "The receipt category differs from the saved rule.",
                "凭证分类与已保存的规则不同，请核对。",
            ),
            ReviewReason::NotEligible => tr::copy(
                "Check the payment date and amount.",
                "请核对付款日期与金额。",
            ),
            ReviewReason::OpenDraft => return None,
        },
    )
}

fn comparison(draft: &Draft, row: &Candidate, error: Signal<Option<String>>) -> impl IntoElement {
    let mut sources = view().gap_2();
    for (index, report) in std::iter::once(draft.parsed.as_ref())
        .chain(&draft.companions)
        .enumerate()
    {
        let receipt = &report.rows[0];
        let mut label = tr::provider_name(report.provider.key());
        if receipt.is_payment_notice() {
            label.push_str(tr::copy(" · notification time", " · 通知时间"));
        } else if receipt.reference.as_deref().is_some_and(|id| {
            navi_finance::import::receipts::is_observation(report.provider.key(), id)
        }) {
            label.push_str(tr::copy(" · payment screen", " · 支付结果页"));
        }
        let at = receipt.at;
        let time = if at.date() == row.row.at.date() {
            format!("{:02}:{:02}:{:02}", at.hour(), at.minute(), at.second())
        } else {
            transaction_date(at, true, true)
        };
        let detail = [receipt.payee.as_deref(), receipt.payment_method.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        if index > 0 {
            sources = sources.child(hairline(0.0));
        }
        sources = sources.child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .min_h(px(48.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(text(label).typo(Type::Caption).text_color(color::muted()))
                        .child(
                            (!detail.is_empty())
                                .then(|| text(detail).typo(Type::Callout).text_color(color::ink())),
                        ),
                )
                .child(
                    text(time)
                        .typo(Type::Amount)
                        .tabular_nums()
                        .text_color(color::ink()),
                ),
        );
    }
    let choose = move |same| {
        error.set(None);
        fail(error, data::update(|d| d.combine = Some(same)));
    };
    let hint = match draft.combine {
        Some(true) => tr::copy(
            "Save one purchase using the account and category below.",
            "按下方账户和分类记一笔，保留各张凭证的来源。",
        ),
        Some(false) => tr::copy(
            "Save this one first. The others stay pending.",
            "只记当前这笔，其他凭证留待核对。",
        ),
        None => tr::copy(
            "Same amount, within two minutes. Is this one payment?",
            "金额相同，时间相差不超过 2 分钟。是同一笔付款吗？",
        ),
    };
    view()
        .gap_2()
        .child(detail_kit::group(
            tr::copy("Compare receipts", "核对付款凭证"),
            sources,
        ))
        .child(text(hint).typo(Type::Subhead).text_color(color::body()))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child((row.row.kind == Kind::Expense).then(|| {
                    choice_chip(
                        tr::copy("Same payment", "是同一笔").into(),
                        draft.combine == Some(true),
                        move || choose(true),
                    )
                }))
                .child(choice_chip(
                    tr::copy("Review separately", "分开核对").into(),
                    draft.combine == Some(false),
                    move || choose(false),
                )),
        )
}

fn audit_summary(
    draft: Arc<Draft>,
    rows: Arc<Vec<Candidate>>,
    open_panel: impl Fn(Panel) + Copy + 'static,
) -> impl IntoElement {
    use navi_finance::import::audit::{ledger_only, reverse_range};
    let Some(audit) = data::current_audit() else {
        return view();
    };
    let expanded = signal(false);
    let reverse = signal(false);
    let saved = signal(false);
    let limit = signal(12usize);
    let label = format!(
        "{} {}/{} · {}",
        tr::copy("Matched", "账单匹配"),
        audit.matched,
        audit.compared,
        tr::copy("Compare", "查看差异")
    );
    view()
        .gap_2()
        .child(
            Btn::inline()
                .label(move || label.clone().into())
                .on_press(move || expanded.update(|v| *v = !*v))
                .expanded(move || Some(expanded.get())),
        )
        .child(dynamic(move || {
            if !expanded.get() {
                return view();
            }
            let mut body = view().gap_2().child(
                text(tr::copy(
                    "Unique non-conflicting rows. Unmatched does not mean missing.",
                    "按唯一流水核对，排除冲突。未匹配不代表漏记。",
                ))
                .typo(Type::Caption)
                .text_color(color::muted()),
            );
            for (currency, (total, matched)) in &audit.movement {
                let amount = |minor: i128| {
                    format!(
                        "{}{}.{:02}",
                        if minor < 0 { "−" } else { "" },
                        minor.abs() / 100,
                        minor.abs() % 100
                    )
                };
                body = body.child(
                    text(format!(
                        "{currency} · {} {} · {} {}",
                        tr::copy("File net", "文件净额"),
                        amount(*total),
                        tr::copy("Matched net", "匹配净额"),
                        amount(*matched)
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::body()),
                );
            }
            let groups = [
                (
                    tr::copy("Account differs", "账户不符"),
                    &audit.account_changes,
                ),
                (tr::copy("Date differs", "日期不符"), &audit.date_changes),
                (tr::copy("Refund to link", "退款待关联"), &audit.refunds),
                (tr::copy("Possible duplicate", "疑似重复"), &audit.possible),
                (tr::copy("Unmatched expense", "支出待核实"), &audit.expenses),
            ];
            for (title, indices) in groups {
                if indices.is_empty() {
                    continue;
                }
                body = body.child(
                    text(format!("{title} · {}", indices.len()))
                        .typo(Type::Headline)
                        .text_color(color::ink()),
                );
                for &i in indices.iter().take(limit.get()) {
                    let row = &rows[i];
                    let label = format!(
                        "{} · {} · {}",
                        row.row.at.date(),
                        row_name(row),
                        row_amount(row)
                    );
                    body = body.child(
                        row_button(move || open_panel(Panel::Row(i)))
                            .child(text(label).typo(Type::Subhead).text_color(color::body())),
                    );
                }
            }
            let mut more = groups.iter().any(|(_, items)| items.len() > limit.get());
            if let Some((first, last)) = reverse_range(&draft, &rows) {
                let label = format!(
                    "{first} – {last} · {}",
                    tr::copy("Full export: check ledger", "确认区间完整，反查账本")
                );
                body = body.child(
                    Btn::inline()
                        .label(move || label.clone().into())
                        .on_press(move || reverse.update(|v| *v = !*v))
                        .expanded(move || Some(reverse.get())),
                );
                if reverse.get() {
                    let indices = ledger_only(&draft, &rows);
                    body = body.child(
                        text(format!(
                            "{} · {}",
                            tr::copy(
                                "Same source and accounts, absent from file",
                                "同来源、同账户，文件中未找到"
                            ),
                            indices.len()
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    );
                    if saved.get() {
                        body = body.child(
                            text(tr::copy(
                                "Saved in Auto-capture receipts → Reconciliation history",
                                "已保存至「自动记账 → 账单核对历史」",
                            ))
                            .typo(Type::Subhead)
                            .text_color(color::body()),
                        );
                    } else {
                        let draft = draft.clone();
                        body = body.child(
                            Btn::tonal()
                                .label(|| tr::copy("Save reconciliation", "保存核对结果").into())
                                .on_press(move || match data::save_reconciliation(&draft) {
                                    Ok(()) => saved.set(true),
                                    Err(_) => crate::ui::toast::show_toast(
                                        tr::copy(
                                            "Could not save. Reopen the review and try again.",
                                            "保存失败，请重新打开账单后再试。",
                                        ),
                                        None,
                                    ),
                                }),
                        );
                    }
                    more |= indices.len() > limit.get();
                    for j in indices.into_iter().take(limit.get()) {
                        let t = &draft.journal[j];
                        let amounts = t
                            .own_postings()
                            .map(|p| {
                                format!(
                                    "{} {}",
                                    p.account.currency().code(),
                                    navi_finance::money::format(p.amount)
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" / ");
                        body = body.child(
                            text(format!("{} · {} · {amounts}", t.at.date(), t.payee))
                                .typo(Type::Subhead)
                                .text_color(color::body()),
                        );
                    }
                }
            }
            body.child(more.then(|| {
                Btn::inline()
                    .label(|| tr::copy("More", "查看更多").into())
                    .on_press(move || limit.update(|n| *n += 12))
            }))
        }))
}

pub(super) fn review_body(
    draft: Arc<Draft>,
    filter: Signal<ReviewFilter>,
    open_panel: impl Fn(Panel) + Copy + 'static,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let Some(report) = data::report() else {
        return view();
    };
    let rows = data::rows();
    let count = |kind: ReviewFilter| rows.iter().filter(|c| kind.matches(c)).count();
    let duplicates = count(ReviewFilter::Duplicates);
    let matched = count(ReviewFilter::Matched);
    let conflicts = count(ReviewFilter::Conflicts);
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
            key if navi_finance::statement::CanonicalSource::wallet(key).is_some() => {
                tr::provider_name(key)
            }
            _ => provider_title(provider),
        };
        view()
            .gap_1()
            .child(
                text(row_name(row))
                    .typo(Type::Title)
                    .text_color(color::ink()),
            )
            .child(crate::features::finance::ui::currency::headline(
                row_amount(row),
                Type::Lead,
                color::ink(),
                0.0,
            ))
            .child(
                text(if draft.companions.is_empty() {
                    format!("{source} · {}", row_date(row, true))
                } else {
                    transaction_date(row.row.at, false, true)
                })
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
    if let Some(source) = data::ocr_source(&draft) {
        body = body.child(ocr::review(&draft, &source, open_panel));
        if source.needs_review() {
            return body;
        }
    }
    if !draft.receipt_batch {
        body = body.child(audit_summary(draft.clone(), rows.clone(), open_panel));
    }
    if single_receipt
        && draft.companions.is_empty()
        && (data::automatic::enabled() || rows[0].status == Status::NeedsAccount)
        && let Some(reason) = review_hint(&draft, &rows[0])
    {
        body = body.child(text(reason).typo(Type::Subhead).text_color(color::body()));
    }
    if !draft.companions.is_empty() {
        body = body.child(comparison(&draft, &rows[0], error));
    }
    // Decide which evidence belongs to the payment before asking the owner
    // to map an account that a companion might already identify.
    if !draft.companions.is_empty() && draft.combine.is_none() {
        return body;
    }
    let methods: BTreeSet<_> = rows
        .iter()
        .filter(|c| c.exact.is_none())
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
                Some(tr::copy("Matched by card details", "已根据银行卡信息匹配"))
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
                .map(|a| {
                    let name = selected_account_label(a);
                    if name == method {
                        String::new()
                    } else {
                        format!("→ {name}")
                    }
                })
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
                        .reveal(!reduce_motion())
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
    let mut transactions = view().gap_2();
    if !single_receipt {
        let title = if draft.receipt_batch {
            tr::copy("Transactions", "交易")
        } else {
            tr::copy("Statement check", "账单核对")
        };
        transactions =
            transactions.child(text(title).typo(Type::Headline).text_color(color::ink()));
        let mut tabs = vec![(ReviewFilter::All, tr::copy("All", "全部"), total)];
        if matched > 0 && matched < rows.len() && !draft.receipt_batch {
            tabs.push((
                ReviewFilter::Outstanding,
                tr::copy("Unmatched", "未匹配"),
                rows.len() - matched,
            ));
        }
        if !draft.receipt_batch && count(ReviewFilter::Ready) < rows.len() {
            tabs.push((
                ReviewFilter::Ready,
                tr::copy("To add", "待补记"),
                count(ReviewFilter::Ready),
            ));
        }
        tabs.extend([
            (
                ReviewFilter::Attention,
                tr::copy("Pending", "待处理"),
                count(ReviewFilter::Attention),
            ),
            (
                ReviewFilter::Duplicates,
                tr::copy("Duplicates", "疑似重复"),
                duplicates,
            ),
            (
                ReviewFilter::Conflicts,
                tr::copy("Amount differs", "金额不符"),
                conflicts,
            ),
            (
                ReviewFilter::Matched,
                tr::copy("Matched", "已匹配"),
                matched,
            ),
            (ReviewFilter::Skipped, tr::copy("Skipped", "忽略"), skipped),
        ]);
        tabs.retain(|(kind, _, n)| *n > 0 || *kind == current_filter);
        if tabs.len() > 3 {
            let controls = tabs.into_iter().map(move |(kind, label, n)| {
                super::editor::choice_chip(
                    format!("{label} {n}"),
                    kind == current_filter,
                    move || filter.set(kind),
                )
            });
            transactions =
                transactions.child(view().flex_row().flex_wrap().gap_2().children(controls));
        } else if tabs.len() > 1 {
            let segments = tabs
                .into_iter()
                .map(|(kind, label, n)| Segment::new(kind, move || format!("{label} {n}").into()))
                .collect();
            transactions = transactions.child(segmented(
                segments,
                move || filter.get(),
                move |next| filter.set(next),
            ));
        }
    }
    let indices: Rc<Vec<usize>> = Rc::new(
        rows.iter()
            .enumerate()
            .filter(|(_, c)| single_receipt || current_filter.matches(c))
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
        transactions = transactions.child(
            text(tr::copy(
                "Check payments with matching amounts and nearby times, even across accounts.",
                "同额、时间接近的付款可能来自不同渠道，请核对后再选。",
            ))
            .typo(Type::Caption)
            .text_color(color::muted()),
        );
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

pub(super) fn issue_reason(code: statement::IssueCode) -> &'static str {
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
pub(super) enum RowLayout {
    Receipt,
    SharedMapping,
    List,
}

pub(super) fn review_row(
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
    let has_target = single_receipt
        && status == Status::NeedsAccount
        && draft.payment_candidates(i).next().is_some();
    let selectable =
        matches!(status, Status::New | Status::PossibleDuplicate) && c.transaction.is_some();
    let status_tag = match status {
        Status::New => None,
        Status::Duplicate if matches!(c.exact, Some(ExactMatch::File(_))) => {
            Some((tr::copy("Repeated row", "文件内重复"), Tone::Neutral))
        }
        Status::Duplicate => Some((tr::duplicate(), Tone::Neutral)),
        Status::Conflict => Some((tr::copy("Amount differs", "金额不符"), Tone::Caution)),
        Status::PossibleDuplicate => {
            Some((tr::copy("Possible duplicate", "疑似重复"), Tone::Caution))
        }
        Status::NeedsAccount if layout != RowLayout::List => None,
        Status::NeedsAccount => Some((tr::copy("Choose account", "请选择账户"), Tone::Caution)),
        Status::NeedsAttention => Some((tr::attention(), Tone::Caution)),
    };
    let mapping = mapped_account(draft, provider, &c.method)
        .as_ref()
        .map(selected_account_label)
        .filter(|name| name != &c.method)
        .map(|name| format!(" → {name}"))
        .unwrap_or_default();
    let category = match c.row.kind {
        Kind::TransferIn | Kind::TransferOut => tr::copy("Transfer", "转账").into(),
        Kind::NeedsDirection => tr::attention().into(),
        _ => crate::features::finance::ui::transactions::category_label(&c.category),
    };
    if single_receipt
        && !matches!(
            status,
            Status::PossibleDuplicate | Status::Conflict | Status::Duplicate
        )
        && (selected || !selectable || !draft.companions.is_empty())
    {
        return view()
            .test_id(&format!("import-row-{i}"))
            .child(
                compact::row(move || open_panel(Panel::Row(i)))
                    .accessibility_label(move || {
                        Some(format!("{} {name}", tr::copy("Review", "核对")).into())
                    })
                    .px_1()
                    .child(
                        view()
                            .flex_1()
                            .gap_1()
                            .child(
                                text(if has_target {
                                    tr::copy("Compare payment", "核对已有交易")
                                } else {
                                    tr::copy("Category & details", "分类与详情")
                                })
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
            )
            .child(
                (status == Status::New
                    && c.row.kind == Kind::Expense
                    && data::automatic::enabled())
                .then(|| super::editor::remember_category(draft, i, &c, error))
                .flatten(),
            );
    }
    let meta = if let Some(exact) = c.exact {
        super::editor::match_detail(draft, exact)
    } else if status == Status::PossibleDuplicate {
        c.transaction
            .as_ref()
            .and_then(|t| matching_kept(t, &draft.journal).next())
            .map(|t| {
                format!(
                    "{} {} · {}",
                    tr::copy("Matches", "已有"),
                    t.payee,
                    transaction_date(t.at, true, false)
                )
            })
            .unwrap_or_else(|| {
                tr::copy(
                    "Another receipt in this batch has the same amount",
                    "本批还有相同金额的付款凭证",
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
                                crate::ui::haptics::selection();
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
                                .border(px(
                                    if matches!(status, Status::Conflict | Status::Duplicate) {
                                        0.0
                                    } else {
                                        1.5
                                    },
                                ))
                                .border_color(color::line_strong())
                                .items_center()
                                .justify_center()
                                .checked(|s| s.bg(color::action()).border_color(color::action()))
                        })
                        .indicator(view().child(match status {
                            Status::Conflict => Some(icon(Icon::Alert, 19.0, color::caution())),
                            Status::Duplicate => Some(icon(Icon::Check, 18.0, color::muted())),
                            _ => selected.then(|| icon(Icon::Check, 15.0, color::on_action())),
                        }))
                }),
        )
        .child(
            row_button(move || open_panel(Panel::Row(i)))
                .accessibility_label(move || {
                    Some(format!("{} {detail_name}", tr::copy("Review", "核对")).into())
                })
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
                                        .max_w_full(),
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
