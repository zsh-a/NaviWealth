use serde::{Deserialize, Serialize};

/// A place in the app an extension may contribute to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Slot {
    /// Cards on Today.
    TodayCards,
    TodaySuggestions,
    ReviewSections,
    AccountDetails,
    HoldingDetails,
    RecordDetails,
    Settings,
    ExtensionPage,
}

impl Slot {
    pub(crate) const fn allows_actions(self) -> bool {
        matches!(
            self,
            Self::TodayCards | Self::ReviewSections | Self::Settings | Self::ExtensionPage
        )
    }
}
