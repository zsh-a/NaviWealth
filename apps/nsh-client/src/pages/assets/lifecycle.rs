use super::*;
use crate::i18n::catalog::copy;
use crate::ui::{field::note, toast::show_toast};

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

/// Exact projection for the paginated extension; an unobserved account
/// stays unknown, unlike a checked zero.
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
