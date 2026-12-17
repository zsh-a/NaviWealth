//! Review readings remain a host-owned native workflow. Scripts only see
//! saved fact-filled display rows and actionable identities, never calculation
//! lines, prompts, raw replies or the owner's configured model credentials.
use super::{Periods, ReviewSnapshot, currency, selection_period, span};
use crate::{
    extension_host as extensions,
    features::{
        review::{
            notes,
            reading::Reading,
            review_context, review_facts, review_reading,
            review_reading::{Fact, Status},
            ui::review_reading as reading_ui,
        },
        settings::preferences as settings,
    },
    i18n::{catalog::copy, s},
    infrastructure::clock,
    shell::{nav, nav::Route},
    ui::toast::show_toast,
};
use navi_extensions::{
    Manifest, Page, PageRequest, ReviewPeriod, ReviewReadingDetail, ReviewReadingFollowUp,
    ReviewReadingRow, ReviewReadingStatus, ReviewReadingTarget, ReviewReadingTextRole,
    ReviewSection, ReviewSelection,
};
use nsh_core::{platform::Lifecycle, prelude::*};
use std::collections::HashMap;

#[derive(Clone, PartialEq)]
pub(super) struct ReadingSnapshot {
    statuses: HashMap<String, Status>,
    has_data: bool,
    model_ready: bool,
    // Dependency-only fingerprint: a newly settled or revoked fact provider
    // must invalidate the accepted reading status, including Preparing.
    fact_state: Vec<extensions::ReadingFactState>,
    selected: Option<SelectedReading>,
}
#[derive(Clone, PartialEq)]
struct SelectedReading {
    key: String,
    status: Option<Status>,
    pending: bool,
}

impl ReadingSnapshot {
    pub(super) fn current(selection: Option<(ReviewSelection, &Periods)>) -> Self {
        let selected = selection.map(|(selection, periods)| {
            let key = review_context::key(selection_period(selection), &periods.days);
            SelectedReading {
                status: review_reading::cached(&key),
                pending: review_facts::pending(&periods.days),
                key,
            }
        });
        Self {
            statuses: if selected.is_some() {
                HashMap::new()
            } else {
                review_reading::snapshot()
            },
            has_data: review_context::has_review_data(),
            model_ready: settings::ready_account().is_some(),
            fact_state: extensions::reading_fact_state(),
            selected,
        }
    }

    pub(super) async fn prepare_native(&mut self) -> Result<(), String> {
        if let Some(selected) = self.selected.as_mut()
            && selected.status.is_none()
            && self.has_data
        {
            let key = selected.key.clone();
            // The lazily-created table may not exist yet. As with the old
            // read-only lookup, an absent/unreadable row means no saved reading.
            let status = crate::infrastructure::database::read(move |c| {
                Ok(review_reading::stored_in(c, &key).unwrap_or_default())
            })
            .await?;
            selected.status = Some(status.unwrap_or(Status::Idle));
        }
        Ok(())
    }

    fn status(&self, key: &str) -> Status {
        let status = self
            .statuses
            .get(key)
            .cloned()
            .or_else(|| review_reading::stored(key))
            .unwrap_or(Status::Idle);
        review_reading::effective(status, self.model_ready)
    }
}

fn display_chars(value: &str) -> impl Iterator<Item = char> + '_ {
    value
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\r' | '\n' | '\t'))
}
fn display(value: &str, max: usize) -> String {
    display_chars(value).take(max).collect()
}

fn text_rows(rows: &mut Vec<ReviewReadingRow>, role: ReviewReadingTextRole, value: &str) {
    let mut chars = display_chars(value).peekable();
    while chars.peek().is_some() {
        let text = chars.by_ref().take(160).collect();
        rows.push(ReviewReadingRow::Text { role, text });
    }
}

fn follow_up(reading: &Reading, kind: ReviewReadingFollowUp, index: u8) -> Option<String> {
    let original = match kind {
        ReviewReadingFollowUp::Highlight => {
            reading.highlights.get(usize::from(index))?.ask.as_deref()?
        }
        ReviewReadingFollowUp::Question => reading.questions.get(usize::from(index))?.as_str(),
    };
    let question = display(original, 400);
    (!question.trim().is_empty()).then_some(question)
}

fn done_rows(reading: &Reading, facts: &[Fact]) -> Result<Vec<ReviewReadingRow>, String> {
    let mut rows = Vec::new();
    text_rows(
        &mut rows,
        ReviewReadingTextRole::Body,
        &review_context::joined(&reading.text, facts),
    );
    for id in reading.cited() {
        let fact = facts
            .iter()
            .find(|fact| fact.id == id)
            .ok_or("retained reading has an unknown cited fact")?;
        if id.is_empty() || id.chars().count() > 128 || id.chars().any(char::is_control) {
            return Err("invalid retained reading fact identity".into());
        }
        rows.push(ReviewReadingRow::Fact {
            id,
            label: display(&fact.label, 400),
            value: display(&fact.value, 400),
        });
    }
    for (index, highlight) in reading.highlights.iter().enumerate() {
        text_rows(
            &mut rows,
            ReviewReadingTextRole::Highlight,
            &review_context::joined(&highlight.claim, facts),
        );
        text_rows(&mut rows, ReviewReadingTextRole::Note, &highlight.note);
        if let Some(question) = follow_up(reading, ReviewReadingFollowUp::Highlight, index as u8) {
            rows.push(ReviewReadingRow::FollowUp {
                kind: ReviewReadingFollowUp::Highlight,
                index: index as u8,
                question,
            });
        }
    }
    for (index, _) in reading.questions.iter().enumerate() {
        if let Some(question) = follow_up(reading, ReviewReadingFollowUp::Question, index as u8) {
            rows.push(ReviewReadingRow::FollowUp {
                kind: ReviewReadingFollowUp::Question,
                index: index as u8,
                question,
            });
        }
    }
    Ok(rows)
}

fn project_status(
    status: Status,
    pending: bool,
    page: &PageRequest,
) -> Result<ReviewReadingStatus, String> {
    Ok(match status {
        Status::Idle if pending => ReviewReadingStatus::Preparing,
        Status::Idle => ReviewReadingStatus::Idle,
        Status::Running => ReviewReadingStatus::Running,
        Status::Failed {
            title,
            detail,
            code,
            setup,
        } => ReviewReadingStatus::Failed {
            title: display(&title, 160),
            detail: display(&detail, 800),
            code: display(&code, 80),
            setup,
        },
        Status::Done { reading, facts, by } => {
            let rows = done_rows(&reading, &facts)?;
            let total = u32::try_from(rows.len()).map_err(|_| "too many Review reading rows")?;
            ReviewReadingStatus::Done {
                by: display(&by, 200),
                page: Page {
                    offset: page.offset,
                    limit: page.limit,
                    total,
                    items: rows
                        .into_iter()
                        .skip(page.offset as usize)
                        .take(usize::from(page.limit))
                        .collect(),
                },
            }
        }
    })
}

impl ReviewSnapshot {
    pub(in crate::extension_host::effects) fn reading_detail(
        &self,
        selection: ReviewSelection,
        page: &PageRequest,
    ) -> Result<ReviewReadingDetail, String> {
        page.check()?;
        let reading = self
            .reading
            .as_ref()
            .ok_or("review reading details are not declared")?;
        let periods = Periods::new(selection, self.today, self.week_start);
        let status = if !reading.has_data {
            ReviewReadingStatus::Empty
        } else if selection.period == ReviewPeriod::Week && selection.back == 0 {
            ReviewReadingStatus::InProgress
        } else {
            let key = review_context::key(selection_period(selection), &periods.days);
            if let Some(selected) = reading
                .selected
                .as_ref()
                .filter(|selected| selected.key == key)
            {
                project_status(
                    review_reading::effective(
                        selected.status.clone().unwrap_or(Status::Idle),
                        reading.model_ready,
                    ),
                    selected.pending,
                    page,
                )?
            } else {
                // Legacy synchronous snapshot callers know no exact period.
                project_status(
                    reading.status(&key),
                    review_facts::pending(&periods.days),
                    page,
                )?
            }
        };
        Ok(ReviewReadingDetail {
            selection,
            current: span(periods.current.0, periods.current.1),
            previous: span(periods.previous.0, periods.previous.1),
            previous_full: span(periods.previous_full.0, periods.previous_full.1),
            status,
        })
    }
}

pub(in crate::extension_host::effects) fn reading_target(
    manifest: &Manifest,
    selection: ReviewSelection,
    target: &ReviewReadingTarget,
    active: impl Fn() -> bool + 'static,
) -> Result<(), String> {
    let spec = manifest
        .inputs
        .review
        .as_ref()
        .ok_or("review reading details are not declared")?;
    spec.check_selection(&selection)?;
    spec.check_reading_details()?;
    if !active() || lifecycle() != Lifecycle::Active {
        return Err("review reading page is no longer active".into());
    }
    let periods = Periods::new(selection, clock::today(), s().week_start());
    let period = selection_period(selection);
    let key = review_context::key(period, &periods.days);
    let context = review_context::Context::selected(
        period,
        &periods.days,
        &periods.previous_days,
        currency(selection.currency),
    );
    use ReviewReadingTarget as Target;
    // Asking and account settings remain native owner workflows, even when
    // the period is empty or this week's reading is still in progress.
    match target {
        Target::Ask { question } => {
            if question.trim().is_empty()
                || question.trim() != question
                || question.chars().count() > 400
            {
                return Err("invalid review question".into());
            }
            if let Some(note) = navi_extensions::review_note_text(question) {
                spec.check_section(ReviewSection::Notes)?;
                let note = note.replace(['\n', '\r'], " ");
                if !notes::valid(&note) {
                    return Err("invalid review note".into());
                }
                let day = periods.current.1;
                let previous = notes::between(day, day).pop().map(|(_, line)| line);
                let description = match &previous {
                    Some(line) => format!(
                        "{} ({day})\n\n{}\n{line}\n\n{}\n{note}",
                        s().long_date(day),
                        copy("Replace this saved note:", "替换这条已保存的备注："),
                        copy("With:", "替换为："),
                    ),
                    None => format!("{} ({day})\n\n{note}", s().long_date(day)),
                };
                let answer = nsh_base::alert_dialog()
                    .title(copy("Keep this Review note?", "保存这条回顾备注？"))
                    .description(description)
                    .cancel("cancel", s().cancel)
                    .action("save", copy("Save note", "保存备注"))
                    .show();
                spawn(async move {
                    if answer
                        .await
                        .is_ok_and(|answer| answer.action.as_deref() == Some("save"))
                        && active()
                        && lifecycle() == Lifecycle::Active
                        && Periods::new(selection, clock::today(), s().week_start())
                            .current
                            .1
                            == day
                    {
                        if notes::between(day, day).pop().map(|(_, line)| line) != previous {
                            show_toast(
                                copy(
                                    "The note changed. Review it again.",
                                    "备注已变更，请重新确认。",
                                ),
                                None,
                            );
                            return;
                        }
                        if notes::set(day, &note) {
                            show_toast(copy("Noted for this period", "已记下这句观察"), None);
                        } else {
                            show_toast(copy("Could not keep the note", "无法保存这句备注"), None);
                        }
                    }
                });
                return Ok(());
            }
            return reading_ui::ask_question(context, question);
        }
        Target::ModelSettings => {
            if settings::ready_account().is_none()
                || matches!(
                    review_reading::status(&key),
                    Status::Failed { setup: true, .. }
                )
            {
                nav::push(Route::ModelSettings);
                return Ok(());
            }
            return Err("review model setup is no longer required".into());
        }
        _ => {}
    }
    if !review_context::has_review_data()
        || (selection.period == ReviewPeriod::Week && selection.back == 0)
    {
        return Err("review reading is not available for this period".into());
    }
    let status = review_reading::status(&key);
    match target {
        Target::Generate => {
            if matches!(status, Status::Running | Status::Failed { setup: true, .. }) {
                return Err("review reading cannot generate now".into());
            }
            if review_facts::pending(&periods.days) {
                return Err("review reading facts are still preparing".into());
            }
            let facts = review_facts::facts(
                period,
                &periods.days,
                &periods.previous_days,
                currency(selection.currency),
            );
            let expected = facts.clone();
            let label = review_context::name(period, &periods.days);
            let expected_label = label.clone();
            let expected_key = key.clone();
            // Consent covers this exact native data. Recheck provider
            // readiness/facts independently of the originating page lease.
            reading_ui::start_guarded(key, label, facts, move || {
                if !active()
                    || !review_context::has_review_data()
                    || lifecycle() != Lifecycle::Active
                {
                    return false;
                }
                let current = Periods::new(selection, clock::today(), s().week_start());
                if current.current != periods.current
                    || current.previous != periods.previous
                    || current.previous_full != periods.previous_full
                    || review_context::name(period, &current.days) != expected_label
                    || review_reading::status(&expected_key) != status
                    || review_facts::pending(&current.days)
                {
                    return false;
                }
                review_facts::facts(
                    period,
                    &current.days,
                    &current.previous_days,
                    currency(selection.currency),
                ) == expected
            })
        }
        Target::Stop => {
            if !matches!(status, Status::Running) {
                return Err("review reading is not running".into());
            }
            review_reading::stop(&key);
            Ok(())
        }
        Target::Fact { id } => {
            let Status::Done { reading, facts, .. } = status else {
                return Err("review reading is no longer saved".into());
            };
            if !reading.cited().contains(id) {
                return Err("review reading did not cite this fact".into());
            }
            let fact = facts
                .iter()
                .find(|fact| fact.id == *id)
                .ok_or("review reading fact is no longer saved")?;
            reading_ui::show_fact(fact);
            Ok(())
        }
        Target::FollowUp { kind, index } => {
            let Status::Done { reading, .. } = status else {
                return Err("review reading is no longer saved".into());
            };
            let question =
                follow_up(&reading, *kind, *index).ok_or("review follow-up is no longer saved")?;
            reading_ui::ask_question(context, &question)
        }
        Target::Ask { .. } | Target::ModelSettings => unreachable!("handled native owner workflow"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::review::reading::{Highlight, Segment};
    use navi_extensions::ReviewCurrency;

    fn reading_fixture() -> (Reading, Vec<Fact>) {
        let text = "长期观察".repeat(88);
        let reading = Reading {
            text: vec![
                Segment::Text(format!("{text}\n\0")),
                Segment::Fact("spend".into()),
            ],
            highlights: vec![
                Highlight {
                    claim: vec![Segment::Text("A small observation".into())],
                    note: "Keep watching.".into(),
                    ask: None,
                },
                Highlight {
                    claim: vec![Segment::Fact("weight".into())],
                    note: "A second observation".into(),
                    ask: Some("Why this change?".into()),
                },
            ],
            questions: vec!["What next?".into()],
        };
        let facts = vec![
            Fact {
                id: "spend".into(),
                label: "Spending".into(),
                value: "CNY 123.45".into(),
                lines: vec!["Private calculation details".into()],
            },
            Fact {
                id: "weight".into(),
                label: "Weight".into(),
                value: "72.5 kg".into(),
                lines: vec!["Private source row".into()],
            },
            Fact {
                id: "uncited".into(),
                label: "Uncited".into(),
                value: "100".into(),
                lines: Vec::new(),
            },
        ];
        (reading, facts)
    }

    #[test]
    fn reading_projection_chunks_full_fact_filled_text_and_keeps_original_question_indices() {
        let (reading, facts) = reading_fixture();
        let rows = done_rows(&reading, &facts).unwrap();
        let body = rows
            .iter()
            .filter_map(|row| match row {
                ReviewReadingRow::Text {
                    role: ReviewReadingTextRole::Body,
                    text,
                } => {
                    assert!(!text.is_empty() && text.chars().count() <= 160);
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect::<String>();
        assert_eq!(
            body,
            review_context::joined(&reading.text, &facts).replace('\0', "")
        );
        let cited = rows
            .iter()
            .filter_map(|row| match row {
                ReviewReadingRow::Fact { id, .. } => Some(id.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(cited, ["spend", "weight"]);
        assert!(
            rows.iter()
                .any(|row| matches!(row,ReviewReadingRow::FollowUp {
            kind:ReviewReadingFollowUp::Highlight,index:1,question
        } if question=="Why this change?"))
        );
        assert!(follow_up(&reading, ReviewReadingFollowUp::Highlight, 0).is_none());
        let wire = serde_json::to_string(&rows).unwrap();
        assert!(!wire.contains("Private calculation details"));
        assert!(!wire.contains("Private source row"));
        assert!(!wire.contains("uncited"));
        let status = Status::Done {
            reading,
            facts,
            by: "fixture-model".into(),
        };
        let mut all = Vec::new();
        for offset in (0..rows.len() as u32).step_by(2) {
            let ReviewReadingStatus::Done { page, .. } =
                project_status(status.clone(), false, &PageRequest { offset, limit: 2 }).unwrap()
            else {
                panic!("expected saved reading")
            };
            assert_eq!(page.total, rows.len() as u32);
            all.extend(page.items);
        }
        assert_eq!(rows, all);
        assert_eq!(
            project_status(
                Status::Idle,
                true,
                &PageRequest {
                    offset: 0,
                    limit: 16
                }
            )
            .unwrap(),
            ReviewReadingStatus::Preparing
        );
    }

    #[test]
    fn reading_status_snapshot_selects_saved_data_without_warming_cache_and_reacts_to_setup() {
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        #[component]
        fn Probe() -> impl IntoElement {
            crate::infrastructure::database::open().unwrap();
            let manifest=Manifest::parse(r#"{"id":"reading-test","name":"Reading","version":"1","api":"4","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance","health","events"],"reading_details":true}}}"#).unwrap();
            let selection = ReviewSelection {
                period: ReviewPeriod::Month,
                back: 1,
                currency: ReviewCurrency::Cny,
            };
            let page = PageRequest {
                offset: 0,
                limit: 16,
            };
            let snapshot = || super::super::snapshot(&manifest).unwrap();
            assert_eq!(
                snapshot().reading_detail(selection, &page).unwrap().status,
                ReviewReadingStatus::Empty
            );
            assert!(crate::features::health::weights::set(clock::today(), 72.0));
            assert_eq!(
                snapshot().reading_detail(selection, &page).unwrap().status,
                ReviewReadingStatus::Idle
            );
            assert_eq!(
                snapshot()
                    .reading_detail(
                        ReviewSelection {
                            period: ReviewPeriod::Week,
                            back: 0,
                            ..selection
                        },
                        &page
                    )
                    .unwrap()
                    .status,
                ReviewReadingStatus::InProgress
            );
            assert!(review_reading::snapshot().is_empty());
            let (reading, facts) = reading_fixture();
            let periods = Periods::new(selection, clock::today(), s().week_start());
            let key = review_context::key(selection_period(selection), &periods.days);
            let body = serde_json::to_string(&reading).unwrap();
            let facts = serde_json::to_string(&facts).unwrap();
            crate::infrastructure::database::with(|connection| {
                connection.execute("CREATE TABLE IF NOT EXISTS review_readings (period TEXT PRIMARY KEY, body TEXT NOT NULL, facts TEXT NOT NULL, by TEXT NOT NULL, created_at_ms INTEGER NOT NULL)",[]).unwrap();
                connection.execute("INSERT INTO review_readings(period,body,facts,by,created_at_ms) VALUES(?1,?2,?3,?4,?5)",rusqlite::params![key,body,facts,"saved-model",1]).unwrap();
            }).unwrap();
            let detail = snapshot().reading_detail(selection, &page).unwrap();
            detail
                .check(&manifest, &clock::today().to_string())
                .unwrap();
            assert!(matches!(detail.status,ReviewReadingStatus::Done{by,..} if by=="saved-model"));
            assert!(
                review_reading::snapshot().is_empty(),
                "extension reads do not warm the cache"
            );
            assert!(
                reading_target(
                    &manifest,
                    selection,
                    &ReviewReadingTarget::Fact {
                        id: "uncited".into()
                    },
                    || true
                )
                .is_err()
            );
            assert!(
                reading_target(
                    &manifest,
                    selection,
                    &ReviewReadingTarget::FollowUp {
                        kind: ReviewReadingFollowUp::Highlight,
                        index: 0
                    },
                    || true
                )
                .is_err()
            );
            assert!(
                reading_target(
                    &manifest,
                    selection,
                    &ReviewReadingTarget::Ask {
                        question: "Note: blocked".into()
                    },
                    || true
                )
                .is_err()
            );
            assert!(
                reading_target(&manifest, selection, &ReviewReadingTarget::Generate, || {
                    false
                })
                .is_err()
            );
            let idle = ReviewSelection {
                back: 2,
                ..selection
            };
            assert!(
                reading_target(&manifest, idle, &ReviewReadingTarget::Generate, || true).is_ok()
            );
            assert!(matches!(
                snapshot().reading_detail(idle, &page).unwrap().status,
                ReviewReadingStatus::Failed { setup: true, .. }
            ));
            let failed = snapshot();
            let account = crate::features::models::profile::ModelAccount {
                provider: crate::features::models::profile::Provider::OpenAiCompatible,
                base_url: "https://example.test/v1".into(),
                model: "fixture-model".into(),
                context_window: None,
                api_key: String::new(),
            };
            settings::save_model_profile(None, "fixture-model", account).unwrap();
            let ready = snapshot();
            assert!(failed != ready);
            assert_eq!(
                ready.reading_detail(idle, &page).unwrap().status,
                ReviewReadingStatus::Idle
            );
            text("Review reading projection and model setup checked")
        }
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Review reading projection and model setup checked")
            .unwrap();
    }
}
