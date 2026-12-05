//! The allocation breakdown's Sankey (V5, 2026-12-05): from each type or currency to the accounts
//! and holdings behind it, in CNY. Pressing a type highlights its path; pressing a member opens
//! its detail. Only positive convertible assets appear, like the shares above it.

use std::rc::Rc;

use nsh_core::prelude::*;

use super::allocation::{AllocationSlice, format_share, slice_color};
use crate::{
    i18n::catalog::copy,
    nav,
    ui::{
        Typo,
        currency::format,
        sankey::{Column, Link, Node, Side, sankey},
        theme::{Type, color},
    },
};
use navi_finance::currency::Currency;

/// Members beyond this many per slice merge into one "Other" node.
const MEMBERS: usize = 4;

pub(crate) fn flow(slices: Vec<AllocationSlice>, total: i64) -> AnyElement {
    if slices.is_empty() || total <= 0 {
        return view().into_element();
    }
    let focus = signal(None::<String>);
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut links = Vec::new();
    let mut routes = Vec::new();
    for (i, slice) in slices.iter().enumerate() {
        let tint = slice_color(i);
        left.push(Node {
            key: format!("t{i}"),
            label: slice.key.label().to_owned(),
            sub: Some(format_share(slice.cny_amount, total)),
            value: slice.cny_amount,
            tint,
            pressable: true,
        });
        let mut items: Vec<_> = slice.items.iter().filter(|m| m.cny_amount > 0).collect();
        items.sort_by_key(|m| std::cmp::Reverse(m.cny_amount));
        let rest: i64 = items.iter().skip(MEMBERS).map(|m| m.cny_amount).sum();
        for item in items.iter().take(MEMBERS) {
            let key = format!("m{}", right.len());
            routes.push((key.clone(), Some(item.route.clone())));
            links.push(Link {
                from: (0, i),
                to: (1, right.len()),
                value: item.cny_amount,
                tint,
            });
            right.push(Node {
                key,
                label: item.label.clone(),
                sub: Some(format(item.cny_amount, Currency::CNY)),
                value: item.cny_amount,
                tint,
                pressable: true,
            });
        }
        if rest > 0 {
            let key = format!("m{}", right.len());
            routes.push((key.clone(), None));
            links.push(Link {
                from: (0, i),
                to: (1, right.len()),
                value: rest,
                tint,
            });
            right.push(Node {
                key,
                label: copy("Other", "其他").into(),
                sub: Some(format(rest, Currency::CNY)),
                value: rest,
                tint,
                pressable: false,
            });
        }
    }
    let open: Rc<dyn Fn(&str)> = Rc::new(move |key: &str| {
        if let Some((_, Some(route))) = routes.iter().find(|(k, _)| k == key) {
            nav::push(route.clone());
        }
    });
    let label = copy(
        "Where each share is held: types or currencies to accounts and holdings",
        "每一份资产在哪里：从类型或币种到账户与持仓",
    )
    .to_owned();
    view()
        .test_id("allocation-flow")
        .gap_2()
        .child(
            text(|| copy("Where it is held", "资产在哪里"))
                .typo(Type::Headline)
                .text_color(color::INK)
                .role(AccessibilityRole::Header),
        )
        .child(sankey(
            vec![
                Column {
                    x: 0.36,
                    side: Side::Left,
                    nodes: left,
                },
                Column {
                    x: 0.60,
                    side: Side::Right,
                    nodes: right,
                },
            ],
            links,
            focus,
            label,
            Some(open),
        ))
        .child(
            text(|| {
                copy(
                    "In CNY at the valuation rates. Tap a type to highlight it; tap an account or holding to open it.",
                    "按估值汇率折算为人民币。点类型突出它；点账户或持仓打开详情。",
                )
            })
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .into_element()
}
