//! Local reports and review plans share period and spending filters.
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Reports,
    Plans,
    Prompts,
}

pub fn analysis_page() -> NavPage {
    crate::features::settings::ui::kit::page(
        || copy("Local analysis", "本地分析"),
        panel(Section::Reports),
    )
}

pub fn commands_page() -> NavPage {
    let section = signal(if work::workspace().plan.is_some() {
        Section::Plans
    } else {
        Section::Prompts
    });
    let tabs = segmented(
        vec![
            Segment::new(Section::Prompts, || copy("Prompts", "常用提问").into()),
            Segment::new(Section::Plans, || copy("Routines", "分步复盘").into()),
        ],
        move || section.get(),
        move |next| {
            dismiss_keyboard();
            section.set(next);
        },
    );
    crate::features::settings::ui::kit::page_with_tabs(
        || copy("Saved commands", "常用指令"),
        Some(tabs),
        None,
        view()
            .child(
                skills::library()
                    .style_when(move || section.get() != Section::Prompts, |s| s.hidden()),
            )
            .child(
                panel(Section::Plans)
                    .style_when(move || section.get() != Section::Plans, |s| s.hidden()),
            ),
    )
}

fn panel(section: Section) -> View {
    let ws = assistant::reads().workspace;
    let context = computed(work::draft);
    let initial = ws.get_untracked();
    let draft = initial.plan.clone().unwrap_or_else(Plan::standard);
    let period = signal(draft.period.clone());
    let currency = signal(
        context
            .get_untracked()
            .lens
            .as_ref()
            .and_then(|l| l.currency)
            .unwrap_or(draft.currency),
    );
    let selection = context
        .get_untracked()
        .lens
        .as_ref()
        .map(work::Lens::spending)
        .unwrap_or_default();
    let exclude = signal(selection.exclude);
    let title = signal(draft.title.clone());
    let steps = signal(draft.steps.clone());
    let editing = signal(false);
    let filter = signal(selection.filter);
    let category = signal(selection.category);
    let merchant = signal(selection.merchant);
    let omit = signal(selection.omit_largest);
    let links = signal(draft.links);
    let custom = signal(
        !filter.get_untracked().is_empty()
            || !exclude.get_untracked().is_empty()
            || omit.get_untracked()
            || category.get_untracked().is_some()
            || merchant.get_untracked().is_some(),
    );
    let use_lens = signal(
        context
            .get_untracked()
            .lens
            .as_ref()
            .and_then(|l| l.current)
            .is_some_and(|s| s.to.days_since(s.from) < 366 && s.to <= clock::today()),
    );
    let spending = move || work::Spending {
        filter: filter.get().trim().into(),
        exclude: exclude.get().trim().into(),
        omit_largest: omit.get(),
        category: category.get(),
        merchant: merchant.get(),
    };
    let request = move |group: Dimension| -> Result<Request, String> {
        let mut args = if period.get() == "quarter" {
            let today = clock::today();
            json!({"from":today.plus_days(-89),"to":today})
        } else {
            json!({"period":period.get()})
        };
        if use_lens.get()
            && let Some(lens) = context.get().lens
            && let Some(span) = lens.current
        {
            args = json!({"from":span.from,"to":span.to});
            if let Some(before) = lens.previous {
                args["compare_from"] = json!(before.from);
                args["compare_to"] = json!(before.to);
            }
        }
        args["currency"] = json!(currency.get());
        let mut r = Request::parse(&args, group)?;
        if !group.health() {
            r.spending = spending();
        }
        Ok(r)
    };
    let selected = move || {
        Plan {
            title: title.get().trim().into(),
            period: period.get(),
            currency: currency.get(),
            steps: steps.get(),
            spending: spending(),
            anchor: None,
            done: 0,
            links: links.get(),
            skipped: vec![],
            checkpoints: vec![],
        }
        .adjusted(ws.get().plan.as_ref())
    };
    let controls = view()
        .style_when(
            move || section == Section::Plans && !editing.get(),
            |s| s.hidden(),
        )
        .gap_2()
        .child(heading(copy("Period", "分析范围")))
        .child(dynamic(move || {
            context
                .get()
                .lens
                .filter(|_| !editing.get())
                .and_then(|l| l.current)
                .filter(|s| s.to.days_since(s.from) < 366 && s.to <= clock::today())
                .map(move |s| {
                    choice(
                        if s.from == s.to {
                            crate::i18n::s().long_date(s.from)
                        } else {
                            format!("{} – {}", s.from, s.to)
                        },
                        move || use_lens.get(),
                        move || use_lens.set(true),
                    )
                })
        }))
        .child(
            view().flex_row().flex_wrap().gap_1().children(
                [
                    ("week", copy("Week", "本周")),
                    ("month", copy("Month", "本月")),
                    ("quarter", copy("90 days", "近 90 天")),
                ]
                .into_iter()
                .map(move |(key, label)| {
                    Btn::ghost()
                        .size(Size::Small)
                        .label(move || label.into())
                        .on_press(move || {
                            period.set(key.into());
                            use_lens.set(false);
                        })
                        .min_h(px(48.))
                        .style_when(
                            move || !use_lens.get() && period.get() == key,
                            |s| s.bg(color::accent_soft()),
                        )
                }),
            ),
        )
        .child(
            row_button(move || custom.update(|c| *c = !*c))
                .px_0()
                .min_h(px(48.))
                .child(
                    text(move || {
                        format!(
                            "{} · {}",
                            currency.get(),
                            copy("Spending filters", "支出筛选")
                        )
                    })
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1(),
                )
                .child(icon(Icon::Sliders, 18., color::muted())),
        )
        .child(when(
            move || custom.get(),
            move || {
                view()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .children(Currency::ALL.into_iter().map(move |c| {
                                Btn::ghost()
                                    .label(move || c.code().into())
                                    .on_press(move || {
                                        currency.set(c);
                                        if category.get().is_some_and(|a| a.currency() != c) {
                                            category.set(None);
                                        }
                                    })
                                    .style_when(
                                        move || currency.get() == c,
                                        |s| s.bg(color::accent_soft()),
                                    )
                            })),
                    )
                    .child(field(
                        || copy("Only matching", "只看包含"),
                        text_input(filter).test_id("scope-match").placeholder(|| {
                            copy("Merchant, category or account", "商家、分类或账户")
                        }),
                    ))
                    .child(field(
                        || copy("Exclude", "排除"),
                        text_input(exclude)
                            .test_id("scope-exclude")
                            .placeholder(|| copy("Separate terms with commas", "多个词用逗号隔开")),
                    ))
                    .child(choice(
                        copy("Omit largest expense per period", "每期排除最大一笔支出").into(),
                        move || omit.get(),
                        move || omit.update(|v| *v = !*v),
                    ))
                    .child(dynamic(move || {
                        merchant.get().map(|name| {
                            action(
                                format!("{} · {name}", copy("Clear merchant", "清除商家")),
                                move || merchant.set(None),
                            )
                        })
                    }))
                    .child(dynamic(move || {
                        category.get().map(|account| {
                            action(
                                format!(
                                    "{} · {}",
                                    crate::features::records::record_labels::category_label(
                                        &account
                                    ),
                                    copy("Clear category", "清除分类")
                                ),
                                move || category.set(None),
                            )
                        })
                    }))
            },
        ));
    if section == Section::Reports {
        let single = view()
            .gap_2()
            .child(note(
                copy(
                    "Uses confirmed records. No model request.",
                    "仅使用已确认的记录，不发送模型请求。",
                )
                .into(),
            ))
            .child(
                row_button(move || {
                    let closes = use_lens.get()
                        && context.get().lens.as_ref().is_some_and(|l| {
                            matches!(
                                l.asset_question(),
                                Some(navi_extensions::AssetQuestion::Change {})
                            )
                        });
                    finish(
                        request(Dimension::Category).and_then(|q| work::local_portfolio(q, closes)),
                    )
                })
                .px_0()
                .gap_3()
                .min_h(px(48.))
                .disabled(assistant::busy)
                .child(icon(Icon::Wallet, 18., color::accent_ink()))
                .child(
                    text(move || {
                        format!(
                            "{} · {}",
                            copy("Net worth & allocation", "净资产与配置"),
                            currency.get()
                        )
                    })
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1(),
                )
                .child(icon(Icon::ChevronRight, 16., color::muted())),
            )
            .children(Dimension::ALL.into_iter().map(move |group| {
                row_button(move || finish(request(group).and_then(work::local_report)))
                    .px_0()
                    .min_h(px(48.))
                    .disabled(assistant::busy)
                    .child(icon(
                        match group {
                            Dimension::Category => Icon::Chart,
                            Dimension::Merchant => Icon::Receipt,
                            Dimension::Weekday => Icon::Calendar,
                            Dimension::Day => Icon::List,
                            Dimension::Account => Icon::Wallet,
                            Dimension::Repeat => Icon::Refresh,
                            Dimension::Nutrition | Dimension::Protein => Icon::Utensils,
                            Dimension::Steps | Dimension::Weight => Icon::Pulse,
                            Dimension::Sleep => Icon::Moon,
                            Dimension::Paired => Icon::Pulse,
                        },
                        18.,
                        color::accent_ink(),
                    ))
                    .child(
                        text(group.title())
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .flex_1()
                            .min_w(px(0.)),
                    )
                    .child(icon(Icon::ChevronRight, 16., color::muted()))
            }));
        return view().gap_3().child(controls).child(single);
    }
    let plan_panel = routines::active(editing, move || {
        if let Some(plan) = ws.get().plan.clone() {
            title.set(plan.title);
            period.set(plan.period);
            currency.set(plan.currency);
            filter.set(plan.spending.filter);
            exclude.set(plan.spending.exclude);
            omit.set(plan.spending.omit_largest);
            category.set(plan.spending.category);
            steps.set(plan.steps);
            links.set(plan.links);
            merchant.set(plan.spending.merchant);
            custom.set(true);
        }
        editing.set(true);
        use_lens.set(false);
    });
    let editor = when(
        move || editing.get(),
        move || {
            let save = move || {
                let p = selected();
                finish(work::configure(|w| w.plan = Some(p)));
            };
            let hint = copy(
                "Changing the period, filters or completed steps restarts this review.",
                "周期与支出筛选会一并保存。修改范围或已完成步骤后，复盘将从头开始。",
            );
            view()
                .gap_2()
                .child(field(|| copy("Review name", "复盘名称"), text_input(title)))
                .child(note(hint.into()))
                .child(crate::features::settings::ui::kit::section(
                    || copy("Review steps", "复盘步骤"),
                    steps::step_editor(steps, links),
                ))
                .child(
                    Btn::primary()
                        .label(|| copy("Use this plan", "采用此计划").into())
                        .disabled(move || {
                            steps.get().is_empty()
                                || title.get().trim().is_empty()
                                || use_lens.get()
                        })
                        .on_press_silent(save),
                )
                .child(action(s().cancel.into(), move || editing.set(false)))
        },
    );
    let create = when(
        move || !editing.get() && ws.get().plan.is_none(),
        move || {
            Btn::tonal()
                .icon(Icon::Plus)
                .label(|| copy("Create review plan", "制定复盘计划").into())
                .on_press(move || {
                    use_lens.set(false);
                    editing.set(true);
                })
        },
    );
    crate::features::settings::ui::kit::groups()
        .child(controls)
        .child(plan_panel)
        .child(editor)
        .child(create)
        .child(when(
            move || !editing.get(),
            move || routines::saved(editing),
        ))
}
