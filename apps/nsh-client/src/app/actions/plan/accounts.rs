//! Archive reviews include the mappings and pending import decisions at risk.
use super::*;
use navi_finance::import::store;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    pub account: Account,
    pub archived: bool,
    methods: Vec<(String, String)>,
    draft: Option<store::ArchiveImpact>,
}

impl Archive {
    pub fn read(c: &rusqlite::Connection, account: &Account) -> Result<Self, String> {
        if !account.is_cash()
            || !repository::accounts(c)
                .map_err(|_| "account_missing")?
                .contains(account)
        {
            return Err("account_missing".into());
        }
        let archived = repository::archived_accounts(c)
            .map_err(|_| "account_missing")?
            .contains(account);
        let methods = repository::rules(c)
            .map_err(|_| "mapping_unavailable")?
            .methods_for_account(account);
        let draft = store::active(c)
            .map_err(|_| "import_unavailable")?
            .and_then(|d| d.archive_impact(account));
        Ok(Self {
            account: account.clone(),
            archived,
            methods,
            draft,
        })
    }
    pub fn clears_rules(&self) -> bool {
        !self.methods.is_empty() || self.draft.is_some()
    }
    pub fn target(&self, archived: bool) -> Self {
        Self {
            account: self.account.clone(),
            archived,
            methods: vec![],
            draft: None,
        }
    }
    pub fn label(&self, archive: bool) -> String {
        let verb = if archive {
            copy("Archive account", "归档账户")
        } else {
            copy("Restore account", "恢复账户")
        };
        let mut lines = vec![format!("{verb} · {}", self.account)];
        if archive {
            for (provider, method) in &self.methods {
                lines.push(format!(
                    "{} · {provider} · {method}",
                    copy("Forget payment method", "移除付款方式映射")
                ));
            }
            if let Some(d) = &self.draft {
                lines.push(format!(
                    "{} · {} / {} / {}",
                    copy(
                        "Import review: cleared methods / corrections / deselections",
                        "待核对账单：清除映射 / 清除修正 / 取消勾选"
                    ),
                    d.methods.len(),
                    d.corrections.len(),
                    d.deselected.len()
                ));
            }
        }
        lines.join("\n")
    }
}
