//! Unified confirmation dialogs: centralizes destructive and non-destructive
//! confirmation semantics so copy structure, action roles and cancellation stay
//! consistent across the app.

use nsh_base::alert_dialog;
use nsh_core::prelude::SharedString;

/// Presents a destructive confirmation dialog and resolves `true` only when
/// the owner explicitly picks the destructive action.
pub async fn destructive(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    cancel: impl Into<SharedString>,
    action: impl Into<SharedString>,
) -> bool {
    alert_dialog()
        .title(title)
        .description(description)
        .cancel("cancel", cancel)
        .destructive("confirm", action)
        .show()
        .await
        .is_ok_and(|answer| answer.action.as_deref() == Some("confirm"))
}
