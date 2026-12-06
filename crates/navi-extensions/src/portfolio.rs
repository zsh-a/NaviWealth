//! Bounded, typed portfolio query results. Financial calculation remains in
//! the native domain: these checks establish the wire shape and provenance.

use std::collections::BTreeSet;

use jiff::{Span, civil::Date};
use serde::{Deserialize, Deserializer, Serialize};

use crate::io::civil;

/// Requests one bounded page; an offset past the current total returns no items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageRequest {
    pub offset: u32,
    pub limit: u8,
}

impl PageRequest {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=16).contains(&self.limit) {
            return Err("page limit must be 1–16".into());
        }
        Ok(())
    }
}

/// A page echoes the requested offset and limit and discloses the full count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page<T> {
    pub offset: u32,
    pub limit: u8,
    pub total: u32,
    pub items: Vec<T>,
}

impl<T> Page<T> {
    pub fn request(&self) -> PageRequest {
        PageRequest {
            offset: self.offset,
            limit: self.limit,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        self.request().check()?;
        let expected = self
            .total
            .saturating_sub(self.offset)
            .min(u32::from(self.limit));
        if self.items.len() != expected as usize {
            return Err("page item count does not match offset, limit and total".into());
        }
        Ok(())
    }
}

/// Current native-currency cash/liability account. Unknown observation values
/// and provenance are explicit nulls; zero is a known balance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioAccount {
    pub id: String,
    pub name: String,
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub balance_minor: Option<String>,
    pub kind: String,
    pub archived: bool,
    #[serde(deserialize_with = "required_nullable")]
    pub checked_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_source: Option<String>,
}

/// Current native-currency position. Its value is either the dated quote
/// valuation or the explicitly identified cost fallback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioHolding {
    pub id: String,
    pub name: String,
    pub currency: String,
    pub quantity_scaled: String,
    pub cost_minor: String,
    pub value_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub quote_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub price_scaled: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub quote_source: Option<String>,
    pub basis: String,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub fx_source: Option<String>,
}

/// Today's aggregate CNY valuation and independent, paginated native rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioResult {
    pub day: String,
    pub currency: String,
    pub net_minor: String,
    pub assets_minor: String,
    pub debt_minor: String,
    pub missing_currencies: Vec<String>,
    pub accounts: Page<PortfolioAccount>,
    pub holdings: Page<PortfolioHolding>,
    pub archived_account_count: u32,
    pub closed_holding_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioHistoryPoint {
    pub day: String,
    #[serde(deserialize_with = "required_nullable")]
    pub net_minor: Option<String>,
    pub missing_currencies: Vec<String>,
    pub status: String,
}

/// Estimated CNY daily valuations. Unavailable dates remain explicit gaps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortfolioHistoryResult {
    pub from: String,
    pub to: String,
    pub currency: String,
    pub basis: String,
    pub points: Vec<PortfolioHistoryPoint>,
}

// A nullable value is required on the wire: not sending a property is not
// a valid substitute for explicitly identifying an unavailable observation.
fn required_nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

fn integer(value: &str) -> bool {
    value.parse::<i64>().is_ok_and(|n| n.to_string() == value)
}

fn currency(value: &str) -> bool {
    matches!(value, "CNY" | "HKD" | "USD")
}

fn missing_currencies(values: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    values
        .iter()
        .all(|value| matches!(value.as_str(), "HKD" | "USD") && seen.insert(value))
}

pub(crate) fn valid_portfolio_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn label(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn provenance_day(value: Option<&str>, day: Date) -> bool {
    value.is_none_or(|value| civil(value).is_some_and(|date| date <= day))
}

fn provenance_source(value: Option<&str>) -> bool {
    value.is_none_or(|value| label(value, 160))
}

fn identity(id: &str, name: &str, currency_code: &str) -> bool {
    valid_portfolio_id(id) && label(name, 80) && currency(currency_code)
}

impl PortfolioAccount {
    fn check(&self, day: Date) -> Result<(), String> {
        if !identity(&self.id, &self.name, &self.currency)
            || !self.balance_minor.as_deref().is_none_or(integer)
            || !matches!(self.kind.as_str(), "asset" | "liability")
            || !provenance_day(self.checked_day.as_deref(), day)
            || !provenance_day(self.fx_day.as_deref(), day)
            || !provenance_source(self.fx_source.as_deref())
        {
            return Err("invalid portfolio account".into());
        }
        Ok(())
    }
}

impl PortfolioHolding {
    fn check(&self, day: Date) -> Result<(), String> {
        if !identity(&self.id, &self.name, &self.currency)
            || !integer(&self.quantity_scaled)
            || !integer(&self.cost_minor)
            || !integer(&self.value_minor)
            || !self.price_scaled.as_deref().is_none_or(integer)
            || !matches!(self.basis.as_str(), "quote" | "cost")
            || !provenance_day(self.quote_day.as_deref(), day)
            || !provenance_day(self.fx_day.as_deref(), day)
            || !provenance_source(self.quote_source.as_deref())
            || !provenance_source(self.fx_source.as_deref())
        {
            return Err("invalid portfolio holding".into());
        }
        if self.basis == "quote" && (self.quote_day.is_none() || self.price_scaled.is_none()) {
            return Err("quote-based portfolio holding requires quote date and price".into());
        }
        Ok(())
    }
}

impl PortfolioResult {
    /// Checks the current-date typed response without recomputing domain totals.
    pub fn check(&self, today: &str) -> Result<(), String> {
        let day = civil(&self.day)
            .filter(|_| self.day == today)
            .ok_or("portfolio response must be for the current day")?;
        if self.currency != "CNY"
            || !integer(&self.net_minor)
            || !integer(&self.assets_minor)
            || !integer(&self.debt_minor)
            || !missing_currencies(&self.missing_currencies)
        {
            return Err("invalid portfolio totals or currency".into());
        }
        self.accounts.check()?;
        self.holdings.check()?;
        let mut account_ids = BTreeSet::new();
        for account in &self.accounts.items {
            account.check(day)?;
            if !account_ids.insert(&account.id) {
                return Err("duplicate portfolio account identity".into());
            }
        }
        let mut holding_ids = BTreeSet::new();
        for holding in &self.holdings.items {
            holding.check(day)?;
            if !holding_ids.insert(&holding.id) {
                return Err("duplicate portfolio holding identity".into());
            }
        }
        Ok(())
    }
}

impl PortfolioHistoryResult {
    /// Checks dates, observation states and exact optional amounts. The
    /// invocation additionally checks the extension's authorized interval.
    pub fn check(&self) -> Result<(), String> {
        let (first, last) = civil(&self.from)
            .zip(civil(&self.to))
            .ok_or("invalid portfolio history interval")?;
        if self.currency != "CNY"
            || self.basis != "estimated"
            || !(1..=90).contains(&self.points.len())
            || first > last
        {
            return Err("invalid portfolio history result".into());
        }
        let mut expected = first;
        for (index, point) in self.points.iter().enumerate() {
            if point.day != expected.to_string() || !missing_currencies(&point.missing_currencies) {
                return Err("portfolio history dates or missing currencies do not match".into());
            }
            let status_ok = match point.status.as_str() {
                "complete" => {
                    point.net_minor.as_deref().is_some_and(integer)
                        && point.missing_currencies.is_empty()
                }
                "missing-fx" => point.net_minor.is_none() && !point.missing_currencies.is_empty(),
                "unavailable" => point.net_minor.is_none() && point.missing_currencies.is_empty(),
                _ => false,
            };
            if !status_ok {
                return Err("portfolio history observation status does not match its value".into());
            }
            if index + 1 < self.points.len() {
                expected = expected
                    .checked_add(Span::new().days(1))
                    .map_err(|_| "invalid portfolio history point date")?;
            }
        }
        if expected != last {
            return Err("portfolio history must contain each day of its interval".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn example() -> Value {
        json!({
            "day":"2026-12-06","currency":"CNY",
            "net_minor":"-9007199254740993","assets_minor":"1000","debt_minor":"9007199254741993",
            "missing_currencies":["HKD"],"archived_account_count":3,"closed_holding_count":1,
            "accounts":{"offset":4,"limit":2,"total":5,"items":[{
                "id":"资产:银行卡","name":"银行卡","currency":"CNY","balance_minor":null,
                "kind":"asset","archived":false,"checked_day":null,"fx_day":"2026-12-06","fx_source":"base"
            }]},
            "holdings":{"offset":0,"limit":1,"total":9,"items":[{
                "id":"stock","name":"Stock","currency":"USD","quantity_scaled":"123000000",
                "cost_minor":"13900","value_minor":"14900","quote_day":"2026-12-05","price_scaled":"120000",
                "quote_source":null,"basis":"quote","fx_day":"2026-12-05","fx_source":"provider"
            }]}
        })
    }

    #[test]
    fn page_echoes_request_and_has_exact_remaining_count() {
        let page = Page {
            offset: 4,
            limit: 4,
            total: 6,
            items: vec![(), ()],
        };
        assert_eq!(
            page.request(),
            PageRequest {
                offset: 4,
                limit: 4
            }
        );
        assert!(page.check().is_ok());
        assert!(
            Page {
                items: vec![()],
                ..page.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Page {
                items: vec![(), (), ()],
                ..page.clone()
            }
            .check()
            .is_err()
        );
        assert!(
            Page {
                offset: u32::MAX,
                limit: 16,
                total: u32::MAX - 1,
                items: Vec::<()>::new()
            }
            .check()
            .is_ok()
        );
        assert!(
            Page {
                limit: 0,
                ..page.clone()
            }
            .check()
            .is_err()
        );
        assert!(Page { limit: 17, ..page }.check().is_err());
    }

    #[test]
    fn portfolio_checks_exact_numbers_native_provenance_and_current_day() {
        let value = example();
        let parse = |value: &Value| serde_json::from_value::<PortfolioResult>(value.clone());
        let result = parse(&value).unwrap();
        assert!(result.check("2026-12-06").is_ok());
        assert!(result.check("2026-12-07").is_err());
        assert!(result.accounts.items[0].balance_minor.is_none());
        assert_eq!(serde_json::to_value(&result).unwrap(), value);
        for invalid in ["00", "+1", "-0", "1.0", "1e2", "9223372036854775808"] {
            let mut changed = value.clone();
            changed["net_minor"] = json!(invalid);
            assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
        }
        for (path, bad) in [
            ("/currency", json!("USD")),
            ("/missing_currencies", json!(["CNY"])),
            ("/missing_currencies", json!(["HKD", "HKD"])),
            ("/holdings/items/0/currency", json!("EUR")),
            ("/holdings/items/0/quote_day", json!("2026-12-07")),
            ("/holdings/items/0/fx_day", json!("2026-12-32")),
            ("/holdings/items/0/quote_day", json!(null)),
            ("/holdings/items/0/price_scaled", json!("1.2")),
            ("/holdings/items/0/basis", json!("last")),
            ("/holdings/items/0/fx_source", json!("")),
            ("/accounts/items/0/checked_day", json!("2026-12-07")),
            ("/accounts/items/0/kind", json!("category")),
            ("/accounts/items/0/id", json!(" trailing ")),
            ("/accounts/items/0/name", json!("line\nbreak")),
            ("/accounts/items/0/balance_minor", json!("1e3")),
        ] {
            let mut changed = value.clone();
            *changed.pointer_mut(path).unwrap() = bad;
            assert!(
                parse(&changed).unwrap().check("2026-12-06").is_err(),
                "{path}"
            );
        }
        let mut changed = value.clone();
        changed["accounts"]["limit"] = json!(3);
        changed["accounts"]["total"] = json!(10);
        assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
        changed["accounts"]["limit"] = json!(2);
        changed["accounts"]["total"] = json!(6);
        let dup = changed["accounts"]["items"][0].clone();
        changed["accounts"]["items"]
            .as_array_mut()
            .unwrap()
            .push(dup);
        assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
        let mut changed = value.clone();
        changed["holdings"]["limit"] = json!(2);
        let dup = changed["holdings"]["items"][0].clone();
        changed["holdings"]["items"]
            .as_array_mut()
            .unwrap()
            .push(dup);
        assert!(parse(&changed).unwrap().check("2026-12-06").is_err());
    }

    #[test]
    fn required_nullable_fields_are_not_optional_wire_properties() {
        let value = example();
        for (path, key) in [
            ("/accounts/items/0", "balance_minor"),
            ("/accounts/items/0", "checked_day"),
            ("/accounts/items/0", "fx_day"),
            ("/accounts/items/0", "fx_source"),
            ("/holdings/items/0", "quote_day"),
            ("/holdings/items/0", "price_scaled"),
            ("/holdings/items/0", "quote_source"),
            ("/holdings/items/0", "fx_day"),
            ("/holdings/items/0", "fx_source"),
        ] {
            let mut changed = value.clone();
            changed
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(
                serde_json::from_value::<PortfolioResult>(changed).is_err(),
                "{path}/{key}"
            );
        }
    }

    #[test]
    fn history_points_use_exact_dates_and_explicit_unavailable_amounts() {
        let value = json!({
            "from":"2026-12-04","to":"2026-12-06","basis":"estimated","currency":"CNY",
            "points":[
                {"day":"2026-12-04","net_minor":"0","missing_currencies":[],"status":"complete"},
                {"day":"2026-12-05","net_minor":null,"missing_currencies":["USD"],"status":"missing-fx"},
                {"day":"2026-12-06","net_minor":null,"missing_currencies":[],"status":"unavailable"}
            ]
        });
        let parse = |value: Value| serde_json::from_value::<PortfolioHistoryResult>(value);
        assert!(parse(value.clone()).unwrap().check().is_ok());
        for (path, bad) in [
            ("/points/0/day", json!("2026-12-05")),
            ("/points/0/net_minor", json!(null)),
            ("/points/1/net_minor", json!("0")),
            ("/points/1/missing_currencies", json!([])),
            ("/points/2/status", json!("complete")),
            ("/points/2/missing_currencies", json!(["USD"])),
            ("/points/2/status", json!("unknown")),
            ("/to", json!("2026-12-07")),
            ("/currency", json!("USD")),
            ("/basis", json!("recorded")),
        ] {
            let mut changed = value.clone();
            *changed.pointer_mut(path).unwrap() = bad;
            assert!(parse(changed).unwrap().check().is_err(), "{path}");
        }
        let mut changed = value.clone();
        changed["points"].as_array_mut().unwrap().remove(1);
        assert!(parse(changed).unwrap().check().is_err());
        let mut changed = value;
        changed["points"][1]
            .as_object_mut()
            .unwrap()
            .remove("net_minor");
        assert!(parse(changed).is_err());
    }
}
