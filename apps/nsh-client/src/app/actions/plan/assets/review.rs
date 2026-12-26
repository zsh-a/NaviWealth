//! Editable fields, review headings and durable receipt labels.
use super::*;

fn side(k: Kind) -> String {
    crate::features::records::record_labels::holding_kind_label(k, crate::i18n::s()).to_owned()
}

impl Intent {
    pub fn fields(&mut self) -> Vec<(&'static str, String, &mut String)> {
        match self {
            Self::Create { name, .. } | Self::Rename { name, .. } => {
                vec![("name", copy("Holding name", "持仓名称"), name)]
            }
            Self::WriteNote { text, .. } | Self::EditNote { text, .. } => {
                vec![("text", copy("Investment note", "投资笔记"), text)]
            }
            Self::Bind { symbol, .. } => vec![("symbol", copy("Symbol", "证券代码"), symbol)],
            Self::Mark { price, .. } => vec![("price", copy("Manual price", "手动价格"), price)],
            Self::Rate { rate, .. } => {
                vec![("rate", copy("CNY per unit", "每单位折合人民币"), rate)]
            }
            Self::Check { actual, .. } | Self::Opening { actual, .. } => vec![(
                "actual",
                copy("Balance (debt is negative)", "余额（负债填负数）"),
                actual,
            )],
            Self::Add { order: o, .. } | Self::Update { order: o, .. } => {
                let mut fields = vec![("time", copy("Time", "时间"), &mut o.time)];
                if let Some(v) = &mut o.quantity {
                    fields.push(("quantity", copy("Units", "份额"), v));
                }
                if let Some(v) = &mut o.price {
                    fields.push(("price", copy("Unit price", "单价"), v));
                }
                if let Some(v) = &mut o.amount {
                    fields.push(("amount", copy("Gross dividend", "分红总额"), v));
                }
                if let Some(v) = &mut o.fee {
                    fields.push(("fee", copy("Fee", "手续费"), v));
                }
                fields
            }
            _ => vec![],
        }
    }
    pub fn heading(&self, old: &State) -> String {
        let label = old.label();
        match self {
            Self::Add { order, .. } | Self::Update { order, .. } => format!(
                "{label}\n→ {} · {}{}",
                side(order.side.kind()),
                order.day,
                cash_suffix(order.cash.as_ref())
            ),
            Self::DeleteNote { .. } | Self::Delete { .. } | Self::Retract { .. } => {
                format!("{} · {label}", copy("Remove", "删除"))
            }
            Self::Create { currency, .. } => {
                format!("{} · {currency}", copy("Create holding", "新建持仓"))
            }
            Self::Bind { market, .. } => format!("{label} → {market}"),
            Self::Unbind { .. } => format!("{label} → {}", copy("Unbind", "解除绑定")),
            Self::Watch { follow, .. } => format!(
                "{} · {label}",
                if *follow {
                    copy("Follow", "加入自选")
                } else {
                    copy("Unfollow", "移出自选")
                }
            ),
            _ => label,
        }
    }
}
fn cash_suffix(account: Option<&Account>) -> String {
    account.map(|a| format!(" · {a}")).unwrap_or_default()
}
fn trade_label(t: &Trade) -> String {
    if t.kind.changes_shares() {
        return format!(
            "{} · {} · {}",
            side(t.kind),
            t.at.date(),
            format_units(t.quantity)
        );
    }
    let units = if t.kind == Kind::Dividend {
        money::format(t.amount)
    } else {
        format!("{} × {}", format_units(t.quantity), format_units(t.price))
    };
    format!(
        "{} · {} · {units} · {} {}{}",
        side(t.kind),
        t.at.strftime("%Y-%m-%d %H:%M:%S"),
        copy("Fee", "手续费"),
        money::format(t.fee),
        cash_suffix(t.cash.as_ref())
    )
}
impl State {
    pub fn change_label(&self, next: &Self) -> String {
        match (self, next) {
            (Self::Security { value: None, .. }, _) => {
                format!("{} · {}", copy("Created holding", "创建持仓"), next.label())
            }
            (
                Self::Journal { text: None, .. }
                | Self::Trade { value: None, .. }
                | Self::Price { value: None, .. }
                | Self::Rate { value: None, .. },
                _,
            ) => next.label(),
            (
                _,
                Self::Journal { text: None, .. }
                | Self::Trade { value: None, .. }
                | Self::Price { value: None, .. },
            ) => format!("{} · {}", copy("Removed", "已删除"), self.label()),
            (Self::Watch { .. }, Self::Watch { .. }) => next.label(),
            (
                Self::Balance { .. },
                Self::Balance {
                    actual: Some(actual),
                    ..
                },
            ) => format!("{} → {}", self.label(), money::format(*actual)),
            _ => format!("{} → {}", self.label(), next.label()),
        }
    }
    pub fn label(&self) -> String {
        let none = || copy("Not set", "未设置");
        match self {
            Self::Journal {
                security,
                day,
                price,
                text,
                ..
            } => format!(
                "{} · {day}{} · {}",
                security.name,
                price
                    .map(|p| format!(" · {} {}", security.currency(), format_units(p)))
                    .unwrap_or_default(),
                text.clone().unwrap_or_else(none)
            ),
            Self::Security { value, .. } => value
                .as_ref()
                .map_or_else(none, |s| format!("{} · {}", s.name, s.currency())),
            Self::Trade {
                security: s, value, ..
            } => format!(
                "{} · {} · {}",
                s.name,
                s.currency(),
                value
                    .as_ref()
                    .map_or_else(|| copy("No trade", "无交易"), trade_label)
            ),
            Self::Price {
                security: s,
                day,
                value,
            } => format!(
                "{} · {day} · {} {} · {}",
                s.name,
                copy("Manual", "手动"),
                s.currency(),
                value.map_or_else(none, format_units)
            ),
            Self::Rate {
                currency,
                day,
                value,
            } => format!(
                "{currency}/CNY · {day} · {}",
                value.as_ref().map_or_else(none, |r| format!(
                    "{} ({})",
                    format_units(r.rate),
                    r.source
                ))
            ),
            Self::Listing {
                security,
                binding,
                marks,
            } => format!(
                "{} · {}{}",
                security.name,
                binding
                    .as_ref()
                    .map_or_else(none, |b| format!("{} {}", b.market, b.symbol)),
                if marks.is_empty() {
                    String::new()
                } else {
                    format!(
                        "\n{} {}",
                        copy("Provider prices to archive:", "将归档的行情价格："),
                        marks.len()
                    )
                }
            ),
            Self::Watch { security, follow } => format!(
                "{} · {}",
                security.name,
                if *follow {
                    copy("Following", "已自选")
                } else {
                    copy("Not followed", "未自选")
                }
            ),
            Self::Balance {
                account,
                day,
                book,
                actual,
                opening,
                ..
            } => format!(
                "{} · {account} · {day} · {}",
                if *opening {
                    copy("Opening", "期初余额")
                } else {
                    copy("Balance", "余额")
                },
                money::format(actual.unwrap_or(*book))
            ),
        }
    }
}
