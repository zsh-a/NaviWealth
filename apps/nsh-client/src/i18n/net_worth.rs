//! Shared label for unattributed investment contributions.
use super::Strings;

impl Strings {
    pub fn net_worth_other_investments(&self) -> &'static str {
        if self.zh() {
            "其他投资"
        } else {
            "Other investments"
        }
    }
}
