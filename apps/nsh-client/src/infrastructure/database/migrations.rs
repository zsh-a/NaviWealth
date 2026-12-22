/// Baseline one creates the final tables directly. Append future changes here.
pub(super) const MIGRATIONS: &[&str] = &[
    concat!(
        include_str!("schema/system.sql"),
        include_str!("schema/health.sql"),
        include_str!("../../../../../crates/navi-finance/src/schema.sql"),
        include_str!("../../features/assistant/persistence/schema.sql"),
        include_str!("schema/extensions.sql"),
    ),
    include_str!("schema/preferences.sql"),
    include_str!("../../../../../crates/navi-finance/src/receipt_routes.sql"),
    include_str!("../../../../../crates/navi-finance/src/refunds.sql"),
    include_str!("../../../../../crates/navi-finance/src/compact_drafts.sql"),
    include_str!("../../../../../crates/navi-finance/src/payment_proofs.sql"),
    include_str!("../../../../../crates/navi-finance/src/spending_labels.sql"),
    include_str!("../../../../../crates/navi-finance/src/reconciliation.sql"),
    include_str!("schema/dining.sql"),
    include_str!("schema/assistant_edits.sql"),
    include_str!("../../features/assistant/persistence/workspaces.sql"),
    concat!(
        include_str!("../../../../../crates/navi-finance/src/occurrence.sql"),
        "ALTER TABLE weights ADD COLUMN occurrence TEXT;"
    ),
    include_str!("schema/attachments.sql"),
    include_str!("schema/favorite_attachments.sql"),
    include_str!("schema/meal_coverage.sql"),
    include_str!("schema/investments.sql"),
    include_str!("schema/reminders.sql"),
];
