//! Only an explicit selection turns a local search result into a visible scope.
use super::*;
use crate::features::finance::ledger;

struct Choice {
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

fn suggestions(mark: char, q: &str) -> Vec<Choice> {
    let query = q.to_lowercase();
    let matches = |label: &str| label.to_lowercase().contains(&query);
    if matches!(mark, '/' | '／') {
        return [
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
                Icon::Bookmark,
                copy("Memory", "记忆"),
                copy("Please remember: ", "请记住："),
            ),
        ]
        .into_iter()
        .filter(|(_, label, _)| matches(label))
        .map(|(glyph, label, fill)| Choice {
            glyph,
            label: label.into(),
            fill: fill.into(),
            scope: None,
        })
        .collect();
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
            lens.current = Some(assistant::reports::Span {
                from: today.plus_days(1 - days),
                to: today,
            });
            rows.push(Choice {
                glyph: Icon::Calendar,
                label: label.into(),
                fill: String::new(),
                scope: Some(lens),
            });
        }
    }
    assistant::with_current(|session| {
        if let Some(s) = session {
            for report in s
                .messages
                .iter()
                .rev()
                .filter_map(|m| match m.exhibit.as_deref() {
                    Some(work::Exhibit::Report(r)) => Some(r),
                    _ => None,
                })
                .take(4)
            {
                let lens = report.request.lens();
                let label = format!("{} · {}", copy("Report", "报告"), lens.title());
                if matches(&label) {
                    rows.push(Choice {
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
        add(
            Icon::Wallet,
            "account",
            format!("{} · {}", copy("Account", "账户"), a.as_str()),
            a.as_str().into(),
        );
    }
    for sec in ledger::holdings()
        .securities
        .into_iter()
        .filter(|s| matches(&format!("{} {}", copy("Holding", "持仓"), s.name)))
        .take(8)
    {
        add(
            Icon::Chart,
            "security",
            format!("{} · {}", copy("Holding", "持仓"), sec.name),
            sec.id,
        );
    }
    let mut tx = ledger::transactions();
    tx.sort_by_key(|t| std::cmp::Reverse(t.at));
    for t in tx
        .into_iter()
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
        add(
            Icon::Receipt,
            "transaction",
            format!("{} · {} {}", copy("Record", "记录"), t.at.date(), t.payee),
            t.id,
        );
    }
    rows
}

pub(super) fn picker(
    input: Signal<String>,
    error: Signal<Option<String>>,
    focus: ElementRef,
) -> impl IntoElement {
    dynamic(move || {
        let value = input.get();
        let (pos, mark, query) = token(&value)?;
        if assistant::busy() && matches!(mark, '@' | '＠') {
            return None;
        }
        let prefix = value[..pos].to_owned();
        let choices = suggestions(mark, query);
        let empty = choices.is_empty();
        Some(
            crate::ui::surface::form_scroll()
                .max_h(px(184.))
                .rounded(px(radius::WELL))
                .bg(color::surface())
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
                                        assistant::set_composer(fill.clone())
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
                                .child(icon(Icon::Plus, 15., color::muted()))
                        })),
                ),
        )
    })
}
