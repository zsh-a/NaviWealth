//! Owner-controlled filters and local drill-down from goals and live readings.
use super::{Domain, Metric, Span, Spec};
use crate::{
    i18n::catalog::copy,
    shell::nav::{self, RecordsFocus},
};

impl Spec {
    /// Both the goal sheet and the live view select from the same account
    /// identities and non-delivery payees. A selected merchant stays editable
    /// even when the new period has no matching meal.
    pub fn filter_picker(
        self,
        span: Span,
        update: impl Fn(Self) + 'static,
    ) -> Option<nsh_base::SelectElement> {
        use crate::{
            features::{dining, finance::ledger, records::record_labels::category_label},
            ui::field::form_picker,
        };
        use navi_finance::account::AccountKind;
        use nsh_core::prelude::*;

        let currency = self.currency?;
        match self.metric {
            Metric::Spending => {
                let categories = ledger::accounts()
                    .into_iter()
                    .filter(|a| a.kind() == AccountKind::Expenses)
                    .map(|a| a.in_currency(currency))
                    .chain(self.expense_category.clone())
                    .collect::<std::collections::BTreeSet<_>>();
                let current = signal(self.expense_category.clone());
                Some(form_picker(
                    || copy("Spending category", "支出分类"),
                    std::iter::once(None)
                        .chain(categories.into_iter().map(Some))
                        .collect::<Vec<_>>(),
                    move || current.get(),
                    |a| {
                        a.as_ref()
                            .map(category_label)
                            .unwrap_or_else(|| copy("All", "全部").into())
                            .into()
                    },
                    move |category| {
                        current.set(category.clone());
                        update(Self {
                            expense_category: category,
                            ..self.clone()
                        })
                    },
                ))
            }
            Metric::PersonalCost | Metric::CostPerMeal => {
                let mut names = dining::report::Snapshot::capture(span.from, span.to)
                    .ok()?
                    .onsite_names(currency);
                if let Some(name) = &self.onsite_merchant
                    && !names.contains(name)
                {
                    names.push(name.clone());
                }
                if names.is_empty() {
                    return None;
                }
                let current = signal(self.onsite_merchant.clone());
                Some(form_picker(
                    || copy("Meal source", "餐费来源"),
                    std::iter::once(None)
                        .chain(names.into_iter().map(Some))
                        .collect::<Vec<_>>(),
                    move || current.get(),
                    |v| {
                        v.map(|name| format!("{} · {name}", copy("On site", "堂食")))
                            .unwrap_or_else(|| copy("All linked meals", "全部关联餐食").into())
                            .into()
                    },
                    move |name| {
                        current.set(name.clone());
                        update(Self {
                            onsite_merchant: name,
                            ..self.clone()
                        })
                    },
                ))
            }
            _ => None,
        }
    }

    pub fn open_day(&self, day: navi_health::meal::Day) {
        let filter = match self.metric.domain() {
            Domain::Money | Domain::Assets => RecordsFocus::Transactions,
            Domain::Meal | Domain::Dining => RecordsFocus::Meal,
            Domain::Body => RecordsFocus::Weight,
            Domain::Activity if self.metric == Metric::Frequency => RecordsFocus::Event,
            Domain::Activity => RecordsFocus::Garmin,
        };
        nav::open_records_day(day, filter);
    }
}
