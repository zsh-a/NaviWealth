//! Confirmed mappings shared by payment capture and statement import.
use super::kit;
use crate::{
    features::{
        finance::{
            ledger,
            ui::{
                account_purpose::daily_accounts,
                transactions::{category_label, selected_account_label},
            },
        },
        import::statement_import,
    },
    i18n::{catalog::copy, s, statement_import::provider_name},
    shell::nav::{self, Route},
    ui::{
        Btn, Icon, Type, Typo, color, compact, confirm, field::search_field, icon, surface,
        toast::show_toast,
    },
};
use navi_finance::{account::Account, import::Rules};
use nsh_core::{element::NavPage, prelude::*};

pub(super) fn title(merchants: bool) -> &'static str {
    if merchants {
        copy("Merchant categories", "商户分类")
    } else {
        copy("Payment methods", "付款方式映射")
    }
}
fn label(provider: Option<&str>, name: &str) -> String {
    match provider {
        None => name.into(),
        Some(key) => format!("{} · {name}", provider_name(key)),
    }
}
fn value(account: &Account) -> String {
    if account.is_cash() {
        selected_account_label(account)
    } else {
        category_label(account)
    }
}
fn counts(rules: &Rules, merchants: bool) -> usize {
    if merchants {
        rules.payees.len()
    } else {
        rules.methods.values().map(|m| m.len()).sum()
    }
}
pub(super) fn group() -> impl IntoElement {
    let rules = computed(|| {
        nav::open();
        ledger::mapping_rules().ok()
    });
    let row = move |merchants| {
        kit::entry_list_row(
            if merchants {
                Icon::Receipt
            } else {
                Icon::Wallet
            },
            move || title(merchants),
            move || {
                rules.with(|r| {
                    r.as_ref()
                        .map_or_else(|| "—".into(), |rules| counts(rules, merchants).to_string())
                })
            },
            color::muted,
            move || nav::push(Route::PaymentRules { merchants }),
        )
    };
    kit::section(
        || copy("Recording rules", "记账规则"),
        view()
            .child(row(false))
            .child(kit::row_divider())
            .child(row(true)),
    )
}

#[derive(Clone, PartialEq)]
struct Binding {
    provider: Option<String>,
    name: String,
    title: String,
    value: String,
    search: String,
}
impl Binding {
    fn new(provider: Option<String>, name: String, target: Account) -> Self {
        let title = label(provider.as_deref(), &name);
        let value = value(&target);
        let search = format!("{title} {value}").to_lowercase();
        Self {
            provider,
            name,
            title,
            value,
            search,
        }
    }

    fn row(&self) -> impl IntoElement + use<> {
        let Self {
            provider,
            name,
            title,
            value,
            ..
        } = self;
        let (provider, name, title, value) =
            (provider.clone(), name.clone(), title.clone(), value.clone());
        compact::row(move || {
            dismiss_keyboard();
            nav::push(Route::PaymentRule {
                provider: provider.clone(),
                name: name.clone(),
            });
        })
        .child(compact::title_status(
            move || title.clone(),
            move || value.clone(),
            color::muted,
        ))
        .child(icon(Icon::ChevronRight, 15., color::faint()))
    }
}

fn bindings(merchants: bool) -> Option<Vec<Binding>> {
    let data = ledger::mapping_rules().ok()?;
    let mut entries = Vec::with_capacity(counts(&data, merchants));
    if merchants {
        for (name, target) in data.payees {
            entries.push(Binding::new(None, name, target));
        }
    } else {
        for (key, methods) in data.methods {
            for (name, target) in methods {
                entries.push(Binding::new(Some(key.clone()), name, target));
            }
        }
    }
    Some(entries)
}

pub(crate) fn page(merchants: bool) -> NavPage {
    let query = signal(String::new());
    let search = || copy("Search rules", "搜索规则");
    let entries = signal(None);
    effect(move || {
        if matches!(nav::open().last(),Some(Route::PaymentRules{merchants:m}) if *m==merchants) {
            entries.set(bindings(merchants));
        }
    });
    let limit = nsh_core::element::linked_signal(move || {
        query.get();
        30usize
    });
    let results = dynamic(move || {
        entries.with(|data| {
            let Some(data) = data else {
                return text(copy("Could not read rules", "无法读取规则"))
                    .text_color(color::danger())
                    .into_element();
            };
            let q = query.get().trim().to_lowercase();
            let mut matching = data.iter().filter(|entry| entry.search.contains(&q)).peekable();
            if matching.peek().is_none() {
                let hint = if q.is_empty() {
                    copy(
                        "Confirm an account or remember a category during receipt review to add a rule.",
                        "核对凭证时确认付款账户或记住商户分类，即可添加规则。",
                    )
                } else {
                    copy("No matching rules", "没有匹配的规则")
                };
                return text(hint).typo(Type::Body).text_color(color::muted()).into_element();
            }
            let rows = matching.by_ref().take(limit.get()).enumerate().map(|(i, entry)| {
                view().child((i > 0).then(kit::row_divider)).child(entry.row())
            });
            let group = surface::group().children(rows);
            let more = matching.next().map(|_| {
                Btn::tonal()
                    .label(|| copy("Show more", "查看更多").into())
                    .on_press(move || limit.update(|n| *n += 30))
            });
            view().gap_2().child(group).child(more).into_element()
        })
    });
    kit::page(
        move || title(merchants),
        view()
            .gap_3()
            .child(search_field(
                query,
                "rule-search",
                search,
                search(),
                false,
                None::<fn()>,
                move || query.set(String::new()),
            ))
            .child(results),
    )
}

pub(crate) fn editor(provider: Option<String>, name: String) -> NavPage {
    let merchants = provider.is_none();
    let heading = move || title(merchants);
    let old = ledger::mapping_rules()
        .ok()
        .and_then(|rules| match &provider {
            Some(key) => rules.methods.get(key)?.get(&name).cloned(),
            None => rules.payees.get(&name).cloned(),
        });
    let Some(old) = old else {
        return kit::page(heading, text(copy("Rule unavailable", "规则已不可用")));
    };
    let options = if merchants {
        ledger::active_accounts()
            .into_iter()
            .filter(|a| a.kind() == old.kind())
            .map(|a| a.in_currency(old.currency()))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    } else {
        daily_accounts()
    };
    let caption = label(provider.as_deref(), &name);
    let detail = caption.clone();
    let expected = old.clone();
    let save = std::rc::Rc::new(move |new: Option<Account>| {
        if statement_import::has_draft() {
            show_toast(
                copy(
                    "Finish the open import review first.",
                    "请先完成正在核对的账单。",
                ),
                None,
            );
            return;
        }
        match ledger::change_mapping(provider.as_deref(), &name, &expected, new) {
            Ok(true) => nav::pop(),
            Ok(false) => show_toast(
                copy(
                    "Check the latest rules and pending review.",
                    "请检查最新规则和待核对账单。",
                ),
                None,
            ),
            Err(_) => show_toast(copy("Could not save this rule.", "未能保存规则。"), None),
        }
    });
    let remove = save.clone();
    let choices = options.into_iter().map(move |option| {
        let apply = save.clone();
        compact::option(value(&option), option == old, move || {
            apply(Some(option.clone()))
        })
    });
    let delete = Btn::ghost()
        .label(|| copy("Delete rule", "删除规则").into())
        .on_press(move || {
            let remove = remove.clone();
            let detail = detail.clone();
            spawn(async move {
                if confirm::destructive(
                    copy("Delete rule?", "删除规则？"),
                    detail,
                    s().cancel,
                    copy("Delete", "删除"),
                )
                .await
                {
                    remove(None);
                }
            });
        });
    let hint = copy(
        "Applies to future imports and automatic recording. Saved entries stay unchanged.",
        "用于后续导入和自动入账，不修改已有账目。",
    );
    kit::page(
        heading,
        kit::groups()
            .child(text(caption).typo(Type::Title).text_color(color::ink()))
            .child(text(hint).typo(Type::Subhead).text_color(color::muted()))
            .child(surface::group().children(choices))
            .child(delete),
    )
}
