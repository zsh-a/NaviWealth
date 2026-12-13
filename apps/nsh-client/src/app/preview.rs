//! Desktop-only previews for design review: environment variables seed a
//! fresh data directory and open a page, so every state can be shown and
//! captured without a picker or a real account. Not compiled for phones.
//!
//! ```sh
//! NW_PREVIEW=account,meals,goal,weights,dark   # what to seed
//! NW_PREVIEW_BASE_URL=http://127.0.0.1:8799/v1
//! NW_PREVIEW_PHOTOS=/a.jpg:/b.jpg:/c.jpg     # photos of the seeded meals
//! NW_PREVIEW_ROUTE=assistant-photo:/meal.jpg | edit | settings | model | review | review-month | records-jump | records-day
//! NW_PREVIEW_EDITOR=1                        # open the first food once foods arrive
//! ```

use std::env;

use nsh_core::prelude::*;

use crate::{
    features::{
        finance::ledger as finance,
        health::{body_metrics, favorites, meals, wearable, weights},
        models::profile::{ModelAccount, Provider},
        settings::preferences as settings,
    },
    infrastructure::{clock, photos},
    shell::{nav, nav::Route},
};
use navi_health::{
    catalog,
    meal::{Day, Meal, MealSlot},
    nutrition::{Confidence, Food, FoodSource, Nutrients},
    recognition::Lang,
};

/// Local authoring packages use the same reviewed package installation as
/// Store packages, with fresh fixture data and all declared permissions.
/// This entry point is compiled exclusively for debug Linux test hosts.
#[cfg(all(debug_assertions, target_os = "linux"))]
pub async fn install_dev_package() -> Result<(), String> {
    use crate::{extension_host as extensions, extension_host::registry::providers};
    use navi_extensions::{Package, PageTab, Slot};
    use std::{fs, path::PathBuf};

    let Some(work) = env::var_os("NW_EXTENSION_DEV_WORK") else {
        return Ok(());
    };
    let work = PathBuf::from(work)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let dir = data_dir()
        .ok_or("Preview needs a dedicated data directory")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let mut args = env::args_os();
    let explicit = args
        .find(|arg| arg == "--data-dir")
        .and_then(|_| args.next())
        .and_then(|p| PathBuf::from(p).canonicalize().ok());
    if explicit.as_ref() != Some(&dir) || dir == work || !dir.starts_with(&work) {
        return Err(format!(
            "Extension preview requires an isolated NSH test directory; got {}",
            dir.display()
        ));
    }
    let read = |name: &str| fs::read(work.join(name)).map_err(|e| e.to_string());
    let bytes = read("module.nshpkg")?;
    let root = String::from_utf8(read("module.nshpkg.pub")?).map_err(|e| e.to_string())?;
    let package = Package::parse_with_root(&bytes, root.trim())?;
    let manifest = package.manifest.clone();
    let id = &manifest.id;

    // A fresh test DB may already contain this ID as a bundled provider.
    // Replace it only here so authors can preview a same-version edit.
    if untracked(|| extensions::get(id)).is_some() {
        extensions::uninstall(id, false)?;
    }
    let prepared = extensions::prepare_package(package).await?;
    let pairs = prepared
        .added_pairs()
        .into_iter()
        .filter(|dep| untracked(|| extensions::get(&dep.provider)).is_some())
        .map(|dep| dep.provider)
        .collect();
    let grants = prepared.added_permissions();
    extensions::commit_pairs(prepared, grants, pairs).await?;

    let placement = env::var("NW_EXTENSION_DEV_PLACEMENT").unwrap_or_else(|_| "auto".into());
    let placement = if placement == "auto" {
        if manifest.page_tab.is_some() {
            "tab"
        } else if manifest.slots.contains(&Slot::ExtensionPage) {
            "page"
        } else if manifest.slots.contains(&Slot::TodayCards)
            || manifest.slots.contains(&Slot::TodaySuggestions)
        {
            "today"
        } else if manifest.slots.contains(&Slot::ReviewSections) {
            "review"
        } else {
            "settings"
        }
    } else {
        &placement
    };
    match placement {
        "tab" => {
            let tab = manifest.page_tab.ok_or("No tab declared")?;
            providers::choose(providers::ProviderKey::tab(tab), Some(id))?;
            nav::select(match tab {
                PageTab::Today => nav::Tab::Today,
                PageTab::Records => nav::Tab::Records,
                PageTab::Assets => nav::Tab::Assets,
                PageTab::Review => nav::Tab::Review,
            });
        }
        "page" => nav::open_extension_root(id)?,
        "today"
            if manifest.slots.contains(&Slot::TodayCards)
                || manifest.slots.contains(&Slot::TodaySuggestions) =>
        {
            nav::select(nav::Tab::Today)
        }
        "review" if manifest.slots.contains(&Slot::ReviewSections) => nav::select(nav::Tab::Review),
        // Also useful for handler-only packages: this displays the actual
        // installed manifest, permissions and feature settings.
        "settings" => nav::push(Route::ExtensionDetail(id.clone())),
        _ => {
            return Err(format!(
                "Package does not declare the selected preview placement: {placement}"
            ));
        }
    }
    fs::write(work.join("installed"), id).map_err(|e| e.to_string())
}

/// Applies what the environment asks for; nothing without it.
pub fn apply() {
    let flags = env::var("NW_PREVIEW").unwrap_or_default();
    let route = env::var("NW_PREVIEW_ROUTE").ok();
    if flags.is_empty() && route.is_none() {
        return;
    }
    let has = |flag: &str| flags.split(',').any(|f| f.trim() == flag);
    {
        use navi_extensions::{Permission::*, examples};
        if has("event-review") || has("extension-upgrade") || has("events") {
            seed_optional_extension(examples::GENERAL_EVENTS, &[WriteEvents, PublishFacts]);
        }
        if has("subscription-scopes")
            || has("subscription-hook")
            || route.as_deref() == Some("extension-detail")
        {
            seed_optional_extension(examples::SUBSCRIPTIONS, &[ReadFinance, PublishFacts]);
        }
        if has("afu-wl-scale") {
            seed_optional_extension(examples::AFU_WL_SCALE, &[UseBle, WriteMeasurementDrafts]);
        }
        if has("garmin-health") {
            seed_optional_extension(
                examples::GARMIN_HEALTH,
                &[ReadHealthSeries, RunIntegration, WriteHealthObservations],
            );
            seed_garmin_health();
        }
    }
    if has("extension-upgrade") {
        seed_extension_upgrade();
    }
    if has("subscription-scopes") {
        seed_subscription_scopes();
    }
    if has("event-review") && !untracked(wearable::has_any_data) {
        let today = clock::today();
        let saved = crate::infrastructure::database::with(|c| -> rusqlite::Result<()> {
            let tx = c.unchecked_transaction()?;
            for (offset, seconds) in [(0, 25_500), (-1, 25_200), (-2, 28_800)] {
                let day = today.plus_days(offset).to_string();
                tx.execute(
                    "INSERT OR IGNORE INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
                    rusqlite::params![
                        day,
                        serde_json::json!({"day":day,"sleep_seconds":seconds}).to_string()
                    ],
                )?;
            }
            tx.commit()
        });
        if saved.is_some_and(|result| result.is_ok()) {
            wearable::load();
        }
    }
    // Through the appearance setting: the root re-applies it on every
    // change, which would undo a bare engine override.
    if has("dark") {
        settings::save_appearance(settings::Appearance::Dark);
    } else if has("light") {
        settings::save_appearance(settings::Appearance::Light);
    }
    if has("account") {
        let mut account = ModelAccount::new(if has("responses") {
            Provider::OpenAiResponses
        } else {
            Provider::Anthropic
        });
        if account.model.is_empty() {
            account.model = "preview-vision-model".into();
        }
        if let Ok(base) = env::var("NW_PREVIEW_BASE_URL") {
            account.base_url = base;
        }
        account.api_key = "sk-ant-preview-0000".into();
        let goal = has("goal").then_some(2000.0);
        let current = settings::active_model_id();
        settings::save_model_profile(current.as_deref(), &account.model, account.clone())
            .expect("preview model account");
        settings::save_goal(goal);
    }
    if has("meals") && untracked(meals::all).is_empty() {
        seed_meals();
    }
    if has("records-sticky") && untracked(finance::transactions).is_empty() {
        seed_records_sticky();
    }
    if has("finance") && untracked(finance::transactions).is_empty() {
        use navi_finance::{
            account::{Account, AccountKind, defaults},
            journal::{self, Entry, Source},
        };
        let cash = Account::new(AccountKind::Assets, "Wallet").unwrap();
        let bank = Account::new(AccountKind::Assets, "Bank").unwrap();
        let today = untracked(clock::today).0;
        for (id, day, hour, payee, amount) in [
            ("preview-lunch", today, 12, "Lunch", 3150),
            ("preview-groceries", today, 16, "Groceries", 6800),
            (
                "preview-earlier",
                today.yesterday().unwrap(),
                18,
                "Dinner",
                4250,
            ),
        ] {
            let t = journal::spend(
                Entry {
                    id: id.into(),
                    at: day.at(hour, 30, 0, 0),
                    payee: payee.into(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &cash,
                &defaults::expense("餐饮"),
                amount,
            )
            .unwrap();
            let _ = finance::save(t);
        }
        let t = journal::transfer(
            Entry {
                id: "preview-transfer".into(),
                at: today.at(9, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: Source::Manual,
            },
            &bank,
            &cash,
            20000,
        )
        .unwrap();
        let _ = finance::save(t);
    }
    if has("assets") {
        use navi_finance::{
            account::{Account, AccountKind},
            repository::BalanceCheck,
        };
        for (name, kind, actual) in [
            ("Wallet", AccountKind::Assets, 120000),
            ("Bank", AccountKind::Assets, 5234080),
            ("Credit card", AccountKind::Liabilities, -234560),
        ] {
            let a = Account::new(kind, name).unwrap();
            if !finance::accounts().contains(&a) {
                let _ = finance::create_account(a.clone());
            }
            let day = clock::today().plus_days(-20);
            let check = BalanceCheck {
                id: format!("preview-opening-{name}"),
                account: a,
                day: day.0,
                actual,
                checked_at: clock::zoned(clock::now_ms()).datetime(),
            };
            let _ = finance::confirm_balance(check, 0);
        }
    }
    if has("holdings") && finance::holdings().securities.is_empty() {
        use navi_finance::holdings::{Kind, Quote, Security, Trade};
        let name = if crate::i18n::s().lang == Lang::Zh {
            "沪深300ETF"
        } else {
            "CSI 300 ETF"
        };
        let sec = Security::new("preview-etf", name).unwrap();
        let day = clock::today().plus_days(-18);
        let opening = Trade {
            id: "preview-units".into(),
            security: sec.id.clone(),
            at: day.0.at(12, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 1_000_000_000,
            price: 4_125_000,
            amount: 0,
            fee: 0,
            cash: None,
        };
        finance::add_trade(Some(&sec), &opening).unwrap();
        if !has("unpriced") {
            finance::set_quote(&Quote {
                security: sec.id.clone(),
                day: clock::today().plus_days(-1).0,
                price: 4_380_000,
            })
            .unwrap();
        }
        if route.as_deref() == Some("closed-holdings") {
            finance::add_trade(
                None,
                &Trade {
                    id: "preview-close".into(),
                    security: sec.id,
                    at: clock::today().0.at(12, 0, 0, 0),
                    kind: Kind::Sell,
                    quantity: opening.quantity,
                    price: 4_380_000,
                    cash: Some(navi_finance::account::Account::parse("资产:Bank").unwrap()),
                    ..opening
                },
            )
            .unwrap();
        }
    }
    let preview_capture_id = if matches!(
        route.as_deref(),
        Some("assistant-ready" | "assistant-missing" | "assistant-ask")
    ) {
        use crate::features::capture::model::{Record, Status, Turn};
        use navi_finance::{
            account::{Account, defaults},
            recognition::{Kind, MoneyDraft},
        };
        let zh = Lang::from_language(locale().language()) == Lang::Zh;
        let t = |en: &'static str, cn: &'static str| if zh { cn } else { en };
        let missing = route.as_deref() == Some("assistant-missing");
        let mut draft = crate::features::capture::workflow::new();
        draft.input = if missing || route.as_deref() == Some("assistant-ask") {
            t("Lunch was 32 yuan", "午餐花了 32 元。")
        } else {
            t(
                "Lunch 32 yuan, paid from Wallet",
                "午餐花了 32 元，用钱包付的。",
            )
        }
        .into();
        draft.model = "preview-model".into();
        draft.status = Status::Ready;
        draft.records = vec![Record::Money {
            day: clock::today(),
            draft: MoneyDraft {
                kind: Kind::Expense,
                amount: Some("32.00".into()),
                currency: "CNY".into(),
                account: if missing {
                    None
                } else {
                    Some(Account::parse("资产:Wallet").unwrap())
                },
                other_account: None,
                category: Some(defaults::expense("餐饮")),
                time: None,
                payee: t("Lunch", "午餐").into(),
                note: String::new(),
            },
        }];
        // Displayable history for a staged, never automatically submitted card.
        draft.transcript = vec![
            Turn::Owner {
                text: draft.input.clone(),
                photo: false,
                images: Vec::new(),
            },
            Turn::Assistant {
                provider_output: None,
                reply: serde_json::json!({"records":[], "questions":[]}).to_string(),
                records: draft.records.len(),
                questions: Vec::new(),
            },
        ];
        if route.as_deref() == Some("assistant-ready") {
            use crate::features::capture::capture_evidence::{EvidenceSource, FieldEvidence};
            draft.evidence = vec![vec![
                FieldEvidence {
                    field: "amount".into(),
                    source: EvidenceSource::Text,
                    reason: t(
                        "Your message gives the lunch amount as 32 yuan.",
                        "你的描述里写了午餐花费 32 元。",
                    )
                    .into(),
                },
                FieldEvidence {
                    field: "category".into(),
                    source: EvidenceSource::Inferred,
                    reason: t(
                        "Lunch was categorized as dining.",
                        "模型根据午餐推断分类为餐饮。",
                    )
                    .into(),
                },
            ]];
        }
        if route.as_deref() == Some("assistant-ask") {
            let input = serde_json::json!({"questions":[{
                "id":"account", "text":t("Which account paid for lunch?", "这笔午餐从哪个账户支付？"),
                "reason":"",
                "required":true, "options":[
                    {"id":"wallet","label":t("Wallet", "钱包"),"description":""},
                    {"id":"bank","label":t("Bank card", "银行卡"),"description":""}
                ]
            }]});
            let blocks = serde_json::json!([{"type":"tool_use","id":"preview-ask","name":"ask_user","input":input}]);
            let request =
                crate::features::capture::model::AskUser::parse("preview-ask", &input, blocks)
                    .unwrap();
            draft.transcript.truncate(1);
            draft.transcript.push(Turn::AskUser { request });
        }
        // Optional unsent evidence for desktop layout review, never sent automatically.
        if let Ok(paths) = env::var("NW_PREVIEW_ASSISTANT_IMAGES") {
            for (index, path) in paths.split(':').take(4).enumerate() {
                if let Ok(source) = std::fs::read(path)
                    && let Some((bytes, _)) = photos::prepare_capture(&source)
                {
                    let name = format!("{}-preview-{index}.png", draft.id);
                    photos::keep(&name, &bytes).expect("preview image");
                    draft.attachments.push(name);
                }
            }
        }
        let id = draft.id.clone();
        crate::features::capture::workflow::put(draft).expect("preview draft");
        Some(id)
    } else {
        None
    };
    if has("favorites") && !untracked(favorites::any) {
        for meal in untracked(meals::all).iter().take(4) {
            favorites::save_from(meal).expect("preview favorite");
        }
    }
    if has("drafts") && untracked(crate::features::capture::workflow::all).is_empty() {
        seed_drafts();
    }
    if has("weights") && untracked(|| weights::latest_until(clock::today())).is_none() {
        // A month drifting down, with a few days skipped.
        let today = untracked(clock::today);
        for back in (0..30).rev().filter(|back| back % 4 != 2) {
            let kg = 74.6 - f64::from(29 - back) * 0.07 + [0.3, -0.2, 0.1, -0.1][back as usize % 4];
            weights::set(today.plus_days(-back), kg);
        }
        // Scale estimates for most weighed days, drifting down a little
        // faster than the weight itself.
        for back in (0..30).rev().filter(|back| back % 4 != 1) {
            let day = today.plus_days(-back);
            let Some(entry) = weights::on(day) else {
                continue;
            };
            let fat = 21.5 - f64::from(29 - back) * 0.05;
            body_metrics::set(
                day,
                navi_health::bodycomp::estimate(
                    entry.kg,
                    175.0,
                    33,
                    navi_health::bodycomp::Sex::Male,
                    Some(506.0),
                )
                .map(|metrics| navi_health::bodycomp::BodyMetrics {
                    body_fat_percent: fat,
                    ..metrics
                })
                .expect("the preview profile estimates"),
            );
        }
        settings::save_height(Some(175));
        if settings::birth_date().is_none() {
            settings::save_birth_date(Some(Day(jiff::civil::date(today.0.year() - 33, 1, 1))));
        }
        settings::save_sex(Some(navi_health::bodycomp::Sex::Male));
        settings::save_goal_kg(Some(72.0));
    }
    if has("multicurrency") {
        use navi_finance::{
            account::{Account, AccountKind},
            currency::{Currency, FxRate},
            holdings::{Kind, Quote, Security, Trade},
            journal::{self, Entry, Source},
        };
        let day = clock::today().0;
        let usd = Account::new_in(AccountKind::Assets, "Broker cash", Currency::USD).unwrap();
        if !finance::accounts().contains(&usd) {
            let entry = Entry {
                id: "preview-usd-cash".into(),
                at: day.at(9, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: Source::Manual,
            };
            finance::save(journal::opening(entry, &usd, 100000).unwrap()).unwrap();
            let security = Security::new_in("preview-us", "Apple", Currency::USD).unwrap();
            finance::add_trade(
                Some(&security),
                &Trade {
                    id: "preview-us-open".into(),
                    security: security.id.clone(),
                    at: day.at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 10_000_000,
                    price: 200_000_000,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
            )
            .unwrap();
            finance::set_quote(&Quote {
                security: security.id,
                day,
                price: 210_000_000,
            })
            .unwrap();
        }
        if has("fx") {
            finance::store_rates(&[FxRate {
                currency: Currency::USD,
                day,
                rate: 7_000_000,
                source: "frankfurter:ecb".into(),
            }])
            .unwrap();
            crate::features::finance::market::reload_prices().unwrap();
        }
    }
    if has("history") {
        use navi_finance::{
            catalog::{self, SecurityBinding},
            history::{self, DailyBar},
        };
        crate::infrastructure::database::with(|c| {
            let binding = SecurityBinding {
                security: "preview-etf".into(),
                market: "cn_a".into(),
                symbol: "510300".into(),
                currency: "CNY".into(),
            };
            catalog::bind(c, &binding).unwrap();
            let now = jiff::Timestamp::now();
            let day = clock::today().plus_days(-2).0;
            let first = now.checked_sub(jiff::Span::new().minutes(5)).unwrap();
            let mut bar = DailyBar {
                market: "cn_a".into(),
                symbol: "510300.SH".into(),
                currency: "CNY".into(),
                provider: "tencent:raw".into(),
                day,
                open: 4_020_000,
                high: 4_120_000,
                low: 3_990_000,
                close: 4_080_000,
                volume: Some(658140),
                fetched_at: first,
            };
            // Sample dated observations for inspecting trends in desktop previews.
            let closes = [396, 399, 397, 405, 401, 402, 409, 413, 409, 407, 410, 414];
            let usd = [
                71342, 71307, 71362, 71288, 71219, 71260, 71193, 71176, 71204, 71150, 71183, 71134,
            ];
            let dates = (3..30)
                .map(|n| clock::today().plus_days(-n).0)
                .filter(|d| d.weekday().to_monday_zero_offset() < 5)
                .take(closes.len())
                .collect::<Vec<_>>();
            let mut bars = Vec::new();
            let mut rates = Vec::new();
            for ((&date, close), rate) in dates.iter().rev().zip(closes).zip(usd) {
                let close = close * 10_000;
                bars.push(DailyBar {
                    day: date,
                    open: close,
                    high: close + 20_000,
                    low: close - 20_000,
                    close,
                    ..bar.clone()
                });
                for (currency, value) in [
                    (navi_finance::currency::Currency::USD, rate * 100),
                    (navi_finance::currency::Currency::HKD, rate * 13),
                ] {
                    rates.push(navi_finance::currency::FxRate {
                        currency,
                        day: date,
                        rate: value,
                        source: "frankfurter:ecb".into(),
                    });
                }
            }
            history::save_bars(c, &binding, &bars, now).unwrap();
            navi_finance::currency::save_rates(c, &rates).unwrap();
            history::save_bars(c, &binding, &[bar.clone()], now).unwrap();
            bar.close = 4_090_000;
            bar.fetched_at = now;
            history::save_bars(c, &binding, &[bar], now).unwrap();
        });
        finance::load().unwrap();
        crate::features::finance::valuation::capture().unwrap();
    }
    match route.as_deref() {
        Some(r) if r.starts_with("assistant-photo:") => {
            let path = r.trim_start_matches("assistant-photo:");
            if let Ok(bytes) = std::fs::read(path)
                && let Some((upload, _)) = photos::prepare_capture(&bytes)
            {
                let extension = if upload.starts_with(b"\x89PNG") {
                    "png"
                } else {
                    "jpg"
                };
                let name = format!("preview-conversation.{extension}");
                if photos::keep(&name, &upload).is_ok() {
                    let _ = crate::features::assistant::add_attachment(name);
                    nav::push(Route::Assistant);
                }
            }
        }
        Some("meal-detail") => {
            if let Some(meal) = untracked(|| meals::on(clock::today())).into_iter().next() {
                crate::features::health::ui::meal_detail::open(meal.id);
            }
        }
        Some("edit") => {
            if let Some(meal) = untracked(|| meals::on(clock::today())).into_iter().nth(1) {
                nav::push(Route::EditMeal(meal.id));
            }
        }
        Some("assistant") => nav::push(Route::Assistant),
        Some("assistant-extension") => {
            crate::features::assistant::preview_extension_proposal(|| {
                crate::shell::nav::push(crate::shell::nav::Route::Assistant)
            })
        }
        Some("assistant-ready" | "assistant-missing" | "assistant-ask") => {
            if let Some(id) = preview_capture_id {
                crate::features::assistant::ui::open_capture_session(&id)
                    .expect("preview conversation");
            }
        }
        Some("settings") => nav::push(Route::Settings),
        Some("extensions") => nav::push(Route::Extensions),
        Some("extension-detail") => nav::push(Route::ExtensionDetail("subs".into())),
        Some("model") => {
            nav::push(Route::Settings);
            nav::push(Route::ModelSettings);
        }
        Some("review" | "review-month") => nav::select(nav::Tab::Review),
        Some("records") => nav::select(nav::Tab::Records),
        Some("prices-and-rates") => nav::push(Route::PricesAndRates(None)),
        Some("statement-import") => {
            if has("subscription-hook") {
                seed_subscription_statement();
                nav::select(nav::Tab::Records);
                nav::push(Route::StatementImport);
                return;
            }
            if has("ccb-import") {
                // Desktop-only visual fixture: install/check the real sample
                // package and parse the separate representative CSV through
                // the same selected-reader boundary as the owner's picker.
                crate::infrastructure::tasks::spawn_app(async {
                    use crate::{extension_host as extensions, features::import::statement_import};
                    if extensions::get("ccb").is_none() {
                        let package = navi_extensions::Package::parse(include_bytes!(
                            "../../../../crates/navi-extensions/examples/ccb-import.nshpkg"
                        ))
                        .expect("preview signed CCB package");
                        let prepared = extensions::prepare_package(package)
                            .await
                            .expect("preview CCB contract");
                        let grants = prepared.added_permissions();
                        extensions::commit(prepared, grants)
                            .await
                            .expect("preview CCB install");
                    }
                    let reader = statement_import::readers().into_iter().find(|reader| matches!(reader, statement_import::Reader::Extension { id, .. } if id == "ccb")).expect("preview CCB reader");
                    if !statement_import::has_draft() {
                        statement_import::open_reader(
                            reader,
                            "ccb-statement.csv".into(),
                            include_bytes!(
                                "../../../../crates/navi-extensions/examples/ccb-statement.csv"
                            )
                            .to_vec(),
                        )
                        .await
                        .expect("preview CCB file");
                    }
                });
                nav::select(nav::Tab::Records);
                nav::push(Route::StatementImport);
                return;
            }
            if has("statement-review") && untracked(finance::transactions).is_empty() {
                // The same representative file as the Rust import flow. Seed a
                // real manual posting and remembered own-account mapping so
                // the native duplicate evidence is produced by the domain.
                use navi_finance::{
                    account::{Account, AccountPurpose, defaults},
                    import::Rules,
                    journal::{self, Entry, Source},
                    repository,
                    statement::Provider,
                };
                let wallet = Account::parse("资产:Wallet").unwrap();
                let credit = Account::parse("负债:Credit wallet").unwrap();
                let entry = journal::spend(
                    Entry {
                        id: "preview-import-kept".into(),
                        at: "2026-12-05T08:10:00".parse().unwrap(),
                        payee: "Kept cafe".into(),
                        note: String::new(),
                        source: Source::Manual,
                    },
                    &wallet,
                    &defaults::expense("餐饮"),
                    3150,
                )
                .unwrap();
                finance::save(entry).expect("preview import match");
                crate::infrastructure::database::with(|c| {
                    repository::create_account(c, &credit).unwrap();
                    repository::set_account_purpose(c, &credit, Some(AccountPurpose::Credit))
                        .unwrap();
                    let mut rules = Rules::default();
                    rules.remember_method(Provider::Alipay, "余额", wallet);
                    repository::save_rules(c, &rules).unwrap();
                });
                finance::load().expect("preview import accounts");
            }
            if has("statement-review") && !crate::features::import::statement_import::has_draft() {
                crate::infrastructure::tasks::spawn_app(async move {
                    crate::features::import::statement_import::open_file(
                        "statement-v5.csv".into(),
                        include_bytes!("../../tests/fixtures/statement-v5.csv").to_vec(),
                    )
                    .await
                    .expect("preview import file");
                });
            } else if let Ok(path) = env::var("NW_PREVIEW_STATEMENT")
                && let Ok(bytes) = std::fs::read(&path)
            {
                crate::infrastructure::tasks::spawn_app(async move {
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    let _ = crate::features::import::statement_import::open_file(name, bytes).await;
                });
            }
            nav::select(nav::Tab::Records);
            nav::push(Route::StatementImport);
        }
        Some("assets" | "assets-empty" | "assets-add") => nav::select(nav::Tab::Assets),
        Some("asset-history") => {
            nav::select(nav::Tab::Assets);
            nav::push(Route::AssetHistory { comparison: None });
        }
        Some("closed-holdings") => {
            nav::select(nav::Tab::Assets);
            nav::push(Route::ClosedHoldings);
        }
        Some("holdings") => nav::select(nav::Tab::Assets),
        Some("holding" | "holding-price") => {
            nav::select(nav::Tab::Assets);
            nav::push(Route::Holding("preview-etf".into()));
        }
        Some("asset-account" | "asset-balance") => {
            nav::select(nav::Tab::Assets);
            nav::push(Route::Account("资产:Wallet".into()));
        }
        Some("asset-debt-balance") => {
            nav::select(nav::Tab::Assets);
            nav::push(Route::Account("负债:Credit card".into()));
        }
        _ => {}
    }
}

/// An explicitly requested desktop-only fixture for an already-approved Store extension.
fn seed_garmin_health() {
    if untracked(wearable::has_any_data) {
        return;
    }
    let today = clock::today();
    let first = today.plus_days(-1);
    let saved = crate::infrastructure::database::with(|c| -> rusqlite::Result<()> {
        let tx = c.unchecked_transaction()?;
        for row in [
            serde_json::json!({"day":today.to_string(),"sleep_seconds":27000,"sleep_score":86,"resting_hr":54,"hrv_ms":47,"hrv_status":"BALANCED","body_battery_high":78,"steps":4310,"stress_avg":29,"burned_kcal":1810,"active_burned_kcal":410,"resting_burned_kcal":1400}),
            serde_json::json!({"day":first.to_string(),"sleep_seconds":25200,"resting_hr":52,"hrv_ms":51,"steps":6950,"burned_kcal":2040}),
        ] {
            tx.execute(
                "INSERT OR IGNORE INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
                rusqlite::params![row["day"].as_str(), row.to_string()],
            )?;
        }
        tx.commit()
    });
    if saved.is_some_and(|result| result.is_ok()) {
        wearable::load();
    }
}

fn seed_optional_extension(bytes: &[u8], grants: &[navi_extensions::Permission]) {
    use crate::{extension_host as extensions, infrastructure::database as db};
    let package = navi_extensions::Package::parse(bytes).expect("preview package");
    let id = &package.manifest.id;
    assert!(package.manifest.private_data.is_none());
    let changed = db::with(|c| -> rusqlite::Result<bool> {
        let tx = c.unchecked_transaction()?;
        let body = package.encode().expect("preview package encoding");
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO ext_packages VALUES(?1,?2)",
            rusqlite::params![id, body],
        )? > 0;
        if inserted {
            for permission in &package.manifest.permissions {
                tx.execute(
                    "INSERT INTO ext_grants VALUES(?1,?2,?3)",
                    rusqlite::params![id, permission.key(), grants.contains(permission)],
                )?;
            }
            tx.execute("INSERT INTO ext_state VALUES(?1,1)", [id])?;
        }
        tx.commit()?;
        Ok(inserted)
    })
    .expect("preview database")
    .expect("preview package install");
    if changed {
        extensions::reload();
    }
}

/// Visual fixture for the real optional version review. Only a fresh preview
/// event namespace is eligible; retained records, owner definitions or version
/// history are never overwritten by the fixture.
fn seed_extension_upgrade() {
    use crate::{extension_host as extensions, infrastructure::database as db};
    use navi_extensions::{Package, Permission, examples};
    let mut manifest = Package::parse(examples::GENERAL_EVENTS).unwrap().manifest;
    let current = manifest.version.clone();
    manifest.version = "1.0.0".into();
    manifest.owner_defined_kinds = false;
    manifest.event_review = None;
    manifest.permissions.retain(|permission| {
        !matches!(permission, Permission::ReadHealth | Permission::ModelCalls)
    });
    let old = Package::from_source(manifest, String::new())
        .unwrap()
        .encode()
        .unwrap();
    let changed = db::with(|c| -> rusqlite::Result<bool> {
        let tx = c.unchecked_transaction()?;
        let pristine: bool = tx.query_row("SELECT NOT EXISTS(SELECT 1 FROM ext_events WHERE ext='events') AND NOT EXISTS(SELECT 1 FROM ext_event_kinds WHERE ext='events') AND NOT EXISTS(SELECT 1 FROM ext_versions WHERE ext='events')", [], |r| r.get(0))?;
        if !pristine { return Ok(false); }
        let body: String = tx.query_row("SELECT body FROM ext_packages WHERE ext='events'", [], |r| r.get(0))?;
        if Package::decode(&body).map_err(|_| rusqlite::Error::InvalidQuery)?.manifest.version != current {
            return Ok(false);
        }
        let replaced = tx.execute("UPDATE ext_packages SET body=?1 WHERE ext='events'", [old])? > 0;
        if replaced {
            tx.execute("DELETE FROM ext_grants WHERE ext='events' AND permission IN ('read-health','model-calls')", [])?;
        }
        tx.commit()?;
        Ok(replaced)
    }).is_some_and(|result| result.unwrap_or(false));
    if changed {
        extensions::reload();
    }
}

fn seed_subscription_statement() {
    use crate::{
        extension_host as extensions,
        features::import::statement_import,
        infrastructure::{database as db, tasks},
    };
    use navi_finance::{
        account::{Account, defaults},
        import::Rules,
        journal::{self, Entry, Source},
        repository,
        statement::Provider,
    };
    let today = clock::today();
    if untracked(finance::transactions).is_empty() {
        let old = Account::parse("资产:Old wallet").unwrap();
        let new = Account::parse("资产:New wallet").unwrap();
        for days in [61, 31] {
            finance::save(
                journal::spend(
                    Entry {
                        id: format!("preview-sub-{days}"),
                        at: today.plus_days(-days).0.at(9, 0, 0, 0),
                        payee: "Apple Music".into(),
                        note: String::new(),
                        source: Source::Manual,
                    },
                    &old,
                    &defaults::other_expense(),
                    1100,
                )
                .unwrap(),
            )
            .expect("preview subscription");
        }
        db::with(|c| {
            repository::create_account(c, &new).unwrap();
            let mut rules = repository::rules(c).unwrap_or_else(|_| Rules::default());
            rules.remember_method(Provider::Alipay, "余额", new);
            repository::save_rules(c, &rules).unwrap();
        });
        finance::load().expect("preview account");
    }
    // The optional hook uses an explicitly granted desktop ledger fixture.
    // The hook still runs only after the real import confirmation.
    extensions::set_granted("subs", navi_extensions::Permission::ImportHook, true)
        .expect("preview hook grant");
    tasks::spawn_app(async move {
        if !statement_import::has_draft() {
            let source = format!(
                "支付宝交易记录明细\n交易时间,交易分类,交易对方,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号\n{today} 12:00:00,其他,Apple Music,购买,支出,11.00,余额,交易成功,new-1,order-one\n"
            );
            statement_import::open_file("subscription.csv".into(), source.into_bytes())
                .await
                .expect("preview statement");
        }
    });
}

fn seed_subscription_scopes() {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
    };
    if untracked(finance::transactions).is_empty() {
        let today = clock::today().0;
        let due = today.checked_add(jiff::Span::new().days(2)).unwrap();
        for (payee, account, minor, offset) in [
            ("Renewal service", "Renewal card", 3200, 0),
            ("Other subscription", "Other card", 1200, 6),
        ] {
            let own = Account::parse(&format!("资产:{account}")).unwrap();
            let expected = due.checked_add(jiff::Span::new().days(offset)).unwrap();
            for months in [1, 2] {
                let day = expected
                    .checked_sub(jiff::Span::new().months(months))
                    .unwrap();
                let entry = Entry {
                    id: format!("preview-scoped-{account}-{months}"),
                    at: day.at(9, 0, 0, 0),
                    payee: payee.into(),
                    note: String::new(),
                    source: Source::Manual,
                };
                let _ = finance::save(
                    journal::spend(entry, &own, &defaults::other_expense(), minor).unwrap(),
                );
            }
        }
        let own = Account::parse("资产:Renewal card").unwrap();
        let entry = Entry {
            id: "preview-scoped-recent".into(),
            at: today.at(10, 0, 0, 0),
            payee: "Recorded lunch".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let _ =
            finance::save(journal::spend(entry, &own, &defaults::other_expense(), 3150).unwrap());
    }
}

pub fn balance_value() -> Option<i64> {
    match env::var("NW_PREVIEW_ROUTE").as_deref() {
        Ok("asset-balance") => Some(130000),
        Ok("asset-debt-balance") => Some(-240000),
        _ => None,
    }
}

/// A ready unified draft and an interrupted one, on the seeded meals' photos.
fn seed_drafts() {
    use crate::features::capture::model::{MealImage, Record, Status, Turn};
    use navi_health::recognition::Recognition;
    let meals = untracked(meals::all);
    let today = untracked(clock::today);
    for (index, meal) in meals
        .into_iter()
        .filter(|m| m.photo.is_some())
        .take(2)
        .enumerate()
    {
        let mut draft = crate::features::capture::workflow::new();
        draft.input = meal.title.clone().unwrap_or_else(|| "Meal photo".into());
        let image = meal.photo.unwrap();
        draft.transcript.push(Turn::Owner {
            text: draft.input.clone(),
            photo: true,
            images: vec![image],
        });
        draft.status = if index == 0 {
            Status::Ready
        } else {
            Status::Failed
        };
        draft.records = vec![Record::Meal {
            day: today,
            slot: meal.slot,
            source_image: MealImage::Number(1),
            estimate: Recognition {
                title: meal.title,
                foods: if index == 0 { meal.foods } else { Vec::new() },
                skipped: 0,
            },
        }];
        crate::features::capture::workflow::put(draft).expect("preview draft");
    }
}

/// Opens a saved transaction detail or the Records calendar after Home mounts.
pub fn home_opened(finance: Signal<Option<String>>) {
    match env::var("NW_PREVIEW_ROUTE").as_deref() {
        Ok("transaction") => {
            set_timeout(std::time::Duration::from_millis(600), move || {
                finance.set(Some("preview-lunch".into()));
            });
        }
        Ok("records-day") => {
            nav::select(nav::Tab::Records);
            let day = untracked(clock::today).plus_days(-1);
            set_timeout(std::time::Duration::from_millis(600), move || {
                nav::open_records_day(day, nav::RecordsFocus::All)
            });
        }
        Ok("records-jump") => {
            nav::select(nav::Tab::Records);
            set_timeout(std::time::Duration::from_millis(600), move || {
                let day = clock::today().to_string();
                let _ = crate::shell::records_jump::open(
                    "records-overview",
                    &navi_extensions::Scope::Tab {
                        tab: navi_extensions::PageTab::Records,
                    },
                    &day,
                    navi_extensions::RecordFocus::All,
                    true,
                    || true,
                );
            });
        }
        _ => {}
    }
}

/// Whether to open the first food's editor once foods arrive.
pub fn wants_editor() -> bool {
    env::var("NW_PREVIEW_EDITOR").is_ok()
}

fn at(day: Day, hour: i8, minute: i8) -> i64 {
    day.0
        .at(hour, minute, 0, 0)
        .to_zoned_datetime(clock::zone())
        .map(|time| time.timestamp().as_millisecond())
        .unwrap_or_else(|_| clock::now_ms())
}

fn food(name: &str, grams: f64, per_100g: Nutrients, source: FoodSource) -> Food {
    Food {
        id: meals::new_food_id(),
        name: name.to_owned(),
        grams,
        per_100g,
        source,
        confidence: None,
        estimated_grams: Some(grams),
    }
}

fn catalog_food(id: &str, name: &str, grams: f64) -> Food {
    let record = catalog::by_id(id).expect("a catalog id");
    food(
        name,
        grams,
        record.per_100g,
        FoodSource::Catalog {
            fdc_id: id.to_owned(),
        },
    )
}

/// Dense real ledger rows exercise sticky headers and the measured list
/// window, plus an intervening collapsed body-only span.
fn seed_records_sticky() {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
    };
    let today = clock::today();
    let wallet = Account::parse("资产:Wallet").unwrap();
    for (back, count, label) in [(0, 18, "Today"), (1, 12, "Yesterday"), (4, 8, "Earlier")] {
        let day = today.plus_days(-back);
        for i in 0..count {
            let entry = Entry {
                id: format!("preview-sticky-{back}-{i}"),
                at: day.0.at(8 + i / 2, i % 2 * 30, 0, 0),
                payee: format!("{label} purchase {:02}", i + 1),
                note: String::new(),
                source: Source::Manual,
            };
            finance::save(
                journal::spend(entry, &wallet, &defaults::other_expense(), 1000).unwrap(),
            )
            .expect("preview timeline entry");
        }
    }
    for (back, kg) in [(0, 70.0), (2, 70.3), (3, 70.4)] {
        assert!(weights::set(today.plus_days(-back), kg));
    }
}

fn seed_meals() {
    let zh = Lang::from_language(locale().language()) == Lang::Zh;
    let t = |en: &'static str, cn: &'static str| if zh { cn } else { en };
    let today = untracked(clock::today);
    let photo_paths: Vec<String> = env::var("NW_PREVIEW_PHOTOS")
        .map(|list| list.split(':').map(str::to_owned).collect())
        .unwrap_or_default();
    let photo = |index: usize, id: &str| -> Option<String> {
        let bytes = std::fs::read(photo_paths.get(index)?).ok()?;
        let (_, keep) = photos::prepare(&bytes)?;
        let name = format!("{id}.jpg");
        photos::keep(&name, &keep).ok()?;
        Some(name)
    };
    let mut noodles = food(
        t("Beef noodle soup", "红烧牛肉面"),
        520.0,
        Nutrients::new(95.0, 5.8, 11.5, 2.9),
        FoodSource::Estimate,
    );
    noodles.confidence = Some(Confidence::Medium);
    let seeded = [
        (
            today,
            8,
            10,
            MealSlot::Breakfast,
            t("Banana oatmeal", "香蕉燕麦粥"),
            vec![
                food(
                    t("Oatmeal, cooked", "燕麦粥"),
                    240.0,
                    Nutrients::new(71.0, 2.5, 12.0, 1.5),
                    FoodSource::Estimate,
                ),
                catalog_food("173944", t("Banana", "香蕉"), 110.0),
                catalog_food("171265", t("Whole milk", "全脂牛奶"), 180.0),
            ],
            Some(1),
        ),
        (
            today,
            12,
            35,
            MealSlot::Lunch,
            t("Beef noodle soup", "红烧牛肉面"),
            vec![
                noodles,
                food(
                    t("Marinated egg", "卤蛋"),
                    50.0,
                    Nutrients::new(155.0, 12.6, 1.1, 10.6),
                    FoodSource::Estimate,
                ),
            ],
            Some(0),
        ),
        (
            today.plus_days(-1),
            19,
            5,
            MealSlot::Dinner,
            t("Curry chicken with rice", "咖喱鸡饭"),
            vec![
                food(
                    t("Curry chicken", "咖喱鸡"),
                    220.0,
                    Nutrients::new(150.0, 13.0, 6.0, 8.0),
                    FoodSource::Estimate,
                ),
                catalog_food("168878", t("White rice", "白米饭"), 200.0),
            ],
            Some(2),
        ),
    ];
    for (day, hour, minute, slot, title, foods, photo_index) in seeded {
        let id = meals::new_meal_id();
        let photo = photo_index.and_then(|index| photo(index, &id));
        meals::save(Meal {
            id,
            day,
            logged_at_ms: at(day, hour, minute),
            slot,
            title: Some(title.to_owned()),
            foods,
            photo,
            model: Some("claude-opus-5-5".into()),
            prompt_version: None,
            extension_origin: None,
        })
        .expect("preview meal");
    }
}
