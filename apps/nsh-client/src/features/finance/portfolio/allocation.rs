//! Exact positive asset allocation for the portfolio host capability.
//! Missing rates and non-positive balances never distort percentage shares.

use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    catalog::SecurityBinding,
    currency::{self, Currency, FxRate},
    holdings::{Position, Security},
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TypeBucket {
    Holdings,
    Bank,
    Wallet,
    Cash,
    Brokerage,
    UnclassifiedCash,
}

impl TypeBucket {
    fn from_purpose(purpose: Option<AccountPurpose>) -> Self {
        match purpose {
            Some(AccountPurpose::Bank) => Self::Bank,
            Some(AccountPurpose::Wallet) => Self::Wallet,
            Some(AccountPurpose::Cash) => Self::Cash,
            Some(AccountPurpose::Brokerage) => Self::Brokerage,
            _ => Self::UnclassifiedCash,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SliceKey {
    Named(String),
    Type(TypeBucket),
    Currency(Currency),
}

impl SliceKey {
    pub(crate) fn id(&self) -> &str {
        match self {
            SliceKey::Named(name) => name,
            SliceKey::Type(TypeBucket::Holdings) => "holdings",
            SliceKey::Type(TypeBucket::Bank) => "bank",
            SliceKey::Type(TypeBucket::Wallet) => "wallet",
            SliceKey::Type(TypeBucket::Cash) => "cash",
            SliceKey::Type(TypeBucket::Brokerage) => "brokerage",
            SliceKey::Type(TypeBucket::UnclassifiedCash) => "unclassified-cash",
            SliceKey::Currency(currency) => currency.code(),
        }
    }
}

/// How many assets share a bucket, and their exact sum.
#[derive(Default)]
struct Bucket {
    members: usize,
    cny: i128,
}

impl Bucket {
    fn add(&mut self, cny: i64) {
        self.members += 1;
        self.cny += i128::from(cny);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AllocationSlice {
    pub key: SliceKey,
    pub cny_amount: i64,
    pub share_tenths: u16,
    pub members: usize,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Allocation {
    pub total_cny: i64,
    pub by_type: Vec<AllocationSlice>,
    pub by_currency: Vec<AllocationSlice>,
    pub by_market: Vec<AllocationSlice>,
    pub by_member: Vec<AllocationSlice>,
    pub excluded_currencies: Vec<Currency>,
    pub negative_asset_accounts: usize,
    pub negative_balances: BTreeMap<Currency, i128>,
    pub debt_cny: i64,
}

impl Allocation {
    /// Positive asset allocation from the exact same current balances and
    /// positions used by the native valuation. Missing rates are explicit;
    /// arithmetic failures never turn into fabricated empty allocations.
    pub(crate) fn from_values<'a>(
        balances: &BTreeMap<Account, i64>,
        positions: &[(Security, Position)],
        rates: &[FxRate],
        purposes: &BTreeMap<Account, AccountPurpose>,
        day: jiff::civil::Date,
        binding: impl Fn(&str) -> Option<&'a SecurityBinding>,
    ) -> Result<Self, String> {
        let mut excluded: Vec<Currency> = Vec::new();
        let mut mark_excluded = |c: Currency| {
            if !excluded.contains(&c) {
                excluded.push(c);
            }
        };

        let mut markets = BTreeMap::<String, Bucket>::new();
        let mut members = Vec::new();
        let mut member = |label: String, market: String, cny: i64| {
            markets.entry(market).or_default().add(cny);
            members.push((
                SliceKey::Named(label),
                Bucket {
                    members: 1,
                    cny: i128::from(cny),
                },
            ));
        };
        let mut type_buckets: BTreeMap<TypeBucket, Bucket> = BTreeMap::new();
        let mut currency_buckets: BTreeMap<Currency, Bucket> = BTreeMap::new();
        let mut negative_asset_accounts = 0usize;
        let mut negative_balances = BTreeMap::new();
        let mut debt_by_currency: BTreeMap<Currency, i128> = BTreeMap::new();

        for (account, &value) in balances {
            if !account.is_cash() {
                continue;
            }
            match account.kind() {
                AccountKind::Assets => {
                    if value < 0 {
                        negative_asset_accounts += 1;
                        // Keep excluded balances in their own currencies. A
                        // missing FX rate does not make a negative account zero.
                        *negative_balances.entry(account.currency()).or_default() +=
                            i128::from(value);
                        continue;
                    }
                    if value == 0 {
                        continue;
                    }
                    let cur = account.currency();
                    let Some(rate) = currency::rate_in(rates, cur, day) else {
                        mark_excluded(cur);
                        continue;
                    };
                    let cny_amount = currency::convert_to_cny(value, rate.rate)
                        .map_err(|error| error.to_string())?;
                    if cny_amount <= 0 {
                        continue;
                    }
                    member(
                        format!("{} · {}", account.name(), cur.code()),
                        "funds".into(),
                        cny_amount,
                    );
                    let purpose = purposes.get(account).copied();
                    type_buckets
                        .entry(TypeBucket::from_purpose(purpose))
                        .or_default()
                        .add(cny_amount);
                    currency_buckets.entry(cur).or_default().add(cny_amount);
                }
                AccountKind::Liabilities if value != 0 => {
                    *debt_by_currency.entry(account.currency()).or_default() -= i128::from(value);
                }
                _ => {}
            }
        }

        for (security, position) in positions {
            if position.quantity <= 0 {
                continue;
            }
            let native = position.value.unwrap_or(position.cost);
            if native <= 0 {
                continue;
            }
            let cur = security.currency();
            let Some(rate) = currency::rate_in(rates, cur, day) else {
                mark_excluded(cur);
                continue;
            };
            let cny_amount =
                currency::convert_to_cny(native, rate.rate).map_err(|error| error.to_string())?;
            if cny_amount <= 0 {
                continue;
            }
            let listing = binding(&security.id);
            let name = listing
                .filter(|b| b.market == "us_stock")
                .map_or(&security.name, |b| &b.symbol);
            member(
                format!("{name} · {}", cur.code()),
                listing.map_or_else(|| "unbound".into(), |b| b.market.clone()),
                cny_amount,
            );
            type_buckets
                .entry(TypeBucket::Holdings)
                .or_default()
                .add(cny_amount);
            currency_buckets.entry(cur).or_default().add(cny_amount);
        }

        let mut debt_cny = 0_i128;
        for (cur, native) in debt_by_currency {
            if native <= 0 {
                continue;
            }
            if let Some(rate) = currency::rate_in(rates, cur, day) {
                let native = i64::try_from(native)
                    .map_err(|_| "allocation debt exceeds native money range")?;
                debt_cny += i128::from(
                    currency::convert_to_cny(native, rate.rate)
                        .map_err(|error| error.to_string())?,
                );
            }
        }
        let build_slices = |map: Vec<(SliceKey, Bucket)>| -> Result<Vec<AllocationSlice>, String> {
            let mut slices = map
                .into_iter()
                .map(|(key, bucket)| {
                    Ok(AllocationSlice {
                        key,
                        cny_amount: i64::try_from(bucket.cny)
                            .map_err(|_| "allocation slice exceeds native money range")?,
                        share_tenths: 0,
                        members: bucket.members,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            slices.sort_by_key(|slice| std::cmp::Reverse(slice.cny_amount));
            Ok(slices)
        };
        let mut by_type = build_slices(
            type_buckets
                .into_iter()
                .map(|(key, bucket)| (SliceKey::Type(key), bucket))
                .collect(),
        )?;
        let mut by_currency = build_slices(
            currency_buckets
                .into_iter()
                .map(|(key, bucket)| (SliceKey::Currency(key), bucket))
                .collect(),
        )?;
        let total = i64::try_from(
            by_type
                .iter()
                .map(|slice| i128::from(slice.cny_amount))
                .sum::<i128>(),
        )
        .map_err(|_| "allocation total exceeds native money range")?;
        let mut by_market = build_slices(
            markets
                .into_iter()
                .map(|(name, b)| (SliceKey::Named(name), b))
                .collect(),
        )?;
        let mut by_member = build_slices(members)?;
        // Keep the largest five names plus a single exact remainder. Rank
        // prefixes keep identically named securities distinct in the legend.
        if by_member.len() > 6 {
            let rest = by_member.split_off(5);
            by_member.push(AllocationSlice {
                key: SliceKey::Named(String::new()),
                cny_amount: rest.iter().map(|s| s.cny_amount).sum(),
                share_tenths: 0,
                members: rest.len(),
            });
        }
        for (index, row) in by_member.iter_mut().enumerate() {
            if let SliceKey::Named(label) = &mut row.key {
                *label = if row.members > 1 {
                    "remainder".into()
                } else {
                    format!("{}:{label}", index + 1)
                };
            }
        }
        assign_shares(&mut by_member, total)?;
        assign_shares(&mut by_market, total)?;
        assign_shares(&mut by_type, total)?;
        assign_shares(&mut by_currency, total)?;
        let total_cny = total;
        excluded.sort_by_key(|c| c.code());

        Ok(Self {
            total_cny,
            by_type,
            by_currency,
            by_member,
            by_market,
            excluded_currencies: excluded,
            negative_asset_accounts,
            negative_balances,
            debt_cny: i64::try_from(debt_cny)
                .map_err(|_| "allocation debt exceeds native money range")?,
        })
    }
}

/// Hamilton/largest-remainder allocation of 1000 tenth-percent units.
/// Stable native slice order breaks equal remainders without floating point.
fn assign_shares(slices: &mut [AllocationSlice], total: i64) -> Result<(), String> {
    let sum = slices
        .iter()
        .map(|slice| i128::from(slice.cny_amount))
        .sum::<i128>();
    if sum != i128::from(total) || total < 0 || slices.iter().any(|slice| slice.cny_amount <= 0) {
        return Err("inconsistent allocation dimension".into());
    }
    if total == 0 {
        return Ok(());
    }
    let mut fractions = Vec::new();
    let mut used = 0_u16;
    for (index, slice) in slices.iter_mut().enumerate() {
        let scaled = i128::from(slice.cny_amount) * 1000;
        slice.share_tenths = (scaled / i128::from(total)) as u16;
        used += slice.share_tenths;
        fractions.push((index, scaled % i128::from(total)));
    }
    fractions.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (index, _) in fractions.into_iter().take(usize::from(1000 - used)) {
        slices[index].share_tenths += 1;
    }
    Ok(())
}

#[test]
fn excluded_balances_keep_their_currency_without_diluting_positive_shares() {
    let balances = BTreeMap::from([
        (Account::parse("资产:Wallet").unwrap(), 45_000),
        (Account::parse("资产:Checking").unwrap(), -3_450),
        (Account::parse("资产/USD:One").unwrap(), -300),
        (Account::parse("资产/USD:Two").unwrap(), -50),
    ]);
    let result = Allocation::from_values(
        &balances,
        &[],
        &[],
        &BTreeMap::new(),
        jiff::civil::date(2026, 12, 5),
        |_| None,
    )
    .unwrap();
    assert_eq!(result.total_cny, 45_000);
    assert_eq!(result.by_currency[0].share_tenths, 1000);
    assert_eq!(result.negative_asset_accounts, 3);
    assert_eq!(
        result.negative_balances,
        BTreeMap::from([(Currency::CNY, -3450), (Currency::USD, -350)])
    );
}
