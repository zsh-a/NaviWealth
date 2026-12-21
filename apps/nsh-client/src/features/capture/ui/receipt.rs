//! A saved receipt links each reviewed row to its committed record.
use super::details;
use crate::{
    features::{
        capture::{model::Record, workflow as capture},
        review::ui::review_note,
    },
    i18n::{catalog::copy, s},
    shell::{
        components::parts::{status_bar, top_bar},
        nav,
        nav::{Route, Tab},
    },
    ui::{
        Btn, Icon, Type, Typo, color, icon, space,
        surface::{card, hairline, row_button},
    },
};
use navi_health::meal::Day;
use nsh_core::{element::NavPage, prelude::*};
use std::rc::Rc;

fn destination(record: &Record) -> Tab {
    match record {
        Record::Money { draft, .. } if draft.kind == navi_finance::recognition::Kind::Transfer => {
            Tab::Assets
        }
        Record::Money { .. } => Tab::Records,
        Record::Meal { day, .. } | Record::Weight { day, .. } => {
            if *day == crate::infrastructure::clock::today() {
                Tab::Today
            } else {
                Tab::Records
            }
        }
        Record::Trade { .. }
        | Record::Price { .. }
        | Record::Balance { .. }
        | Record::Account { .. } => Tab::Assets,
        Record::Note { .. } | Record::Budget { .. } => Tab::Review,
    }
}

fn open_record(
    id: String,
    record: &Record,
    finance: Signal<Option<String>>,
    body: Signal<Option<Day>>,
) {
    nav::select(destination(record));
    match record {
        Record::Money { .. }
            if crate::features::finance::ledger::transactions_snapshot()
                .iter()
                .any(|t| t.id == id) =>
        {
            finance.set(Some(id))
        }
        Record::Meal { .. } if crate::features::health::meals::get(&id).is_some() => {
            crate::features::health::ui::meal_detail::open(id)
        }
        Record::Weight { day, .. } if crate::features::health::weights::on(*day).is_some() => {
            body.set(Some(*day))
        }
        Record::Money { .. } | Record::Meal { .. } | Record::Weight { .. } => {
            crate::ui::toast::show_toast(s().error_transaction_missing, None)
        }
        Record::Trade { .. } => {
            if let Some(trade) = crate::features::finance::ledger::holdings_snapshot()
                .trades
                .iter()
                .find(|t| t.id == id)
            {
                let security = trade.security.clone();
                nav::push(Route::Holding(security.clone()));
                crate::shell::presentation::present(crate::shell::presentation::Task::Holding {
                    id: security,
                    task: crate::shell::nav::HoldingTask::OpenTrade { trade: id },
                });
            } else {
                crate::ui::toast::show_toast(s().error_transaction_missing, None);
            }
        }
        Record::Note { .. } => {
            nav::push(Route::SavedObservation {
                id,
                record: Rc::new(record.clone()),
            });
        }
        Record::Account { account, .. } => {
            if crate::features::finance::ledger::accounts_snapshot().contains(account) {
                nav::push(Route::Account(account.to_string()));
            } else {
                crate::ui::toast::show_toast(s().error_transaction_missing, None);
            }
        }
        Record::Budget { .. } => {}
        Record::Balance { .. } | Record::Price { .. } => {
            nav::push(Route::SavedObservation {
                id,
                record: Rc::new(record.clone()),
            });
        }
    }
}

fn date_label(day: Day) -> String {
    if day.0.year() != crate::infrastructure::clock::today().0.year() {
        s().axis_date(day, true)
    } else {
        s().long_date(day)
    }
}

fn subject(record: &Record) -> String {
    match record {
        Record::Meal { estimate, .. } => estimate.title.clone().unwrap_or_default(),
        Record::Money { draft, .. } => match (&draft.account, &draft.other_account) {
            (Some(from), Some(to)) if draft.kind == navi_finance::recognition::Kind::Transfer => {
                format!("{} → {}", from.name(), to.name())
            }
            (Some(account), _) if draft.payee.is_empty() => account.name().to_owned(),
            _ => draft.payee.clone(),
        },
        Record::Trade {
            security, currency, ..
        }
        | Record::Price {
            security, currency, ..
        } => capture::price_security_name(security, *currency).unwrap_or_else(|| security.clone()),
        Record::Balance { account, .. } => account.name().to_string(),
        _ => String::new(),
    }
}

pub(crate) fn batch_page(batch: String, records: Rc<[Record]>) -> NavPage {
    let finance = crate::features::finance::ui::transactions::record_signal();
    let body = signal(None);
    let weight = signal(None);
    let count = records.len();
    let mut list = card();
    for (index, record) in records.iter().enumerate() {
        let (glyph, kind, figure) = details::headline(record);
        let subject = subject(record);
        let title = if subject.is_empty() {
            kind.to_owned()
        } else {
            format!("{kind} · {subject}")
        };
        let date = super::summary::dated(date_label(record.day()), record.time());
        let label = format!("{title}, {figure}, {date}");
        let id = capture::record_id(&batch, index);
        let record = record.clone();
        if index != 0 {
            list = list.child(hairline(space::CARD));
        }
        list = list.child(
            row_button(move || open_record(id.clone(), &record, finance, body))
                .accessibility_label(move || Some(label.clone().into()))
                .child(icon(glyph, 20.0, color::muted()))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(text(title).typo(Type::Headline).text_color(color::ink()))
                        .child(
                            text(figure)
                                .typo(Type::Body)
                                .tabular_nums()
                                .text_color(color::ink()),
                        )
                        .child(text(date).typo(Type::Caption).text_color(color::muted())),
                )
                .child(icon(Icon::ChevronRight, 16.0, color::muted())),
        );
    }
    nsh_base::nav_page()
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(
                    move || s().capture_saved_count(count).into(),
                    nav::pop,
                    None,
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .py_4()
                            .pb_safe_area_plus(px(20.0))
                            .child(list),
                    ),
                )
                .child(crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0))
                .child(crate::shell::home::body_sheet(body, weight)),
        )
}

/// Notes, quoted prices and reconciliations are dated observations. Their
/// receipt stays on that day even when a newer value exists on the account.
pub(crate) fn observation_page(record: Rc<Record>) -> NavPage {
    let (_, kind, value) = details::headline(&record);
    let day = record.day();
    let mut body = view()
        .px(px(space::GUTTER))
        .py_4()
        .pb_safe_area_plus(px(20.0))
        .gap_4()
        .child(
            text(date_label(day))
                .typo(Type::Headline)
                .text_color(color::ink()),
        );
    if matches!(*record, Record::Note { .. }) {
        body = body.child(review_note::input(day));
    } else {
        body = body
            .child(
                text(subject(&record))
                    .typo(Type::Headline)
                    .text_color(color::ink()),
            )
            .child(
                text(value)
                    .typo(Type::Lead)
                    .tabular_nums()
                    .text_color(color::ink()),
            );
        let link = match record.as_ref() {
            Record::Balance { account, .. } => Some((
                copy("View account", "查看账户"),
                Route::Account(account.to_string()),
            )),
            Record::Price {
                security, currency, ..
            } => capture::saved_security_id(security, *currency)
                .map(|id| (s().price_history, Route::PricesAndRates(Some(id)))),
            _ => None,
        };
        if let Some((label, route)) = link {
            body = body.child(
                Btn::ghost()
                    .label(move || label.into())
                    .on_press(move || nav::push(route.clone())),
            );
        }
    }
    nsh_base::nav_page()
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(move || kind.into(), nav::pop, None))
                .child(scroll().flex_1().child(body)),
        )
}
