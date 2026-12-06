//! Instrument-grade positive asset distribution: a compact segmented proportion
//! ribbon on Assets and an interactive Canvas ring breakdown page.
//!
//! Only positive convertible assets participate in percentage shares. Liabilities,
//! negative-balance cash accounts and missing-FX currencies remain explicit so
//! proportions never distort or fabricate zero values.

use super::*;
use crate::{
    i18n::catalog::copy,
    pages::rows::{ICON_COLUMN, PRESS_BLEED},
    ui::{
        account_purpose,
        figures::grown,
        radius,
        segmented::{Segment, pill_segmented},
    },
};
use navi_finance::{
    account::{AccountKind, AccountPurpose},
    currency::{self, Currency, FxRate},
    holdings::{Position, Security},
    journal,
};
use nsh_base::nav_page;
use nsh_core::{TouchEvent, TouchPhase, canvas::LineCap, element::NavPage, prelude::*};
use std::{
    collections::BTreeMap,
    f32::consts::{FRAC_PI_2, TAU},
};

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
    fn label(self) -> &'static str {
        match self {
            Self::Holdings => s().holdings,
            Self::Bank => account_purpose::label(AccountPurpose::Bank),
            Self::Wallet => account_purpose::label(AccountPurpose::Wallet),
            Self::Cash => account_purpose::label(AccountPurpose::Cash),
            Self::Brokerage => account_purpose::label(AccountPurpose::Brokerage),
            Self::UnclassifiedCash => s().cash_accounts,
        }
    }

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SliceKey {
    Type(TypeBucket),
    Currency(Currency),
}

impl SliceKey {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Type(bucket) => bucket.label(),
            Self::Currency(currency) => currency.code(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AllocationItem {
    pub label: String,
    pub native_amount: i64,
    pub currency: Currency,
    pub cny_amount: i64,
    pub route: Route,
    pub glyph: Icon,
    pub at_cost: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AllocationSlice {
    pub key: SliceKey,
    pub cny_amount: i64,
    pub share_tenths: u16,
    pub items: Vec<AllocationItem>,
}
impl AllocationSlice {
    pub(crate) fn share_label(&self) -> String {
        format_tenths(self.share_tenths, self.cny_amount > 0)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Allocation {
    pub total_cny: i64,
    pub by_type: Vec<AllocationSlice>,
    pub by_currency: Vec<AllocationSlice>,
    pub excluded_currencies: Vec<Currency>,
    pub negative_asset_accounts: usize,
    pub debt_cny: i64,
}

impl Allocation {
    pub(crate) fn compute() -> Result<Self, String> {
        let entries = finance::transactions_snapshot();
        let book = finance::holdings_snapshot();
        let rates = finance::rates_snapshot();
        let purposes = finance::purposes_snapshot();
        let day = clock::today().0;
        let balances =
            journal::own_balances_checked(entries.iter().filter(|entry| entry.at.date() <= day))
                .map_err(|_| "allocation account balance exceeds native money range")?;
        let positions = super::current::ranked_holdings(&book, &rates, day)?;
        Self::from_values(&balances, &positions.open, &rates, &purposes, day)
    }

    /// Positive asset allocation from the exact same current balances and
    /// positions used by the native valuation. Missing rates are explicit;
    /// arithmetic failures never turn into fabricated empty allocations.
    pub(crate) fn from_values(
        balances: &BTreeMap<Account, i64>,
        positions: &[(Security, Position)],
        rates: &[FxRate],
        purposes: &BTreeMap<Account, AccountPurpose>,
        day: jiff::civil::Date,
    ) -> Result<Self, String> {
        let mut excluded: Vec<Currency> = Vec::new();
        let mut mark_excluded = |c: Currency| {
            if !excluded.contains(&c) {
                excluded.push(c);
            }
        };

        let mut type_buckets: BTreeMap<TypeBucket, Vec<AllocationItem>> = BTreeMap::new();
        let mut currency_buckets: BTreeMap<Currency, Vec<AllocationItem>> = BTreeMap::new();
        let mut negative_asset_accounts = 0usize;
        let mut debt_by_currency: BTreeMap<Currency, i128> = BTreeMap::new();

        for (account, &value) in balances {
            if !account.is_cash() {
                continue;
            }
            match account.kind() {
                AccountKind::Assets => {
                    if value < 0 {
                        negative_asset_accounts += 1;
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
                    let purpose = purposes.get(account).copied();
                    let item = AllocationItem {
                        label: crate::ui::currency::account_label(account),
                        native_amount: value,
                        currency: cur,
                        cny_amount,
                        route: Route::Account(account.to_string()),
                        glyph: account_icon(account, purpose),
                        at_cost: false,
                    };
                    type_buckets
                        .entry(TypeBucket::from_purpose(purpose))
                        .or_default()
                        .push(item.clone());
                    currency_buckets.entry(cur).or_default().push(item);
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
            let item = AllocationItem {
                label: security.name.clone(),
                native_amount: native,
                currency: cur,
                cny_amount,
                route: Route::Holding(security.id.clone()),
                glyph: Icon::Chart,
                at_cost: position.value.is_none(),
            };
            type_buckets
                .entry(TypeBucket::Holdings)
                .or_default()
                .push(item.clone());
            currency_buckets.entry(cur).or_default().push(item);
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
        let build_slices =
            |map: Vec<(SliceKey, Vec<AllocationItem>)>| -> Result<Vec<AllocationSlice>, String> {
                let mut slices = map
                    .into_iter()
                    .map(|(key, mut items)| {
                        items.sort_by(|a, b| {
                            b.cny_amount
                                .cmp(&a.cny_amount)
                                .then_with(|| a.label.cmp(&b.label))
                        });
                        let sum = items
                            .iter()
                            .map(|item| i128::from(item.cny_amount))
                            .sum::<i128>();
                        let cny_amount = i64::try_from(sum)
                            .map_err(|_| "allocation slice exceeds native money range")?;
                        Ok(AllocationSlice {
                            key,
                            cny_amount,
                            share_tenths: 0,
                            items,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                slices.sort_by_key(|slice| std::cmp::Reverse(slice.cny_amount));
                Ok(slices)
            };
        let mut by_type = build_slices(
            type_buckets
                .into_iter()
                .map(|(key, items)| (SliceKey::Type(key), items))
                .collect(),
        )?;
        let mut by_currency = build_slices(
            currency_buckets
                .into_iter()
                .map(|(key, items)| (SliceKey::Currency(key), items))
                .collect(),
        )?;
        let total = i64::try_from(
            by_type
                .iter()
                .map(|slice| i128::from(slice.cny_amount))
                .sum::<i128>(),
        )
        .map_err(|_| "allocation total exceeds native money range")?;
        assign_shares(&mut by_type, total)?;
        assign_shares(&mut by_currency, total)?;
        let total_cny = total;
        excluded.sort_by_key(|c| c.code());

        Ok(Self {
            total_cny,
            by_type,
            by_currency,
            excluded_currencies: excluded,
            negative_asset_accounts,
            debt_cny: i64::try_from(debt_cny)
                .map_err(|_| "allocation debt exceeds native money range")?,
        })
    }

    pub(crate) fn has_ribbon(&self) -> bool {
        self.total_cny > 0 && (self.by_type.len() >= 2 || self.by_currency.len() >= 2)
    }

    pub(crate) fn has_currency_dimension(&self) -> bool {
        self.by_currency.len() >= 2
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
fn format_tenths(tenths: u16, positive: bool) -> String {
    if positive && tenths == 0 {
        "<0.1%".into()
    } else {
        format!("{}.{:01}%", tenths / 10, tenths % 10)
    }
}

pub(crate) fn slice_color(index: usize) -> AdaptiveColor {
    color::ALLOCATION[index.min(color::ALLOCATION.len() - 1)]
}

/// Exact one-decimal share in integer arithmetic (never through float totals).
pub(crate) fn format_share(part: i64, total: i64) -> String {
    if total <= 0 || part <= 0 {
        return "0.0%".into();
    }
    let tenths = (i128::from(part) * 1000 + i128::from(total) / 2) / i128::from(total);
    if tenths == 0 {
        return "<0.1%".into();
    }
    let tenths = tenths.min(1000);
    format!("{}.{:01}%", tenths / 10, tenths % 10)
}

pub(crate) fn title() -> &'static str {
    copy("Asset allocation", "资产分布")
}

/// Compact 8pt segmented proportion ribbon embedded directly in the Assets
/// overview when there are at least two asset buckets or currencies.
pub(super) fn ribbon(allocation: &Allocation) -> Option<AnyElement> {
    if !allocation.has_ribbon() {
        return None;
    }
    let slices = if allocation.by_type.len() >= 2 {
        &allocation.by_type
    } else {
        &allocation.by_currency
    };
    let total = allocation.total_cny;
    let stacked = || font_scale() > 1.2 || window().width.0 < 350.0;

    // Show top 2 buckets + optional "Other" summary in the compact overview caption.
    let mut legend: Vec<(AdaptiveColor, String)> = Vec::new();
    let visible = if slices.len() <= 3 { 3 } else { 2 };
    for (i, slice) in slices.iter().take(visible).enumerate() {
        legend.push((
            slice_color(i),
            format!("{} {}", slice.key.label(), slice.share_label()),
        ));
    }
    if slices.len() > visible {
        let rest: u16 = slices[visible..]
            .iter()
            .map(|slice| slice.share_tenths)
            .sum();
        legend.push((
            slice_color(visible),
            format!("{} {}", copy("Other", "其他"), format_tenths(rest, true)),
        ));
    }

    let spoken = format!(
        "{}, {}",
        title(),
        legend
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );

    let segments: Vec<(AdaptiveColor, f32)> = slices
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let weight = (s.cny_amount as f64 / total as f64).max(0.025) as f32;
            (slice_color(i), weight)
        })
        .collect();

    Some(
        row_button(|| nav::push(Route::AssetAllocation))
            .test_id("asset-allocation-ribbon")
            .accessibility_label(move || Some(spoken.clone().into()))
            .mx(px(-PRESS_BLEED))
            .px(px(PRESS_BLEED))
            .py_2()
            .rounded(px(radius::FIELD))
            .min_h(px(48.0))
            .flex_col()
            .items_stretch()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(3.0))
                    .h(px(8.0))
                    .accessibility_elements_hidden(true)
                    .children(segments.into_iter().map(|(tint, weight)| {
                        view()
                            .h(px(8.0))
                            .min_w(px(6.0))
                            .flex_grow(weight)
                            .rounded_full()
                            .bg(tint)
                    })),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .style_when(stacked, |s| s.flex_col().items_start().gap_1())
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_x(px(10.0))
                            .gap_y(px(2.0))
                            .style_when(stacked, |s| s.w_full().flex_grow(0.0).basis(auto()))
                            .children(legend.into_iter().map(|(tint, item)| {
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        view()
                                            .size(px(6.0))
                                            .rounded_full()
                                            .bg(tint)
                                            .accessibility_elements_hidden(true),
                                    )
                                    .child(
                                        text(item)
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::MUTED),
                                    )
                            })),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                text(|| copy("Allocation", "分布"))
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED),
                            )
                            .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
                    ),
            )
            .into_element(),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Type,
    Currency,
}

/// Interactive Instrument segmented ring with animated sweep entrance and
/// focused stroke emphasis when a category is selected.
fn allocation_ring(
    slices: Vec<AllocationSlice>,
    total: i64,
    partial: bool,
    selected: Signal<Option<usize>>,
) -> impl IntoElement {
    const SIZE: f32 = 216.0;
    const BASE_STROKE: f32 = 14.0;
    const FOCUS_STROKE: f32 = 18.0;
    const CENTER: f32 = SIZE / 2.0;
    const RADIUS: f32 = (SIZE - FOCUS_STROKE) / 2.0 - 2.0;
    const GAP_PX: f32 = 3.0;

    let sweep = grown(0);

    let total_items: usize = slices.iter().map(|s| s.items.len()).sum();
    let count_buckets = slices.len();
    let ring_slices = stored(slices.clone());
    let hit_slices = stored(slices.clone());
    let readout_slices = stored(slices);
    let touch_start = stored(None::<(f32, f32)>);

    let pick_at = move |x: f32, y: f32| {
        if total <= 0 {
            return;
        }
        let dx = x - CENTER;
        let dy = y - CENTER;
        let dist = dx.hypot(dy);
        if dist < RADIUS - FOCUS_STROKE * 0.9 {
            if selected.get_untracked().is_some() {
                haptic(Haptic::Selection);
                selected.set(None);
            }
            return;
        }
        if dist > RADIUS + FOCUS_STROKE * 1.15 {
            return;
        }
        let angle = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU);
        let hit = hit_slices.with(|items| {
            let mut cursor = 0.0_f32;
            for (i, slice) in items.iter().enumerate() {
                let span = TAU * (slice.cny_amount as f64 / total as f64) as f32;
                if angle >= cursor && angle <= cursor + span {
                    return Some(i);
                }
                cursor += span;
            }
            None
        });
        if let Some(index) = hit {
            haptic(Haptic::Selection);
            selected.update(|cur| {
                *cur = if *cur == Some(index) {
                    None
                } else {
                    Some(index)
                };
            });
        }
    };

    view().items_center().py_2().child(
        view()
            .size(px(SIZE))
            .items_center()
            .justify_center()
            .on_touch(move |e: &TouchEvent| match e.phase {
                TouchPhase::Start => {
                    if let Some(p) = e.points.iter().find(|p| p.changed) {
                        touch_start.replace(Some((p.location.x.0, p.location.y.0)));
                    }
                }
                TouchPhase::End => {
                    if let Some(p) = e.points.iter().find(|p| p.changed) {
                        let is_tap = touch_start.replace(None).is_none_or(|(sx, sy)| {
                            (p.location.x.0 - sx).hypot(p.location.y.0 - sy) < 12.0
                        });
                        if is_tap {
                            pick_at(p.location.x.0, p.location.y.0);
                        }
                    }
                }
                TouchPhase::Cancel => {
                    touch_start.replace(None);
                }
                TouchPhase::Move => {}
            })
            .child(
                canvas(move || {
                    let progress = sweep.get().clamp(0.0, 1.0);
                    let active = selected.get();
                    let painter = Painter::new()
                        .line_width(BASE_STROKE)
                        .line_cap(LineCap::Butt)
                        .stroke_color(nsh_core::prelude::color(color::TRACK))
                        .begin_path()
                        .arc(CENTER, CENTER, RADIUS, 0.0, TAU)
                        .stroke();
                    if total <= 0 {
                        return painter;
                    }
                    ring_slices.with(|items| {
                        let mut painter = painter;
                        let n = items.len();
                        let gap_angle = if n > 1 { GAP_PX / RADIUS } else { 0.0 };
                        let sweep_limit = -FRAC_PI_2 + TAU * progress;
                        let mut cursor = -FRAC_PI_2;
                        for (i, slice) in items.iter().enumerate() {
                            let raw_span = TAU * (slice.cny_amount as f64 / total as f64) as f32;
                            let start = cursor + gap_angle * 0.5;
                            let full_end = (cursor + raw_span - gap_angle * 0.5).max(start + 0.012);
                            let end = full_end.min(sweep_limit);
                            if end > start + 0.004 {
                                let focused = active == Some(i);
                                let dimmed = active.is_some() && !focused;
                                let base_tint = slice_color(i);
                                let tint = if dimmed {
                                    base_tint.opacity(0.22)
                                } else {
                                    base_tint
                                };
                                let width = if focused { FOCUS_STROKE } else { BASE_STROKE };
                                painter = painter
                                    .line_width(width)
                                    .line_cap(LineCap::Butt)
                                    .stroke_color(nsh_core::prelude::color(tint))
                                    .begin_path()
                                    .arc(CENTER, CENTER, RADIUS, start, end)
                                    .stroke();
                            }
                            cursor += raw_span;
                        }
                        painter
                    })
                })
                .size(px(SIZE))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
            )
            .child(
                view()
                    .test_id("allocation-center")
                    .pointer_events(PointerEvents::None)
                    .absolute()
                    .inset_0()
                    .px(px(28.0))
                    .items_center()
                    .justify_center()
                    .gap(px(2.0))
                    .child(dynamic(move || {
                        let active = selected.get();
                        readout_slices.with(|items| {
                            if let Some(slice) = active.and_then(|i| items.get(i)) {
                                let share = slice.share_label();
                                let value =
                                    crate::ui::currency::format(slice.cny_amount, Currency::CNY);
                                view()
                                    .items_center()
                                    .gap(px(2.0))
                                    .child(
                                        text(slice.key.label())
                                            .typo(Type::Caption)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(color::MUTED)
                                            .number_of_lines(1),
                                    )
                                    .child(
                                        text(share)
                                            .typo(Type::Lead)
                                            .tabular_nums()
                                            .text_color(color::INK)
                                            .number_of_lines(1)
                                            .shrink_to_fit(0.6),
                                    )
                                    .child(
                                        text(value)
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::MUTED)
                                            .number_of_lines(1)
                                            .shrink_to_fit(0.65),
                                    )
                                    .into_element()
                            } else {
                                let heading = if partial {
                                    copy("Convertible assets", "已折算正资产")
                                } else {
                                    copy("Gross assets", "正资产总额")
                                };
                                let value = crate::ui::currency::format(total, Currency::CNY);
                                let meta = format!(
                                    "{count_buckets}{} · {total_items}{}",
                                    copy(" groups", " 类"),
                                    copy(" items", " 项"),
                                );
                                view()
                                    .items_center()
                                    .gap(px(2.0))
                                    .child(
                                        text(heading)
                                            .typo(Type::Caption)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(color::MUTED)
                                            .number_of_lines(1),
                                    )
                                    .child(
                                        text(value)
                                            .typo(Type::Figure)
                                            .font_weight(FontWeight::NORMAL)
                                            .tabular_nums()
                                            .text_color(color::INK)
                                            .number_of_lines(1)
                                            .shrink_to_fit(0.55),
                                    )
                                    .child(
                                        text(meta)
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::MUTED)
                                            .number_of_lines(1),
                                    )
                                    .into_element()
                            }
                        })
                    })),
            ),
    )
}

fn member_row(
    item: AllocationItem,
    total: i64,
    group_max: i64,
    tint: AdaptiveColor,
) -> impl IntoElement {
    let share = format_share(item.cny_amount, total);
    let cny_text = crate::ui::currency::format(item.cny_amount, Currency::CNY);
    let ratio = (item.cny_amount as f64 / group_max.max(1) as f64).clamp(0.04, 1.0) as f32;
    let subtitle = if item.currency != Currency::CNY {
        let native = crate::ui::currency::format(item.native_amount, item.currency);
        if item.at_cost {
            Some((
                format!("{native} · {}", copy("At cost", "按成本")),
                color::CAUTION,
            ))
        } else {
            Some((native, color::MUTED))
        }
    } else if item.at_cost {
        Some((copy("At cost", "按成本").into(), color::CAUTION))
    } else {
        None
    };
    let spoken = format!("{}, {cny_text}, {share}", item.label);
    let route = item.route;
    let stacked = || font_scale() > 1.2 || window().width.0 < 350.0;

    row_button(move || nav::push(route.clone()))
        .accessibility_label(move || Some(spoken.clone().into()))
        .mx(px(-PRESS_BLEED))
        .px(px(PRESS_BLEED))
        .py_2()
        .rounded(px(radius::FIELD))
        .min_h(px(54.0))
        .gap_3()
        .child(
            view()
                .w(px(ICON_COLUMN))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(item.glyph, 18.0, color::MUTED)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(5.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .style_when(stacked, |s| s.flex_col().items_start().gap(px(2.0)))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(1.0))
                                .style_when(stacked, |s| s.w_full().flex_grow(0.0).basis(auto()))
                                .child(
                                    text(item.label)
                                        .typo(Type::Body)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(color::INK),
                                )
                                .child(subtitle.map(|(line, line_tint)| {
                                    text(line).typo(Type::Caption).text_color(line_tint)
                                })),
                        )
                        .child(
                            view()
                                .items_end()
                                .gap(px(1.0))
                                .style_when(stacked, |s| s.w_full().items_start())
                                .child(
                                    text(cny_text)
                                        .typo(Type::Subhead)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .tabular_nums()
                                        .text_color(color::INK),
                                )
                                .child(
                                    text(share)
                                        .typo(Type::Caption)
                                        .tabular_nums()
                                        .text_color(color::MUTED),
                                ),
                        ),
                )
                .child(
                    view()
                        .h(px(3.0))
                        .w_full()
                        .rounded_full()
                        .bg(color::TRACK)
                        .overflow_hidden()
                        .accessibility_elements_hidden(true)
                        .child(view().h(px(3.0)).w(relative(ratio)).rounded_full().bg(tint)),
                ),
        )
        .child(icon(Icon::ChevronRight, 14.0, color::FAINT))
}

fn slice_row(
    index: usize,
    slice: AllocationSlice,
    total: i64,
    selected: Signal<Option<usize>>,
) -> impl IntoElement {
    let tint = slice_color(index);
    let share = slice.share_label();
    let value = crate::ui::currency::format(slice.cny_amount, Currency::CNY);
    let count = slice.items.len();
    let count_label = if count == 1 {
        format!("1{}", copy(" item", " 项"))
    } else {
        format!("{count}{}", copy(" items", " 项"))
    };
    let name = slice.key.label();
    let spoken = format!("{name}, {value}, {share}, {count_label}");
    let is_selected = move || selected.get() == Some(index);
    let stacked = || font_scale() > 1.2 || window().width.0 < 350.0;
    let members = stored(slice.items);

    view()
        .gap_1()
        .child(
            row_button(move || {
                haptic(Haptic::Selection);
                selected.update(|cur| {
                    *cur = if *cur == Some(index) {
                        None
                    } else {
                        Some(index)
                    };
                })
            })
            .test_id("allocation-slice")
            .accessibility_label(move || Some(spoken.clone().into()))
            .selected(is_selected)
            .mx(px(-PRESS_BLEED))
            .px(px(PRESS_BLEED))
            .py(px(12.0))
            .rounded(px(radius::FIELD))
            .min_h(px(62.0))
            .gap(px(12.0))
            .style_when(is_selected, |s| s.bg(color::SURFACE_2))
            .child(
                view()
                    .size(px(10.0))
                    .rounded_full()
                    .bg(tint)
                    .flex_shrink_0()
                    .accessibility_elements_hidden(true),
            )
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .style_when(stacked, |s| s.flex_col().items_start().gap_1())
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .style_when(stacked, |s| s.w_full().flex_grow(0.0).basis(auto()))
                            .child(text(name).typo(Type::Headline).text_color(color::INK))
                            .child(
                                text(count_label)
                                    .typo(Type::Caption)
                                    .text_color(color::MUTED),
                            ),
                    )
                    .child(
                        view()
                            .items_end()
                            .gap(px(2.0))
                            .style_when(stacked, |s| s.w_full().items_start())
                            .child(
                                text(value)
                                    .typo(Type::Headline)
                                    .tabular_nums()
                                    .text_color(color::INK),
                            )
                            .child(
                                text(share)
                                    .typo(Type::Caption)
                                    .tabular_nums()
                                    .text_color(color::MUTED),
                            ),
                    ),
            )
            .child(dynamic(move || {
                icon(
                    if is_selected() {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    15.0,
                    color::FAINT,
                )
                .into_element()
            })),
        )
        .child(when(is_selected, move || {
            view()
                .ml(px(4.0))
                .pl(px(12.0))
                .pb_2()
                .border_l(px(2.0))
                .border_color(tint.opacity(0.38))
                .children(members.with(|items| {
                    let group_max = items.iter().map(|i| i.cny_amount).max().unwrap_or(1).max(1);
                    items
                        .iter()
                        .cloned()
                        .map(|item| member_row(item, total, group_max, tint))
                        .collect::<Vec<_>>()
                }))
        }))
}

pub fn allocation_page() -> NavPage {
    let initial_dim = untracked(|| {
        if let Ok(alloc) = Allocation::compute()
            && alloc.by_type.len() < 2
            && alloc.by_currency.len() >= 2
        {
            Dimension::Currency
        } else {
            Dimension::Type
        }
    });
    let dimension = signal(initial_dim);
    let selected = signal(None::<usize>);

    nav_page()
        .title(title)
        .header_visible(false)
        .status_bar(super::super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(super::super::parts::top_bar(|| title().into(), nav::pop, None))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_4()
                            .pb_safe_area_plus(px(28.0))
                            .gap_5()
                            .child(dynamic(move || {
                                let Ok(alloc)=Allocation::compute() else {
                                    return view().child(text(copy("Allocation unavailable","资产分布暂不可用"))
                                        .typo(Type::Subhead).text_color(color::CAUTION)).into_element();
                                };
                                let dim = if alloc.has_currency_dimension() {
                                    dimension.get()
                                } else {
                                    Dimension::Type
                                };
                                untracked(move || {
                                    if alloc.total_cny <= 0 {
                                        return crate::ui::feedback::empty_state(
                                            Icon::Chart,
                                            || copy("No positive assets yet", "暂无正资产分布").into(),
                                        )
                                        .body(|| {
                                            copy(
                                                "Add accounts with balances or holdings to inspect how your assets are distributed.",
                                                "添加含余额的账户或投资持仓后，可在此查看资产构成与占比。",
                                            )
                                            .into()
                                        })
                                        .into_element();
                                    }

                                    let slices = match dim {
                                        Dimension::Type => alloc.by_type.clone(),
                                        Dimension::Currency => alloc.by_currency.clone(),
                                    };
                                    let flow = super::allocation_flow::flow(
                                        slices.clone(),
                                        alloc.total_cny,
                                    );
                                    let partial = !alloc.excluded_currencies.is_empty();
                                    let last_index = slices.len().saturating_sub(1);

                                    view()
                                        .gap_5()
                                        // V5 (alloc-breakdown.png): what this is, and its total.
                                        .child(
                                            view()
                                                .gap_3()
                                                .child(crate::pages::detail_kit::identity(
                                                    Icon::TabAssets,
                                                    copy("Positive assets", "正资产").to_owned(),
                                                    copy(
                                                        "Accounts and holdings · foreign currency at current rates",
                                                        "账户与持仓 · 外币按当前汇率折算",
                                                    )
                                                    .to_owned(),
                                                ))
                                                .child(super::money_hero(alloc.total_cny, Currency::CNY)),
                                        )
                                        .child(alloc.has_currency_dimension().then(|| {
                                            pill_segmented(
                                                vec![
                                                    Segment::new(Dimension::Type, || {
                                                        copy("By type", "按类型").into()
                                                    }),
                                                    Segment::new(Dimension::Currency, || {
                                                        copy("By currency", "按币种").into()
                                                    }),
                                                ],
                                                move || dimension.get(),
                                                move |next| {
                                                    selected.set(None);
                                                    dimension.set(next);
                                                },
                                            )
                                        }))
                                        .child(allocation_ring(
                                            slices.clone(),
                                            alloc.total_cny,
                                            partial,
                                            selected,
                                        ))
                                        .child(
                                            view().children(slices.into_iter().enumerate().map(
                                                |(index, slice)| {
                                                    view()
                                                        .child(slice_row(
                                                            index,
                                                            slice,
                                                            alloc.total_cny,
                                                            selected,
                                                        ))
                                                        .child(
                                                            (index < last_index)
                                                                .then(|| hairline(0.0)),
                                                        )
                                                },
                                            )),
                                        )
                                        .child(flow)
                                        .children(alloc.excluded_currencies.into_iter().map(
                                            |cur| {
                                                let label = s().excluded_currencies(cur.code());
                                                row_button(move || {
                                                    nav::push(Route::ExchangeRate(cur))
                                                })
                                                .mx(px(-PRESS_BLEED))
                                                .px(px(PRESS_BLEED))
                                                .rounded(px(radius::FIELD))
                                                .min_h(px(48.0))
                                                .gap_2()
                                                .child(
                                                    text(label)
                                                        .typo(Type::Subhead)
                                                        .text_color(color::CAUTION)
                                                        .flex_1(),
                                                )
                                                .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
                                            },
                                        ))
                                        .child(
                                            (alloc.negative_asset_accounts > 0
                                                || alloc.debt_cny > 0)
                                                .then(|| {
                                                    let note_text =
                                                        if alloc.negative_asset_accounts > 0
                                                            && alloc.debt_cny > 0
                                                        {
                                                            copy(
                                                                "Positive assets only. Liabilities and negative-balance accounts are excluded from shares.",
                                                                "仅统计正资产占比，负债及负余额账户不计入百分比。",
                                                            )
                                                        } else if alloc.debt_cny > 0 {
                                                            copy(
                                                                "Positive assets only. Liabilities are shown separately on Assets.",
                                                                "仅统计正资产占比，负债在资产总览中单独展示。",
                                                            )
                                                        } else {
                                                            copy(
                                                                "Positive assets only. Negative-balance accounts are excluded from shares.",
                                                                "仅统计正资产占比，负余额账户不计入百分比。",
                                                            )
                                                        };
                                                    text(note_text)
                                                        .typo(Type::Caption)
                                                        .text_color(color::MUTED)
                                                }),
                                        )
                                        .into_element()
                                })
                            })),
                    ),
                ),
        )
}
