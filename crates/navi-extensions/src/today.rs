//! Fixed Today projection: no historical query parameters or raw domain data.

use serde::{Deserialize, Serialize};

use crate::{
    PageTab, RecordDaySpending, ReviewWearableSync, Scope, WearableDayInput,
    io::{civil, required_nullable},
    record_query::check_day_spending,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodaySummary {
    pub day: String,
    pub first_use: bool,
    pub pending_count: u32,
    pub pending_names: Vec<String>,
    #[serde(default)]
    pub receipt_count: u32,
    pub receipt_action: Option<crate::ReceiptAction>,
    #[serde(default)]
    pub statement_pending: bool,
    #[serde(default)]
    pub has_favorites: bool,
    pub review_ready: bool,
    pub account_ready: bool,
    pub ledger_present: bool,
    /// Distinct saved expense/refund transactions, across currencies and splits.
    pub spending_count: u32,
    pub spending: Vec<RecordDaySpending>,
    #[serde(deserialize_with = "required_nullable")]
    pub nutrition: Option<TodayNutrition>,
    /// The latest main meal whose usual time has passed without a record, for
    /// an owner who logs that meal regularly.
    #[serde(default)]
    pub missing_meal: Option<TodayMeal>,
    #[serde(deserialize_with = "required_nullable")]
    pub goal_kcal: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub body: Option<TodayBody>,
    pub garmin: TodayWearable,
    /// The optional monthly CNY budget's pace for today; absent without one.
    #[serde(default)]
    pub budget: Option<TodayBudget>,
}

/// Exact monthly-budget pacing, computed by the host in CNY minor units:
/// what is left before today, spread evenly over the days left (today
/// included). The allowance is negative once the month is overspent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodayBudget {
    pub monthly_minor: String,
    pub spent_before_minor: String,
    pub days_left: u32,
    pub allowance_minor: String,
    pub reserved_minor: String,
    pub paid_today_minor: String,
}

impl TodayBudget {
    /// Spread the remaining budget over the days left; floor division keeps
    /// the allowance from promising money the month does not have.
    pub fn pace(
        monthly: i128,
        spent_before: i128,
        days_left: u32,
        reserved: i128,
        paid_today: i128,
    ) -> Option<Self> {
        if reserved < 0 || paid_today < 0 || monthly <= 0 || days_left == 0 || days_left > 31 {
            return None;
        }
        let left = monthly
            .checked_sub(spent_before)?
            .checked_sub(reserved)?
            .checked_sub(paid_today)?;
        Some(Self {
            reserved_minor: reserved.to_string(),
            paid_today_minor: paid_today.to_string(),
            monthly_minor: monthly.to_string(),
            spent_before_minor: spent_before.to_string(),
            days_left,
            allowance_minor: left.div_euclid(i128::from(days_left)).to_string(),
        })
    }

    fn check(&self) -> Result<(), String> {
        let parse = |value: &str| value.parse::<i128>().ok();
        let expected = match (
            parse(&self.monthly_minor),
            parse(&self.spent_before_minor),
            parse(&self.reserved_minor),
            parse(&self.paid_today_minor),
        ) {
            (Some(monthly), Some(spent), Some(reserved), Some(paid)) => {
                Self::pace(monthly, spent, self.days_left, reserved, paid)
            }
            _ => None,
        };
        if expected.as_ref() != Some(self) {
            return Err("invalid Today budget pace".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodayMeal {
    Breakfast,
    Lunch,
    Dinner,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodayNutrition {
    pub meals: u32,
    pub kcal: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodayBody {
    pub day: String,
    pub kg: f64,
    #[serde(deserialize_with = "required_nullable")]
    pub weekly_change_kg: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub bmi: Option<f64>,
    #[serde(deserialize_with = "required_nullable")]
    pub body_fat_percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodayWearable {
    pub connected: bool,
    pub state: ReviewWearableSync,
    #[serde(deserialize_with = "required_nullable")]
    pub last_sync_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub summary: Option<WearableDayInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TodayAction {
    NewEntry,
    QuickExpense,
    /// Open the sole pending draft. If the queue changed, show the list.
    ReviewDraft,
    Records,
    DayRecords,
    Spending,
    /// Resume the current review or work through queued receipts.
    StatementImport,
    /// Open the host's statement file chooser screen without selecting a file.
    StatementFile,
    Alerts,
    ModelSettings,
    CalorieGoal,
    Body,
    LogWeight,
    FavoriteMeals,
    Review,
    Settings,
    /// Open the conversation and its photo picker at once.
    NewPhoto,
}

pub(crate) fn today_scope(scope: &Scope) -> bool {
    matches!(
        scope,
        Scope::Today
            | Scope::Page
            | Scope::Feature { .. }
            | Scope::Tab {
                tab: PageTab::Today
            }
    )
}

impl TodaySummary {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid Today origin date")?;
        if civil(&self.day) != Some(today) {
            return Err("Today summary must describe the current local day".into());
        }
        if self.receipt_action.is_some() && (self.receipt_count != 1 || self.statement_pending) {
            return Err("receipt action requires one available payment".into());
        }
        if self.pending_names.len() > 2
            || self.pending_names.len() as u32 > self.pending_count
            || self.pending_names.iter().any(|name| {
                name.trim().is_empty()
                    || name.chars().count() > 14
                    || name.chars().any(char::is_control)
            })
        {
            return Err("invalid Today pending count or bounded draft names".into());
        }
        if !check_day_spending(&self.spending)
            || (self.spending_count == 0) != self.spending.is_empty()
            || (!self.ledger_present && !self.spending.is_empty())
        {
            return Err("invalid Today spending or missing ledger".into());
        }
        if self.first_use
            && (self.ledger_present
                || self.body.is_some()
                || self.nutrition.is_some()
                || self.garmin.connected)
        {
            return Err("Today first-use state contradicts observed records".into());
        }
        if self
            .goal_kcal
            .is_some_and(|goal| !goal.is_finite() || goal <= 0.0)
        {
            return Err("invalid Today energy goal".into());
        }
        if let Some(nutrition) = &self.nutrition
            && (nutrition.meals == 0
                || [
                    nutrition.kcal,
                    nutrition.protein_g,
                    nutrition.carbs_g,
                    nutrition.fat_g,
                ]
                .into_iter()
                .any(|v| !v.is_finite() || v < 0.0))
        {
            return Err("invalid Today nutrition aggregate".into());
        }
        if let Some(body) = &self.body
            && (!civil(&body.day).is_some_and(|day| day <= today)
                || !crate::health::weight(body.kg)
                || body
                    .weekly_change_kg
                    .is_some_and(|v| !v.is_finite() || !(-380.0..=380.0).contains(&v))
                || body.bmi.is_some_and(|v| !v.is_finite() || v <= 0.0)
                || body
                    .body_fat_percent
                    .is_some_and(|v| !v.is_finite() || !(3.0..=60.0).contains(&v)))
        {
            return Err("invalid Today body observation".into());
        }
        if let Some(budget) = &self.budget {
            budget.check()?;
        }
        self.garmin.state.check()?;
        if self
            .garmin
            .last_sync_day
            .as_ref()
            .is_some_and(|day| !civil(day).is_some_and(|day| day <= today))
        {
            return Err("invalid Today Garmin last-sync date".into());
        }
        if self
            .garmin
            .summary
            .as_ref()
            .is_some_and(|summary| civil(&summary.day) != Some(today) || !summary.valid_fields())
        {
            return Err("invalid Today Garmin observation".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Command, Effect, Inputs, Interaction, Manifest, Permission, Query, QueryKind, Slot,
    };
    use serde_json::{Value, json};

    fn summary() -> TodaySummary {
        serde_json::from_value(json!({
            "day":"2026-12-06","first_use":false,"pending_count":3,"pending_names":["Lunch","Walk"],
            "review_ready":true,"account_ready":true,"ledger_present":true,"spending_count":2,
            "spending":[{"currency":"CNY","minor":"170141183460469231731687303715884105727"},{"currency":"HKD","minor":"-200"}],
            "nutrition":{"meals":2,"kcal":750,"protein_g":45,"carbs_g":90,"fat_g":25},"goal_kcal":1800,
            "body":{"day":"2026-11-30","kg":65.2,"weekly_change_kg":-0.2,"bmi":22.1,"body_fat_percent":null},
            "garmin":{"connected":true,"state":{"status":"failed","reason":"network"},"last_sync_day":"2026-12-05","summary":{"day":"2026-12-06","sleep_seconds":25000}}
        })).unwrap()
    }

    fn manifest() -> Manifest {
        Manifest::parse(r#"{"id":"today","name":"Today","version":"1.0.0","api":"4","slots":["today-cards","extension-page"],"page_tab":"today","permissions":["read-today"]}"#).unwrap()
    }

    #[test]
    fn today_budget_spreads_what_is_left_and_rejects_altered_paces() {
        for (reserve, paid, spent) in [(160_000, 0, 8650), (0, 160_000, 168_650)] {
            let pace = TodayBudget::pace(600_000, 300_000, 10, reserve, paid).unwrap();
            assert_eq!(pace.allowance_minor, "14000");
            assert_eq!(
                pace.allowance_minor.parse::<i128>().unwrap()
                    - (spent - pace.paid_today_minor.parse::<i128>().unwrap()),
                5350
            );
        }
        assert!(TodayBudget::pace(1, 0, 1, -1, 0).is_none());
        let pace = TodayBudget::pace(300_000, 100_000, 21, 0, 0).unwrap();
        assert_eq!(pace.allowance_minor, "9523");
        // Overspent months floor toward the larger debt, never a rounded promise.
        assert_eq!(
            TodayBudget::pace(100_000, 100_001, 2, 0, 0)
                .unwrap()
                .allowance_minor,
            "-1"
        );
        assert!(TodayBudget::pace(0, 0, 3, 0, 0).is_none());
        assert!(TodayBudget::pace(1, 0, 0, 0, 0).is_none());
        let mut good = summary();
        good.budget = Some(pace.clone());
        assert!(good.check("2026-12-06").is_ok());
        for changed in [
            TodayBudget {
                allowance_minor: "9524".into(),
                ..pace.clone()
            },
            TodayBudget {
                days_left: 32,
                ..pace.clone()
            },
            TodayBudget {
                monthly_minor: "x".into(),
                ..pace
            },
        ] {
            good.budget = Some(changed);
            assert!(good.check("2026-12-06").is_err());
        }
    }

    #[test]
    fn today_summary_is_current_exact_and_bounded_without_invented_observations() {
        let good = summary();
        assert!(good.check("2026-12-06").is_ok());
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, bad) in [
            ("/day", json!("2026-12-05")),
            ("/pending_names", json!(["A", "B", "C"])),
            ("/pending_names/0", json!("界".repeat(15))),
            ("/pending_names/0", json!("A\nB")),
            ("/pending_count", json!(1)),
            ("/ledger_present", json!(false)),
            ("/spending_count", json!(0)),
            ("/first_use", json!(true)),
            (
                "/spending/0/minor",
                json!("170141183460469231731687303715884105728"),
            ),
            ("/spending/0/minor", json!("01")),
            ("/spending/1/currency", json!("CNY")),
            ("/spending/1/currency", json!("EUR")),
            ("/nutrition/meals", json!(0)),
            ("/nutrition/kcal", json!(-1)),
            ("/goal_kcal", json!(0)),
            ("/body/day", json!("2026-12-07")),
            ("/body/kg", json!(19.0)),
            ("/body/bmi", json!(0)),
            ("/body/body_fat_percent", json!(61.0)),
            ("/garmin/last_sync_day", json!("2026-12-07")),
            ("/garmin/summary/day", json!("2026-12-05")),
            ("/garmin/summary/sleep_seconds", json!(90000)),
            (
                "/garmin/state",
                json!({"status":"syncing","progress":{"completed":4,"total":3}}),
            ),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<TodaySummary>(changed)
                    .unwrap()
                    .check("2026-12-06")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut missing = wire.clone();
        missing["garmin"]
            .as_object_mut()
            .unwrap()
            .remove("last_sync_day");
        assert!(serde_json::from_value::<TodaySummary>(missing).is_err());
        let mut first = good;
        first.first_use = true;
        first.ledger_present = false;
        first.spending.clear();
        first.spending_count = 0;
        first.body = None;
        first.nutrition = None;
        first.garmin.connected = false;
        first.garmin.summary = None;
        assert!(
            first.check("2026-12-06").is_ok(),
            "pending drafts are not confirmed data"
        );
        first.first_use = false;
        // Existing retained native day can have no exposed sanitized metrics.
        first.garmin.summary = Some(WearableDayInput {
            day: "2026-12-06".into(),
            ..Default::default()
        });
        assert!(first.check("2026-12-06").is_ok());
        first.pending_names.clear();
        assert!(
            first.check("2026-12-06").is_ok(),
            "photo-only drafts need not have a teaser"
        );
    }

    #[test]
    fn today_queries_and_native_actions_require_grant_scope_and_owner_action() {
        let manifest = manifest();
        let grants = [Permission::ReadToday];
        let query = Effect::Query {
            id: "today".into(),
            query: Query::TodaySummary {},
        };
        let command = Effect::Command {
            command: Command::TodayAction {
                target: TodayAction::NewEntry,
            },
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let result = Interaction::QueryResult {
            id: "today".into(),
            query: QueryKind::TodaySummary,
            value: serde_json::to_value(summary()).unwrap(),
        };
        for (scope, allowed) in [
            (Scope::Today, true),
            (Scope::Page, true),
            (
                Scope::Feature {
                    route: "detail".into(),
                    params: Default::default(),
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: PageTab::Today,
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: PageTab::Review,
                },
                false,
            ),
            (
                Scope::Tab {
                    tab: PageTab::Records,
                },
                false,
            ),
            (Scope::Settings, false),
            (
                Scope::Review {
                    from: "2026-12-01".into(),
                    to: "2026-12-06".into(),
                },
                false,
            ),
            (Scope::Account { id: "asset".into() }, false),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                query
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_ok(),
                allowed
            );
            assert_eq!(
                command
                    .check_context(&manifest, &grants, &inputs, Some(&action))
                    .is_ok(),
                allowed
            );
            assert_eq!(
                result
                    .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
                    .is_ok(),
                allowed
            );
            assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
            assert!(
                command
                    .check_context(&manifest, &grants, &inputs, None)
                    .is_err()
            );
            assert!(
                result
                    .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                    .is_err()
            );
        }
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let mut denied = manifest.clone();
        denied.permissions.clear();
        assert!(
            query
                .check_context(&denied, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            command
                .check_context(&denied, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            result
                .check(&denied, &grants, &inputs, Slot::ExtensionPage)
                .is_err()
        );
        assert_eq!(
            serde_json::to_value(&command).unwrap(),
            json!({"type":"command","command":{"type":"today-action","target":"new-entry"}})
        );
        assert!(
            serde_json::from_value::<Query>(json!({"type":"today-summary","day":"2026-12-05"}))
                .is_err()
        );
        let bad = Inputs {
            today: "2026-12-5".into(),
            ..inputs
        };
        assert!(query.check_context(&manifest, &grants, &bad, None).is_err());
        let wire: Value = serde_json::to_value(&result).unwrap();
        assert_eq!(wire["query"], "today-summary");
    }
}
