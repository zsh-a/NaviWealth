//! Existing-holding classification, catalog matching, and inline conflict recovery.
//!
//! Keeps holding lookup state pure and testable while giving both the search
//! panel and trade form a single source of truth for open, closed, and saved
//! (zero-trade) securities.
use super::*;
use crate::{
    i18n::catalog::{copy, is_zh},
    pages::rows::PRESS_BLEED,
    ui::{Size, radius, surface::HAIRLINE},
};
use navi_finance::{
    catalog::{Entry, SecurityBinding},
    holdings::{Book, Security},
};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldingState {
    Open { quantity: i64 },
    Closed { closed_at: jiff::civil::DateTime },
    Saved,
}

impl HoldingState {
    pub fn has_trades(self) -> bool {
        !matches!(self, Self::Saved)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Open { .. } => copy("Holding", "持有中"),
            Self::Closed { .. } => copy("Closed", "已清仓"),
            Self::Saved => copy("Saved", "已保存"),
        }
    }

    fn sort_rank(self) -> u8 {
        match self {
            Self::Open { .. } => 0,
            Self::Closed { .. } => 1,
            Self::Saved => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingHolding {
    pub security: Security,
    pub binding: Option<SecurityBinding>,
    pub state: HoldingState,
}

impl ExistingHolding {
    pub fn symbol(&self) -> Option<&str> {
        self.binding.as_ref().map(|b| b.symbol.as_str())
    }

    pub fn matches_entry(&self, entry: &Entry) -> bool {
        self.binding.as_ref().is_some_and(|b| {
            b.market == entry.market
                && b.currency == entry.currency
                && b.symbol.eq_ignore_ascii_case(&entry.symbol)
        })
    }

    pub fn subtitle(&self, today: jiff::civil::Date) -> String {
        let mut parts = Vec::with_capacity(3);
        if let Some(symbol) = self.symbol() {
            parts.push(symbol.to_owned());
        }
        match self.state {
            HoldingState::Open { quantity } => {
                let qty = holdings::format_units(quantity);
                parts.push(if is_zh() {
                    format!("持有 {qty}")
                } else {
                    format!("{qty} held")
                });
            }
            HoldingState::Closed { closed_at } => {
                let date = s().axis_date(
                    Day(closed_at.date()),
                    closed_at.date().year() != today.year(),
                );
                parts.push(if is_zh() {
                    format!("{date} 清仓")
                } else {
                    format!("Closed {date}")
                });
            }
            HoldingState::Saved => {}
        }
        parts.push(self.security.currency().code().to_owned());
        parts.join(" · ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogMatch {
    /// Exact same catalog listing is already owned (open, closed, or saved).
    Existing(ExistingHolding),
    /// Different listing whose catalog display name collides with an existing
    /// security (e.g. `GOOG` / `GOOGL`, or a renamed holding). Carries a
    /// conflict-free suggested name (such as `Alphabet Inc. (GOOGL)`).
    NameCollision {
        suggested_name: String,
        existing: ExistingHolding,
    },
    /// Brand-new listing with a validated, conflict-free display name.
    Fresh(String),
}

pub fn classify_holdings(
    book: &Book,
    bindings: &[SecurityBinding],
    today: jiff::civil::Date,
) -> Vec<ExistingHolding> {
    let traded: HashSet<&str> = book.trades.iter().map(|t| t.security.as_str()).collect();
    book.securities
        .iter()
        .map(|sec| {
            let binding = bindings.iter().find(|b| b.security == sec.id).cloned();
            let state = if !traded.contains(sec.id.as_str()) {
                HoldingState::Saved
            } else {
                match holdings::replay(sec, &book.trades, today) {
                    Ok((pos, _)) if pos.quantity > 0 => HoldingState::Open {
                        quantity: pos.quantity,
                    },
                    Ok((pos, _)) => match pos.closed_at {
                        Some(closed_at) => HoldingState::Closed { closed_at },
                        None => HoldingState::Saved,
                    },
                    Err(_) => HoldingState::Saved,
                }
            };
            ExistingHolding {
                security: sec.clone(),
                binding,
                state,
            }
        })
        .collect()
}

pub fn current_holdings() -> Vec<ExistingHolding> {
    let book = finance::holdings_snapshot();
    let bindings = catalog::bindings();
    classify_holdings(&book, &bindings, clock::today().0)
}

/// Returns local holdings matching `query`.
///
/// With an empty query, only zero-trade saved securities appear so the picker
/// stays calm while keeping deleted-trade shells easy to resume. Once the user
/// searches, open, closed, and saved holdings all surface so a prior holding is
/// never hidden behind a catalog duplicate error.
pub fn matching_holdings(all: &[ExistingHolding], query: &str) -> Vec<ExistingHolding> {
    let q = query.trim().to_lowercase();
    let mut matches: Vec<ExistingHolding> = if q.is_empty() {
        all.iter()
            .filter(|h| matches!(h.state, HoldingState::Saved))
            .cloned()
            .collect()
    } else {
        all.iter()
            .filter(|h| {
                h.security.name.to_lowercase().contains(&q)
                    || h.symbol().is_some_and(|s| s.to_lowercase().contains(&q))
                    || h.security.currency().code().to_lowercase() == q
            })
            .cloned()
            .collect()
    };
    matches.sort_by(|a, b| {
        let exact = |h: &ExistingHolding| {
            !q.is_empty()
                && (h.symbol().is_some_and(|s| s.to_lowercase() == q)
                    || Security::name_key(&h.security.name) == q)
        };
        exact(b)
            .cmp(&exact(a))
            .then(a.state.sort_rank().cmp(&b.state.sort_rank()))
            .then(
                a.security
                    .name
                    .to_lowercase()
                    .cmp(&b.security.name.to_lowercase()),
            )
    });
    matches
}

pub fn match_catalog_entry(
    entry: &Entry,
    all: &[ExistingHolding],
    securities: &[Security],
) -> CatalogMatch {
    if let Some(held) = all.iter().find(|h| h.matches_entry(entry)) {
        return CatalogMatch::Existing(held.clone());
    }
    let key = Security::name_key(entry.name());
    if let Some(existing) = all
        .iter()
        .find(|h| Security::name_key(&h.security.name) == key)
    {
        return CatalogMatch::NameCollision {
            suggested_name: holdings::suggested_name(entry.name(), &entry.symbol, securities),
            existing: existing.clone(),
        };
    }
    CatalogMatch::Fresh(holdings::suggested_name(
        entry.name(),
        &entry.symbol,
        securities,
    ))
}

pub fn find_name_conflict<'a>(
    name: &str,
    all: &'a [ExistingHolding],
    exclude_id: Option<&str>,
) -> Option<&'a ExistingHolding> {
    let key = Security::name_key(name);
    if key.is_empty() {
        return None;
    }
    all.iter().find(|h| {
        exclude_id.is_none_or(|id| h.security.id != id)
            && Security::name_key(&h.security.name) == key
    })
}

/// Compact tonal status pill following the Instrument monochrome + cobalt vocabulary.
pub fn status_pill(state: HoldingState) -> AnyElement {
    let pill = view()
        .flex_shrink_0()
        .px_2()
        .py(px(2.0))
        .rounded(px(crate::ui::radius::BADGE))
        .border_curve(BorderCurve::Continuous);
    match state {
        HoldingState::Open { .. } => pill
            .bg(color::ACCENT_SOFT)
            .child(
                text(state.label())
                    .typo(Type::Caption)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::ACCENT_INK),
            )
            .into_element(),
        HoldingState::Closed { .. } => pill
            .bg(color::SURFACE_2)
            .border(px(HAIRLINE))
            .border_color(color::LINE)
            .child(
                text(state.label())
                    .typo(Type::Caption)
                    .text_color(color::MUTED),
            )
            .into_element(),
        HoldingState::Saved => pill
            .bg(color::SURFACE_2)
            .border(px(HAIRLINE))
            .border_color(color::LINE)
            .child(
                text(state.label())
                    .typo(Type::Caption)
                    .text_color(color::BODY),
            )
            .into_element(),
    }
}

/// Local holdings group rendered above catalog listings in the security picker.
pub fn existing_holding_rows(
    matches: Vec<ExistingHolding>,
    query_empty: bool,
    visit: impl Fn(ExistingHolding) + Copy + 'static,
) -> AnyElement {
    if matches.is_empty() {
        return view().into_element();
    }
    let today = clock::today().0;
    let only_saved = query_empty
        && matches
            .iter()
            .all(|h| matches!(h.state, HoldingState::Saved));
    let last_index = matches.len().saturating_sub(1);
    view()
        .pb_2()
        .child(super::super::assets::asset_group_title(move || {
            if only_saved {
                copy("Saved securities", "已保存的证券")
            } else {
                copy("Your holdings", "已有持仓")
            }
        }))
        .children(matches.into_iter().enumerate().map(|(index, item)| {
            let subtitle = item.subtitle(today);
            let title = item.security.name.clone();
            let state = item.state;
            let spoken = format!("{title}, {subtitle}, {}", state.label());
            let target = item.clone();
            view()
                .child(
                    row_button(move || visit(target.clone()))
                        .accessibility_label(move || Some(spoken.clone().into()))
                        .mx(px(-PRESS_BLEED))
                        .px(px(PRESS_BLEED))
                        .rounded(px(radius::FIELD))
                        .min_h(px(56.0))
                        .py_2()
                        .gap_3()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(2.0))
                                .child(text(title).typo(Type::Headline).text_color(color::INK))
                                .child(
                                    text(subtitle)
                                        .typo(Type::Caption)
                                        .tabular_nums()
                                        .text_color(color::MUTED),
                                ),
                        )
                        .child(status_pill(state))
                        .child(crate::ui::icon(Icon::ChevronRight, 15.0, color::FAINT)),
                )
                .child((index < last_index).then(|| hairline(0.0)))
        }))
        .into_element()
}

/// Inline recovery banner when a manual or edited name collides with an existing holding.
pub fn conflict_callout(
    conflict: ExistingHolding,
    on_continue: impl Fn(ExistingHolding) + Copy + 'static,
    on_open: impl Fn(String) + Copy + 'static,
) -> AnyElement {
    let title = if is_zh() {
        format!(
            "已有同名持仓「{}」（{}）",
            conflict.security.name,
            conflict.state.label()
        )
    } else {
        format!(
            "“{}” already exists ({})",
            conflict.security.name,
            conflict.state.label()
        )
    };
    let hint = copy(
        "Continue recording a trade on it, open its details, or use a distinct name.",
        "可直接记入该持仓、打开查看，或改用其他名称。",
    );
    let for_continue = conflict.clone();
    let open_id = conflict.security.id;
    view()
        .bg(color::CAUTION_SOFT)
        .rounded(px(radius::WELL))
        .border_curve(BorderCurve::Continuous)
        .px(px(14.0))
        .py_3()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_start()
                .gap_2()
                .child(view().pt(px(2.0)).flex_shrink_0().child(crate::ui::icon(
                    Icon::Alert,
                    16.0,
                    color::CAUTION,
                )))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(
                            text(title)
                                .typo(Type::Subhead)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::INK),
                        )
                        .child(text(hint).typo(Type::Caption).text_color(color::BODY)),
                ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Btn::secondary()
                        .size(Size::Small)
                        .label(|| copy("Record into it", "直接记入").into())
                        .on_press(move || on_continue(for_continue.clone())),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Open holding", "查看持仓").into())
                        .on_press(move || on_open(open_id.clone())),
                ),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::{
        currency::Currency,
        holdings::{Kind, Trade},
    };

    fn day(y: i16, m: i8, d: i8) -> jiff::civil::Date {
        jiff::civil::date(y, m, d)
    }

    fn entry(symbol: &str, english: &str) -> Entry {
        Entry {
            symbol: symbol.into(),
            market: "us_stock".into(),
            kind: "etf".into(),
            currency: "USD".into(),
            chinese: String::new(),
            english: english.into(),
            pinyin: String::new(),
            initials: String::new(),
            aliases: String::new(),
        }
    }

    #[test]
    fn classifies_open_closed_and_saved_holdings_and_matches_catalog_cleanly() {
        let qqq = Security::new_in("s-qqq", "Invesco QQQ Trust, Series 1", Currency::USD).unwrap();
        let qld = Security::new_in("s-qld", "ProShares Ultra QQQ", Currency::USD).unwrap();
        let draft = Security::new_in("s-tqqq", "ProShares UltraPro QQQ", Currency::USD).unwrap();
        let goog = Security::new_in("s-goog", "Alphabet Inc.", Currency::USD).unwrap();

        let book = Book {
            securities: vec![qqq.clone(), qld.clone(), draft.clone(), goog.clone()],
            trades: vec![
                Trade {
                    id: "t1".into(),
                    security: qqq.id.clone(),
                    at: day(2026, 10, 1).at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 10 * holdings::SCALE,
                    price: 500 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
                Trade {
                    id: "t2".into(),
                    security: qld.id.clone(),
                    at: day(2026, 10, 1).at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 5 * holdings::SCALE,
                    price: 100 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
                Trade {
                    id: "t3".into(),
                    security: qld.id.clone(),
                    at: day(2026, 10, 10).at(10, 0, 0, 0),
                    kind: Kind::Sell,
                    quantity: 5 * holdings::SCALE,
                    price: 110 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: Some(navi_finance::account::Account::parse("资产/USD:Broker").unwrap()),
                },
                Trade {
                    id: "t4".into(),
                    security: goog.id.clone(),
                    at: day(2026, 10, 2).at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 2 * holdings::SCALE,
                    price: 180 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
            ],
            quotes: vec![],
        };
        let bindings = vec![
            SecurityBinding {
                security: qqq.id.clone(),
                market: "us_stock".into(),
                symbol: "QQQ".into(),
                currency: "USD".into(),
            },
            SecurityBinding {
                security: qld.id.clone(),
                market: "us_stock".into(),
                symbol: "QLD".into(),
                currency: "USD".into(),
            },
            SecurityBinding {
                security: goog.id.clone(),
                market: "us_stock".into(),
                symbol: "GOOG".into(),
                currency: "USD".into(),
            },
        ];

        let all = classify_holdings(&book, &bindings, day(2026, 11, 1));
        assert_eq!(all.len(), 4);
        assert!(matches!(all[0].state, HoldingState::Open { .. }));
        assert!(matches!(all[1].state, HoldingState::Closed { .. }));
        assert_eq!(all[2].state, HoldingState::Saved);

        // Empty query keeps the picker quiet: only zero-trade saved securities show up.
        let idle = matching_holdings(&all, "");
        assert_eq!(idle.len(), 1);
        assert_eq!(idle[0].security.id, draft.id);

        // Searching "qld" finds the closed QLD holding immediately.
        let found_qld = matching_holdings(&all, "qld");
        assert_eq!(found_qld.len(), 1);
        assert_eq!(found_qld[0].security.id, qld.id);

        // Catalog match for QLD identifies the closed holding instead of creating a duplicate.
        let qld_entry = entry("QLD", "ProShares Ultra QQQ");
        assert!(matches!(
            match_catalog_entry(&qld_entry, &all, &book.securities),
            CatalogMatch::Existing(ref h) if h.security.id == qld.id
        ));

        // Distinct ticker sharing the same catalog name (GOOGL vs GOOG) disambiguates cleanly.
        let googl_entry = entry("GOOGL", "Alphabet Inc.");
        assert!(matches!(
            match_catalog_entry(&googl_entry, &all, &book.securities),
            CatalogMatch::NameCollision { ref suggested_name, .. } if suggested_name == "Alphabet Inc. (GOOGL)"
        ));

        // Long catalog names (>40 chars like QLDY) trim cleanly to a valid security name.
        let qldy_entry = entry("QLDY", "Defiance Nasdaq 100 LightningSpread Income ETF");
        match match_catalog_entry(&qldy_entry, &all, &book.securities) {
            CatalogMatch::Fresh(name) => {
                assert!(name.chars().count() <= Security::MAX_NAME);
                assert!(Security::new_in("s-qldy", &name, Currency::USD).is_ok());
            }
            other => panic!("expected Fresh, got {other:?}"),
        }
    }
}
