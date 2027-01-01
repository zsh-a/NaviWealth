use nsh_core::prelude::{dismiss_keyboard, signal};

pub(crate) mod account_purpose;
pub(crate) mod assets;
pub(crate) mod currency;
pub(crate) mod holdings;
pub(crate) mod investments;
pub(crate) mod prices_and_rates;
pub(crate) mod security_picker;
pub(crate) mod transactions;

fn guarded(
    dirty: impl Fn() -> bool + Copy + 'static,
    close: impl Fn() + Copy + 'static,
) -> impl Fn() + Copy {
    let asking = signal(false);
    move || {
        dismiss_keyboard();
        if !dirty() {
            close();
            return;
        }
        crate::ui::feedback::confirm_discard(asking, close);
    }
}
