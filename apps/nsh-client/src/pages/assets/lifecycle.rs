use super::*;
use crate::i18n::catalog::copy;
use crate::ui::{field::note, toast::show_toast};

pub(super) fn archived_title() -> &'static str {
    copy("Inactive accounts", "已停用账户")
}

pub(super) fn archived_status() -> &'static str {
    copy("Inactive", "已停用")
}

pub(super) fn account_action(own: Signal<Account>, close: impl Fn() + 'static) -> impl IntoElement {
    let archived = computed(move || finance::archived_accounts().contains(&own.get()));
    let failed = signal(false);
    view()
        .gap_1()
        .child(
            Btn::ghost()
                .label(move || {
                    if archived.get() {
                        copy("Reactivate account", "恢复使用").into()
                    } else {
                        copy("Deactivate account", "停用账户").into()
                    }
                })
                .on_press(move || {
                    let deactivate = !archived.get_untracked();
                    if let Err(error) =
                        finance::set_account_archived(&own.get_untracked(), deactivate)
                    {
                        log::error!("assets: could not change account status: {error}");
                        failed.set(true);
                        return;
                    }
                    failed.set(false);
                    close();
                    show_toast(
                        if deactivate {
                            copy("Account deactivated", "账户已停用")
                        } else {
                            copy("Account reactivated", "账户已恢复")
                        },
                        None,
                    );
                }),
        )
        .child(note(
            move || failed.get().then(|| s().error_transaction_storage.into()),
            || true,
        ))
}

pub fn archived_accounts_page() -> NavPage {
    nav_page()
        .title(archived_title)
        .header_visible(false)
        .status_bar(crate::pages::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(crate::pages::parts::top_bar(
                    || archived_title().into(),
                    nav::pop,
                    None,
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_4()
                            .pb_safe_area_plus(px(24.0))
                            .child(dynamic(archived_list)),
                    ),
                ),
        )
}

/// One exact projection for the native recovery list and the paginated
/// extension. An unobserved account stays unknown, unlike a checked zero.
pub(crate) fn archived_rows() -> Result<Vec<(Account, Option<i64>)>, String> {
    let accounts = finance::archived_accounts();
    let entries = finance::transactions_snapshot();
    let today = clock::today().0;
    let balances = journal::own_balances_checked(entries.iter().filter(|t| t.at.date() <= today))
        .map_err(|_| "account balance exceeds native money range")?;
    let checks = finance::checks_snapshot();
    let checked = current::checked_days(&checks, today);
    accounts
        .iter()
        .map(|account| {
            let balance = balances
                .get(account)
                .copied()
                .or_else(|| checked.contains_key(account).then_some(0));
            let displayed = balance
                .map(|value| {
                    if account.kind() == AccountKind::Liabilities {
                        value
                            .checked_neg()
                            .ok_or("account balance exceeds native money range")
                    } else {
                        Ok(value)
                    }
                })
                .transpose()?;
            Ok((account.clone(), displayed))
        })
        .collect()
}

fn archived_list() -> AnyElement {
    let accounts = match archived_rows() {
        Ok(rows) => rows,
        Err(_) => {
            return text(s().error_transaction_storage)
                .typo(Type::Body)
                .text_color(color::MUTED)
                .into_element();
        }
    };
    if accounts.is_empty() {
        return text(copy("No inactive accounts", "暂无已停用账户"))
            .typo(Type::Body)
            .text_color(color::MUTED)
            .into_element();
    }
    let last_index = accounts.len() - 1;
    view()
        .children(accounts.iter().enumerate().map(|(index, (a, balance))| {
            let value = balance
                .map(|v| crate::ui::currency::format(v, a.currency()))
                .unwrap_or_else(|| "—".into());
            let purpose = crate::ui::account_purpose::description(a, finance::account_purpose(a));
            let glyph = account_icon(a, finance::account_purpose(a));
            let route = a.to_string();
            view()
                .child(asset_row(
                    a.name().to_owned(),
                    value,
                    format!("{purpose} · {}", a.currency()),
                    true,
                    glyph,
                    move || nav::push(Route::Account(route.clone())),
                ))
                .child((index < last_index).then(asset_divider))
        }))
        .into_element()
}
