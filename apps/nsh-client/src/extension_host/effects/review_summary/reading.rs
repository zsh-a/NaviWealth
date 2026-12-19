//! Review readings remain a host-owned native workflow. Scripts only see
//! saved fact-filled display rows and actionable identities, never calculation
//! lines, prompts, raw replies or the owner's configured model credentials.
use super::{Periods, ReviewSnapshot, currency, selection_period, span};
use crate::{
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
    Manifest, Page, PageRequest, ReviewReadingDetail, ReviewReadingFollowUp, ReviewReadingRow,
    ReviewReadingStatus, ReviewReadingTarget, ReviewReadingTextRole, ReviewSection,
    ReviewSelection,
};
use nsh_core::{platform::Lifecycle, prelude::*};

#[derive(Clone, PartialEq)]
pub(super) struct ReadingSnapshot {
    has_data: bool,
    selection: ReviewSelection,
    status: Status,
    pending: bool,
    stale: bool,
}

impl Periods {
    fn context(&self, selection: ReviewSelection) -> review_context::Context {
        review_context::Context {
            period: selection_period(selection),
            current: self.current,
            previous: self.previous,
            currency: currency(selection.currency),
        }
    }
}

impl ReadingSnapshot {
    pub(super) async fn current(
        selection: ReviewSelection,
        periods: &Periods,
    ) -> Result<Self, String> {
        let has_data = review_context::has_review_data();
        let available = has_data && selection.back != 0;
        let context = periods.context(selection);
        let status = if available {
            review_reading::projected_status(context.key(), settings::ready_account().is_some())
                .await?
        } else {
            Status::Idle
        };
        let pending = available && context.pending();
        // Compare local, confirmed facts only. Never replace a citation's
        // original value or ask the model to refresh a reading automatically.
        let stale = match &status {
            Status::Done {
                facts,
                generated_on,
                ..
            } if !pending => {
                *generated_on <= periods.current.1 || *facts != review_facts::facts(context)
            }
            _ => false,
        };
        Ok(Self {
            has_data,
            selection,
            status,
            pending,
            stale,
        })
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
    stale: bool,
    page: &PageRequest,
) -> Result<ReviewReadingStatus, String> {
    Ok(match status {
        Status::Idle | Status::Done { .. } if pending => ReviewReadingStatus::Preparing,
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
        Status::Done {
            reading,
            facts,
            by,
            generated_on,
        } => {
            let rows = done_rows(&reading, &facts)?;
            let total = u32::try_from(rows.len()).map_err(|_| "too many Review reading rows")?;
            ReviewReadingStatus::Done {
                by: display(&by, 200),
                generated_on: generated_on.to_string(),
                stale,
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
        if selection != reading.selection {
            return Err("reading snapshot does not match selected period".into());
        }
        let periods = Periods::new(selection, self.today, self.week_start);
        let status = if !reading.has_data {
            ReviewReadingStatus::Empty
        } else if selection.back == 0 {
            ReviewReadingStatus::InProgress
        } else {
            project_status(reading.status.clone(), reading.pending, reading.stale, page)?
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
    let context = periods.context(selection);
    let key = context.key();
    use ReviewReadingTarget as Target;
    // Asking and account settings remain native owner workflows, even when
    // the period is empty or the period is still in progress.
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
    if !review_context::has_review_data() || selection.back == 0 {
        return Err("review reading is not available for this period".into());
    }
    let status = review_reading::status(&key);
    match target {
        Target::Generate => {
            if matches!(status, Status::Running | Status::Failed { setup: true, .. }) {
                return Err("review reading cannot generate now".into());
            }
            if context.pending() {
                return Err("review reading facts are still preparing".into());
            }
            let facts = review_facts::facts(context);
            let expected = facts.clone();
            let label = context.name();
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
                    || current.context(selection).name() != expected_label
                    || review_reading::status(&expected_key) != status
                    || current.context(selection).pending()
                {
                    return false;
                }
                review_facts::facts(current.context(selection)) == expected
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
    use navi_extensions::{ReviewCurrency, ReviewPeriod};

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
            generated_on: navi_health::meal::Day("2026-12-02".parse().unwrap()),
        };
        let mut all = Vec::new();
        for offset in (0..rows.len() as u32).step_by(2) {
            let ReviewReadingStatus::Done { page, .. } = project_status(
                status.clone(),
                false,
                false,
                &PageRequest { offset, limit: 2 },
            )
            .unwrap() else {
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
                false,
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
            let manifest=Manifest::parse(r#"{"id":"reading-test","name":"Reading","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance","health","events"],"reading_details":true}}}"#).unwrap();
            let selection = ReviewSelection {
                period: ReviewPeriod::Month,
                back: 1,
                currency: ReviewCurrency::Cny,
            };
            let page = PageRequest {
                offset: 0,
                limit: 16,
            };
            let snapshot = |selection| {
                futures::executor::block_on(super::super::snapshot_for(
                    &manifest,
                    &navi_extensions::Query::ReviewReading { selection, page },
                ))
                .unwrap()
            };
            assert_eq!(
                snapshot(selection)
                    .reading_detail(selection, &page)
                    .unwrap()
                    .status,
                ReviewReadingStatus::Empty
            );
            assert!(crate::features::health::weights::set(clock::today(), 72.0));
            assert_eq!(
                snapshot(selection)
                    .reading_detail(selection, &page)
                    .unwrap()
                    .status,
                ReviewReadingStatus::Idle
            );
            let current_week = ReviewSelection {
                period: ReviewPeriod::Week,
                back: 0,
                ..selection
            };
            assert!(
                snapshot(selection)
                    .reading_detail(current_week, &page)
                    .is_err()
            );
            for current in [
                current_week,
                ReviewSelection {
                    back: 0,
                    ..selection
                },
            ] {
                assert_eq!(
                    snapshot(current)
                        .reading_detail(current, &page)
                        .unwrap()
                        .status,
                    ReviewReadingStatus::InProgress
                );
                assert!(
                    reading_target(&manifest, current, &ReviewReadingTarget::Generate, || true)
                        .is_err()
                );
            }
            assert!(review_reading::cache_is_empty());
            let (reading, facts) = reading_fixture();
            let periods = Periods::new(selection, clock::today(), s().week_start());
            let key = periods.context(selection).key();
            let body = serde_json::to_string(&reading).unwrap();
            let facts = serde_json::to_string(&facts).unwrap();
            let now = clock::now_ms();
            crate::infrastructure::database::with(|connection| {
                connection.execute("CREATE TABLE IF NOT EXISTS review_readings (period TEXT PRIMARY KEY, body TEXT NOT NULL, facts TEXT NOT NULL, by TEXT NOT NULL, created_at_ms INTEGER NOT NULL)",[]).unwrap();
                connection.execute("INSERT INTO review_readings(period,body,facts,by,created_at_ms) VALUES(?1,?2,?3,?4,?5)",rusqlite::params![key,body,facts,"saved-model",now]).unwrap();
            }).unwrap();
            let detail = snapshot(selection)
                .reading_detail(selection, &page)
                .unwrap();
            detail
                .check(&manifest, &clock::today().to_string())
                .unwrap();
            assert!(
                matches!(detail.status,ReviewReadingStatus::Done{by,stale:true,generated_on,..} if by=="saved-model" && generated_on == clock::today().to_string())
            );
            let usd = ReviewSelection {
                currency: ReviewCurrency::Usd,
                ..selection
            };
            assert_eq!(
                snapshot(usd).reading_detail(usd, &page).unwrap().status,
                ReviewReadingStatus::Idle
            );
            assert!(
                review_reading::cache_is_empty(),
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
                snapshot(idle).reading_detail(idle, &page).unwrap().status,
                ReviewReadingStatus::Failed { setup: true, .. }
            ));
            let failed = snapshot(idle);
            let account = crate::features::models::profile::ModelAccount {
                provider: crate::features::models::profile::Provider::OpenAiCompatible,
                base_url: "https://example.test/v1".into(),
                model: "fixture-model".into(),
                context_window: None,
                api_key: String::new(),
            };
            settings::save_model_profile(None, "fixture-model", account).unwrap();
            let ready = snapshot(idle);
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
