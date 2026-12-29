//! Only an explicit selection turns a local search result into a visible scope.
use super::*;
use crate::features::finance::ledger;

#[derive(Default, Clone, PartialEq)]
struct Recent(Vec<String>);

type Balances = std::collections::BTreeMap<navi_finance::account::Account, i64>;

struct Choice {
    group: Option<&'static str>,
    glyph: Icon,
    label: String,
    fill: String,
    scope: Option<work::Lens>,
}

fn token(value: &str) -> Option<(usize, char, &str)> {
    let (pos, mark) = value
        .char_indices()
        .rev()
        .find(|(_, c)| matches!(c, '/' | '@' | '／' | '＠'))?;
    if pos > 0
        && value[..pos].ends_with(|c: char| c.is_ascii_alphanumeric() || c == ':' || c == '/')
    {
        return None;
    }
    let query = &value[pos + mark.len_utf8()..];
    (!query.contains(char::is_whitespace) && query.chars().count() <= 36)
        .then_some((pos, mark, query))
}

fn suggestions(mark: char, q: &str, balances: Option<&Balances>) -> Vec<Choice> {
    let query = q.to_lowercase();
    let matches = |label: &str| {
        let lower = label.to_lowercase();
        let mut chars = lower.chars();
        query.chars().all(|q| chars.any(|c| c == q))
    };
    if matches!(mark, '/' | '／') {
        let mut commands = [
            (
                Icon::Receipt,
                copy("Expense", "记账"),
                copy("Spent ", "花了"),
            ),
            (Icon::Utensils, copy("Meal", "饮食"), copy("I ate ", "吃了")),
            (
                Icon::Scale,
                copy("Weight", "体重"),
                copy("My weight is ", "体重 "),
            ),
            (
                Icon::Chart,
                copy("Analysis", "分析"),
                copy(
                    "Break down this month’s expenses by category.",
                    "按分类分析本月支出，列出变化最大的三项。",
                ),
            ),
            (
                Icon::Target,
                copy("Budget", "预算"),
                copy(
                    "How much of this month’s budget is left?",
                    "这个月的预算还剩多少？",
                ),
            ),
            (
                Icon::Wallet,
                copy("Holdings", "持仓"),
                copy("Summarize my holdings.", "汇总我的持仓和分布。"),
            ),
            (
                Icon::Calendar,
                copy("Review", "复盘"),
                copy(
                    "Review the past seven days.",
                    "复盘最近七天的收支和健康记录。",
                ),
            ),
            (
                Icon::Chart,
                copy("Today view", "今天视图"),
                work::skills::today_prompt(s().lang),
            ),
            (
                Icon::Bookmark,
                copy("Memory", "记忆"),
                copy("Please remember: ", "请记住："),
            ),
        ]
        .into_iter()
        .enumerate()
        .filter(|(_, (_, label, fill))| matches(label) || matches(fill))
        .map(|(i, (glyph, label, fill))| Choice {
            group: Some(match i {
                0..=2 => copy("Log", "记录"),
                3..=6 => copy("Analysis & review", "分析与复盘"),
                _ => copy("Personalize", "个性化"),
            }),
            glyph,
            label: label.into(),
            fill: fill.into(),
            scope: None,
        })
        .collect::<Vec<_>>();
        global::<Recent>().with(|recent| {
            for c in &mut commands {
                if recent.0.contains(&c.fill) {
                    c.group = Some(copy("Recent", "最近使用"));
                }
            }
            // Search all templates by name or text. With just "/" show recent and logging actions.
            if query.is_empty() {
                let mut index = 0;
                commands.retain(|item| {
                    index += 1;
                    index <= 3 || recent.0.contains(&item.fill)
                });
            }
            commands.sort_by_key(|c| {
                recent
                    .0
                    .iter()
                    .position(|f| f == &c.fill)
                    .unwrap_or(usize::MAX)
            });
        });
        let mut previous = None;
        for c in &mut commands {
            if c.group == previous {
                c.group = None;
            } else {
                previous = c.group;
            }
        }
        return commands;
    }
    let mut rows = Vec::new();
    let today = clock::today();
    for (days, label) in [
        (1, copy("Today", "今天")),
        (7, copy("Last 7 days", "近 7 天")),
        (30, copy("Last 30 days", "近 30 天")),
    ] {
        if matches(label) {
            let mut lens = work::Lens::object("period", label.into(), String::new());
            lens.current = Some(crate::features::metrics::Span {
                from: today.plus_days(1 - days),
                to: today,
            });
            rows.push(Choice {
                group: None,
                glyph: Icon::Calendar,
                label: label.into(),
                fill: String::new(),
                scope: Some(lens),
            });
        }
    }
    assistant::with_current(|session| {
        if let Some(s) = session {
            for m in s
                .messages
                .iter()
                .rev()
                .filter(|m| {
                    matches!(m.role, Role::User | Role::Assistant)
                        && !m.folded
                        && m.images.is_empty()
                        && !m.text.trim().is_empty()
                })
                .map(|m| m.text.trim().chars().take(120).collect::<String>())
                .filter(|s| matches(&format!("{} {}", copy("Message", "消息"), s)))
                .take(3)
            {
                let label = format!("{} · {}", copy("Message", "消息"), m);
                rows.push(Choice {
                    group: None,
                    glyph: Icon::Conversation,
                    scope: Some(work::Lens::object("message", label.clone(), m)),
                    label,
                    fill: String::new(),
                });
            }
            for report in s
                .messages
                .iter()
                .rev()
                .filter_map(|m| match m.exhibit.as_deref() {
                    Some(work::Exhibit::Report(r) | work::Exhibit::HealthOverview(r)) => Some(r),
                    _ => None,
                })
                .take(4)
            {
                let lens = report.request.lens();
                let label = format!("{} · {}", copy("Report", "报告"), lens.title());
                if matches(&label) {
                    rows.push(Choice {
                        group: None,
                        glyph: Icon::Chart,
                        label,
                        fill: String::new(),
                        scope: Some(lens),
                    });
                }
            }
        }
    });
    let mut add = |glyph, kind: &str, label: String, selection: String| {
        if matches(&label) {
            let lens = work::Lens::object(kind, label.clone(), selection);
            if lens.valid() {
                rows.push(Choice {
                    group: None,
                    glyph,
                    label,
                    fill: String::new(),
                    scope: Some(lens),
                });
            }
        }
    };
    for a in ledger::active_accounts()
        .into_iter()
        .filter(|a| a.kind().is_own())
        .filter(|a| matches(&format!("{} {}", copy("Account", "账户"), a.as_str())))
        .take(8)
    {
        let mut caption = format!("{} · {}", copy("Account", "账户"), a.as_str());
        if a.is_cash()
            && let Some(amount) = balances.and_then(|b| b.get(&a))
        {
            caption.push_str(&format!(
                " · {}",
                crate::i18n::money_format::format(
                    navi_finance::assets::displayed(&a, *amount),
                    a.currency()
                )
            ));
        }
        add(Icon::Wallet, "account", caption, a.as_str().into());
    }
    for sec in ledger::holdings_snapshot()
        .securities
        .iter()
        .filter(|s| matches(&format!("{} {}", copy("Holding", "持仓"), s.name)))
        .take(8)
    {
        add(
            Icon::Chart,
            "security",
            format!("{} · {}", copy("Holding", "持仓"), sec.name),
            sec.id.clone(),
        );
    }
    // The ledger is in chronological order. Borrow entries, newest first.
    for t in ledger::transactions_snapshot()
        .iter()
        .rev()
        .filter(|t| {
            matches(&format!(
                "{} {} {}",
                copy("Record", "记录"),
                t.at.date(),
                t.payee
            ))
        })
        .take(8)
    {
        let mut caption = format!("{} · {} {}", copy("Record", "记录"), t.at.date(), t.payee);
        if let Some(p) = t.own_postings().next() {
            caption.push_str(&format!(
                " · {}",
                crate::i18n::money_format::format(p.amount, p.account.currency())
            ));
        }
        add(Icon::Receipt, "transaction", caption, t.id.clone());
    }
    rows
}

pub(super) fn picker(
    input: nsh_core::element::LinkedSignal<String>,
    error: Signal<Option<String>>,
    focus: ElementRef,
) -> impl IntoElement {
    let referencing =
        computed(move || input.with(|s| token(s).is_some_and(|(_, c, _)| matches!(c, '@' | '＠'))));
    let balances = computed(move || {
        if !referencing.get() {
            return None;
        }
        let day = clock::today();
        navi_finance::journal::own_balances_checked(
            ledger::transactions_snapshot()
                .iter()
                .filter(|t| t.at.date() <= day.0),
        )
        .ok()
    });
    dynamic(move || {
        let value = input.get();
        let (pos, mark, query) = token(&value)?;
        if assistant::busy() && matches!(mark, '@' | '＠') {
            return None;
        }
        let prefix = value[..pos].to_owned();
        let choices = balances.with(|b| suggestions(mark, query, b.as_ref()));
        let empty = choices.is_empty();
        Some(
            crate::ui::surface::form_scroll()
                .max_h(px(184.))
                .rounded(px(radius::WELL))
                .style_with(crate::ui::material::dialog_finish)
                .child(
                    view()
                        .p_1()
                        .child(empty.then(|| {
                            text(copy("No matches", "没有匹配项"))
                                .typo(Type::Subhead)
                                .text_color(color::muted())
                                .p_3()
                        }))
                        .children(choices.into_iter().map(move |item| {
                            let fill = format!("{}{}", prefix, item.fill);
                            view()
                                .child(item.group.map(|name| {
                                    text(name)
                                        .typo(Type::Caption)
                                        .text_color(color::muted())
                                        .px_3()
                                        .pt_2()
                                }))
                                .child(
                                    button()
                                        .min_h(px(46.))
                                        .px_3()
                                        .flex_row()
                                        .gap_3()
                                        .items_center()
                                        .active(|s| s.bg(color::accent_soft()))
                                        .on_press(move || {
                                            let result = if let Some(scope) = &item.scope {
                                                assistant::conversation::reference(
                                                    fill.clone(),
                                                    scope.clone(),
                                                )
                                            } else {
                                                let result = assistant::set_composer(fill.clone());
                                                if result.is_ok() {
                                                    global::<Recent>().update(|recent| {
                                                        recent.0.retain(|s| s != &item.fill);
                                                        recent.0.insert(0, item.fill.clone());
                                                        recent.0.truncate(3);
                                                    });
                                                }
                                                result
                                            };
                                            report(error, result);
                                            focus.focus();
                                        })
                                        .child(icon(item.glyph, 18., color::accent_ink()))
                                        .child(
                                            text(item.label)
                                                .typo(Type::Subhead)
                                                .text_color(color::ink())
                                                .number_of_lines(1)
                                                .flex_1(),
                                        )
                                        .child(icon(Icon::Plus, 15., color::muted())),
                                )
                        })),
                ),
        )
    })
}
