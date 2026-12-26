//! Native destinations for typed host actions. Callers validate scope before dispatch.
use super::nav::{self, Route};
use crate::{
    extension_host::EventRecord,
    features::finance::ui::{assets, holdings, transactions::Transfer},
    infrastructure::clock,
};
use navi_extensions::{RecordAction, RecordRef, RecordType, TodayAction};
use navi_finance::account::Account;

pub(crate) enum Open {
    Event(Box<EventRecord>),
    NewAsset,
    NewAccount,
    Trade(String, navi_finance::holdings::Kind),
    BodyProfile,
}

impl Open {
    pub(crate) fn present(self) {
        match self {
            Self::Event(record) => {
                crate::features::extensions::ui::extension_surfaces::event_detail(*record)
            }
            Self::NewAsset => assets::ask_to_add(),
            Self::NewAccount => assets::open_create_account(),
            Self::Trade(id, kind) => holdings::open_add_trade(id, kind),
            Self::BodyProfile => crate::features::settings::ui::body::open_body_profile(),
        }
    }
}

pub(crate) fn transfer(source: Option<Account>) {
    if crate::features::finance::ledger::active_accounts()
        .iter()
        .filter(|a| a.is_cash())
        .count()
        < 2
    {
        crate::ui::toast::show_toast(
            crate::i18n::catalog::copy(
                "Create a second account to record a transfer.",
                "请先新建另一个账户再转账。",
            ),
            Some((
                crate::i18n::catalog::copy("New account", "新建账户").into(),
                std::rc::Rc::new(assets::open_create_account),
            )),
        );
        return;
    }
    super::presentation::present(super::presentation::Task::Transfer(Transfer::From(source)));
}

pub(crate) fn transfer_into(account: Account, minor: Option<i64>) {
    super::presentation::present(super::presentation::Task::Transfer(Transfer::Into {
        account,
        minor,
    }));
}

pub(crate) fn record_for_account(account: Account) -> Result<(), String> {
    if account.kind() == navi_finance::account::AccountKind::Liabilities {
        crate::features::finance::ui::assets::open_repay_account(account);
    } else {
        crate::features::assistant::ui::ask_context(
            format!("{} ", account.name()),
            crate::features::assistant::studio::Lens::object(
                "account",
                account.name().into(),
                account.to_string(),
            ),
        )?;
    }
    Ok(())
}
/// Fixed-purpose Today actions reuse the native workflow owners. No script
/// supplies dates, credentials, amounts or commits a record.
pub(crate) fn today_action(target: TodayAction) -> Result<(), String> {
    let day = clock::today();
    match target {
        TodayAction::QuickExpense => {
            crate::shell::presentation::present(crate::shell::presentation::Task::QuickExpense(day))
        }
        TodayAction::NewEntry => {
            crate::features::assistant::ui::open_to(crate::features::assistant::ui::Opening::Type)
        }
        TodayAction::StatementImport => nav::push(Route::ReceiptReview),
        TodayAction::StatementFile => nav::push(Route::StatementImport),
        TodayAction::Alerts => crate::features::reminders::ui::open(),
        TodayAction::ModelSettings => nav::push(Route::ModelSettings),
        TodayAction::ReviewDraft => {
            let single = crate::features::capture::workflow::project(|drafts| match drafts {
                [draft] => Some(draft.id.clone()),
                _ => None,
            });
            if let Some(id) = single {
                crate::features::assistant::ui::open_capture_session(&id)?;
            } else {
                return today_action(TodayAction::Records);
            }
        }
        TodayAction::Records => {
            nav::truncate(0);
            nav::select(nav::Tab::Records);
            nav::retap(nav::Tab::Records);
        }
        TodayAction::DayRecords => nav::open_records_day(day, nav::RecordFocus::All),
        TodayAction::Spending => {
            nav::open_records_day(day, nav::RecordFocus::Transaction);
        }
        TodayAction::CalorieGoal => {
            crate::shell::presentation::present(crate::shell::presentation::Task::Goal)
        }
        TodayAction::Body => {
            let day = crate::features::review::today_projection::latest_body_day(day)
                .ok_or("No recorded weight to open")?
                .to_string();
            crate::shell::record_actions::perform(
                &RecordRef {
                    kind: RecordType::Weight,
                    id: day.clone(),
                    day,
                },
                RecordAction::Open,
            )?;
        }
        TodayAction::LogWeight => crate::features::health::ui::today::log_weight(),
        TodayAction::FavoriteMeals => {
            crate::shell::presentation::present(crate::shell::presentation::Task::FavoriteMeals)
        }
        TodayAction::Review => {
            nav::truncate(0);
            nav::select(nav::Tab::Review);
        }
        TodayAction::Settings => nav::push(Route::Settings),
        TodayAction::NewPhoto => {
            crate::features::assistant::ui::open_to(crate::features::assistant::ui::Opening::Photos)
        }
    }
    Ok(())
}
