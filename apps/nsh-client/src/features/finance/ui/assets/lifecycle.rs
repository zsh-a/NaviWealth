use super::*;
use crate::{
    i18n::catalog::copy,
    ui::{field::note, toast::show_toast},
};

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
