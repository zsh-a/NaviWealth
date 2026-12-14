//! Only current, usable memories belong on the main reading surface.
use super::*;

pub(super) fn expired(m: &Memory) -> bool {
    m.through.is_some_and(|d| d < clock::today())
}

fn metadata(m: &Memory, grouped_preference: bool) -> String {
    let mut parts = vec![];
    if let Some(rule) = &m.rule {
        parts.push(rule.label());
    } else if m.preference && !grouped_preference {
        parts.push(copy("Preference", "偏好").into());
    }
    if m.thread.is_some() {
        parts.push(studio::memory_topic(m));
    }
    if let Some(day) = m.through {
        let date = s().axis_date(day, day.0.year() != clock::today().0.year());
        parts.push(if s().lang == Lang::Zh {
            format!("{date}到期")
        } else {
            format!("Through {date}")
        });
    }
    parts.join(" · ")
}

fn group(page: Page, section: Option<Category>, items: Vec<Memory>) -> View {
    let mut container = view().gap_2();
    if let Some(title) = section {
        container = container.child(crate::ui::surface::group_label(title.label()));
    }
    container.child(card().overflow_hidden().child(thread_view::continuous_rows(
        move || items.clone(),
        |m| m.id.clone(),
        move |item, index| {
            let preference = section == Some(Category::Preference);
            let info = computed(move || metadata(&item.get(), preference));
            view()
                .child(when(move || index.get() > 0, || hairline(space::CARD)))
                .child(
                    row_button(move || {
                        dismiss_keyboard();
                        page.error.set(None);
                        page.detail.set(Some(item.get_untracked()));
                    })
                    .py_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap_1()
                            .child(
                                text(move || item.get().text)
                                    .typo(Type::Body)
                                    .text_color(color::ink())
                                    .number_of_lines(3),
                            )
                            .child(when(
                                move || !info.with(String::is_empty),
                                move || {
                                    text(move || info.get())
                                        .typo(Type::Caption)
                                        .text_color(color::muted())
                                        .number_of_lines(2)
                                },
                            )),
                    )
                    .child(icon(Icon::ChevronRight, 15., color::muted())),
                )
        },
    )))
}

fn inactive(page: Page, expired: Vec<Memory>, paused: Vec<Memory>) -> View {
    let mut body = view().gap_4();
    if !paused.is_empty() {
        body = body.child(group(page, Some(Category::Paused), paused));
    }
    if !expired.is_empty() {
        body = body.child(group(page, Some(Category::Expired), expired.clone()));
        if !page.query.with(|q| q.trim().is_empty()) {
            return body;
        }
        body = body.child(
            Btn::ghost()
                .label(|| copy("Clear expired memories", "清理已过期记忆").into())
                .disabled(move || page.locked())
                .on_press(move || {
                    let rows = expired.clone();
                    delete_confirmation(
                        copy(
                            "Delete expired memories and all their versions?",
                            "删除已过期记忆及其全部版本？",
                        ),
                        format!(
                            "{} {}",
                            rows.len(),
                            copy(
                                "expired memories across all threads",
                                "条已过期记忆，包含所有主题"
                            )
                        ),
                        move || {
                            assistant::clear_expired(&rows)?;
                            if page.paused.with_untracked(Vec::is_empty) {
                                page.inactive.set(false);
                            }
                            Ok(())
                        },
                        page.error,
                    )
                }),
        );
    }
    body
}

pub(super) fn panel(page: Page) -> impl IntoElement {
    let draft = computed(move || page.show_draft());
    dynamic(move || {
        let (mut expired, mut active): (Vec<_>, Vec<_>) =
            assistant::memories().into_iter().partition(expired);
        let count = expired.len() + page.paused.with(Vec::len);
        let query = page.query.get();
        let searching = !query.trim().is_empty();
        let matches =
            |m: &Memory| crate::ui::field::filter_matches(&query, &[&m.text, &metadata(m, false)]);
        let empty = || {
            text(copy("No matching memories.", "没有匹配的记忆。"))
                .typo(Type::Body)
                .text_color(color::muted())
                .py_3()
                .into_element()
        };
        if page.inactive.get() {
            let mut paused = page.paused.get();
            if searching {
                paused.retain(matches);
                expired.retain(matches);
                if paused.is_empty() && expired.is_empty() {
                    return empty();
                }
            }
            return inactive(page, expired, paused).into_element();
        }
        if searching {
            active.retain(matches);
            return if active.is_empty() {
                empty()
            } else {
                group(page, None, active).into_element()
            };
        }
        let mut body = view().gap_4();
        let draft = draft.get();
        if draft || active.is_empty() {
            let add = Btn::tonal()
                .icon(if draft { Icon::Pencil } else { Icon::Plus })
                .label(move || {
                    if draft {
                        copy("Resume draft", "继续草稿").into()
                    } else {
                        copy("Add memory", "添加记忆").into()
                    }
                })
                .disabled(assistant::busy)
                .on_press(move || page.open.set(true));
            if active.is_empty() {
                body = body.child(
                    crate::ui::feedback::empty_state(Icon::Bookmark, move || {
                        if count == 0 {
                            copy("No saved memories.", "还没有保存的记忆。").into()
                        } else {
                            copy("No active memories.", "没有正在使用的记忆。").into()
                        }
                    })
                    .action(add),
                );
            } else {
                body = body.child(add);
            }
        }
        let review = active.len() > 1 && !draft;
        if !active.is_empty() {
            for (category, items) in sections(active) {
                body = body.child(group(page, category, items));
            }
        }
        if count > 0 {
            body = body.child(
                card().overflow_hidden().child(
                    row_button(move || page.inactive.set(true))
                        .child(
                            text(copy("Inactive memories", "已失效的记忆"))
                                .typo(Type::Body)
                                .text_color(color::ink())
                                .flex_1(),
                        )
                        .child(
                            text(count.to_string())
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                        )
                        .child(icon(Icon::ChevronRight, 15., color::muted())),
                ),
            );
        }
        if review {
            body = body.child(overlap_control(page.error));
        }
        body.into_element()
    })
}

// Display only. Never infer a stored preference or change recall priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Category {
    Preference,
    Finance,
    Health,
    Other,
    Expired,
    Paused,
}

impl Category {
    fn label(self) -> &'static str {
        match self {
            Self::Preference => copy("Personal preferences", "个人偏好"),
            Self::Finance => copy("Finance", "财务"),
            Self::Health => copy("Health & lifestyle", "健康与生活"),
            Self::Paused => copy("Paused", "已暂停"),
            Self::Expired => copy("Expired", "已过期"),
            Self::Other => copy("Other", "其他"),
        }
    }

    fn for_text(text: &str) -> Self {
        use unicode_segmentation::UnicodeSegmentation;
        let lower = text.to_lowercase();
        let matches = |zh: &[&str], en: &[&str]| {
            zh.iter().any(|k| lower.contains(k)) || lower.unicode_words().any(|w| en.contains(&w))
        };
        const FINANCE_ZH: &[&str] = &[
            "预算",
            "收入",
            "支出",
            "开销",
            "消费",
            "工资",
            "薪水",
            "发薪",
            "存款",
            "储蓄",
            "账户",
            "还款",
            "房贷",
            "房租",
            "信用卡",
            "报销",
            "理财",
            "投资",
            "基金",
            "股票",
            "记账",
            "账单",
            "养老保险",
        ];
        const FINANCE_EN: &[&str] = &[
            "budget",
            "salary",
            "paycheck",
            "payday",
            "income",
            "spending",
            "expenses",
            "savings",
            "rent",
            "mortgage",
            "account",
            "credit",
            "investment",
            "investments",
            "stocks",
            "funds",
            "reimbursement",
            "bills",
        ];
        const HEALTH_ZH: &[&str] = &[
            "睡眠",
            "睡觉",
            "早起",
            "步行",
            "散步",
            "跑步",
            "骑行",
            "游泳",
            "锻炼",
            "训练",
            "健身",
            "运动",
            "体重",
            "心率",
            "血压",
            "血糖",
            "饮食",
            "早餐",
            "午餐",
            "晚餐",
            "咖啡",
            "无糖",
            "少糖",
            "控糖",
            "过敏",
            "蛋白质",
            "热量",
        ];
        const HEALTH_EN: &[&str] = &[
            "sleep",
            "walk",
            "walking",
            "running",
            "cycling",
            "exercise",
            "workout",
            "workouts",
            "training",
            "weight",
            "glucose",
            "diet",
            "breakfast",
            "lunch",
            "dinner",
            "coffee",
            "sugar",
            "allergic",
            "protein",
            "calories",
        ];
        if matches(FINANCE_ZH, FINANCE_EN) {
            Self::Finance
        } else if matches(HEALTH_ZH, HEALTH_EN) {
            Self::Health
        } else {
            Self::Other
        }
    }
}

fn sections(active: Vec<Memory>) -> Vec<(Option<Category>, Vec<Memory>)> {
    if active.len() < 5 {
        return vec![(None, active)];
    }
    let mut groups = std::collections::BTreeMap::<Category, Vec<Memory>>::new();
    for m in active {
        let category = match &m.rule {
            Some(assistant::MemoryRule::ExcludeSpending { .. }) => Category::Finance,
            Some(_) => Category::Preference,
            None if m.preference => Category::Preference,
            None => Category::for_text(&m.text),
        };
        groups.entry(category).or_default().push(m);
    }
    let titled = groups.len() > 1;
    groups
        .into_iter()
        .map(|(k, v)| (titled.then_some(k), v))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::Category::{self, *};
    #[test]
    fn categories_use_whole_words_and_prioritize_financial_context() {
        for (text, expected) in [
            ("咖啡预算每月 200 元", Finance),
            ("My coffee BUDGET is $45", Finance),
            ("早上喝无糖咖啡", Health),
            ("I prefer walking", Health),
            ("My parents live in Chengdu", Other),
        ] {
            assert_eq!(Category::for_text(text), expected);
        }
    }
}
