//! The AI-native top of Review (V5): a period strip, the reading the owner generates with their
//! model, and an ask bar. The model writes words; every figure is a fact the app computed, shown
//! as a chip that opens its calculation. Highlights and questions continue in the conversation.

use std::cell::RefCell;

use navi_finance::currency::Currency;
use nsh_base::alert_dialog;
use nsh_core::{platform::Lifecycle, prelude::*};

use crate::{
    data::{
        notes,
        review_reading::{self, Fact, Status},
    },
    domain::{
        account::ModelAccount,
        meal::Day,
        review::Period,
        review_reading::{Reading, Segment},
    },
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Btn, Icon, Size, Type, Typo, Variant, color, field::composer_input, icon, surface::card,
        theme::size, toast::show_toast,
    },
};

thread_local! {
    /// Native direct requests may reuse prior consent for the same account.
    /// An extension-originating request always shows the native disclosure.
    static CONSENTED: RefCell<Option<ModelAccount>> = const { RefCell::new(None) };
}

pub(crate) fn key(period: Period, days: &[Day]) -> String {
    format!(
        "{}-{}",
        if period == Period::Month {
            "month"
        } else {
            "week"
        },
        days.first().map(ToString::to_string).unwrap_or_default()
    )
}

pub(crate) fn name(period: Period, days: &[Day]) -> String {
    let range = match (days.first(), days.last()) {
        (Some(a), Some(b)) => format!("{} – {}", s().long_date(*a), s().long_date(*b)),
        _ => String::new(),
    };
    let kind = match period {
        Period::Month => copy(" (month)", "（月）"),
        _ => copy(" (week)", "（周）"),
    };
    range + kind
}

/// The dates and currency actually selected in Review. A question keeps
/// those dates even after the owner changes tabs or opens a historical span.
#[derive(Clone, Copy)]
pub(crate) struct Context {
    from: Day,
    to: Day,
    before: Option<(Day, Day)>,
    currency: Currency,
}

impl Context {
    pub(crate) fn selected(
        period: Period,
        days: &[Day],
        before: &[Day],
        currency: Currency,
    ) -> Option<Self> {
        let (from, to) = super::review_facts::span(days)?;
        Some(Self {
            from,
            to,
            before: super::review_facts::comparison_span(period, days, before),
            currency,
        })
    }

    fn question(self, question: &str) -> String {
        let Self {
            from,
            to,
            before,
            currency,
        } = self;
        let mut context = if crate::i18n::catalog::is_zh() {
            format!("回顾期间：{from} 至 {to}（含首尾）")
        } else {
            format!("Review period: {from} to {to} (inclusive)")
        };
        if let Some((a, b)) = before {
            context.push_str(&if crate::i18n::catalog::is_zh() {
                format!("；对比期间：{a} 至 {b}")
            } else {
                format!("; previous comparison: {a} to {b}")
            });
        }
        context.push_str(&if crate::i18n::catalog::is_zh() {
            format!("；支出币种：{}。", currency.code())
        } else {
            format!("; spending currency: {}.", currency.code())
        });
        // Put the owner's question first, so the draft's history title is
        // recognisable rather than a list of dates.
        format!("{}\n\n{context}", question.trim())
    }
}

pub(crate) fn ask_question(context: Option<Context>, question: &str) -> Result<(), String> {
    let context = context.ok_or_else(|| {
        copy(
            "The selected Review period is unavailable.",
            "所选回顾期间不可用。",
        )
        .to_owned()
    })?;
    crate::pages::assistant::ask_context(context.question(question))
}

fn open_question(context: Option<Context>, question: &str) {
    if let Err(problem) = ask_question(context, question) {
        show_toast(problem, None);
    }
}

pub(crate) fn joined(segments: &[Segment], facts: &[Fact]) -> String {
    segments
        .iter()
        .map(|seg| match seg {
            Segment::Text(t) => t.clone(),
            Segment::Fact(id) => facts
                .iter()
                .find(|f| &f.id == id)
                .map(|f| f.value.clone())
                .unwrap_or_default(),
        })
        .collect()
}

pub(crate) fn show_fact(fact: &Fact) {
    let answer = alert_dialog()
        .title(fact.label.clone())
        .description(format!(
            "{}\n\n{}\n{}",
            fact.value,
            fact.lines.join("\n"),
            copy(
                "Calculated by the app from your records.",
                "由应用根据你的记录计算。"
            )
        ))
        .action("ok", copy("Done", "好"))
        .show();
    spawn(async move {
        let _ = answer.await;
    });
}

/// The native summary disclosure is shared by both Review surfaces. The
/// caller's guard is checked again at Send, before the model can receive
/// anything; changing the configured account also cancels this consent.
pub(crate) fn start_guarded(
    key: String,
    label: String,
    facts: Vec<Fact>,
    require_confirmation: bool,
    current: impl Fn() -> bool + 'static,
) -> Result<(), String> {
    if !current() {
        return Err(copy(
            "The selected reading is no longer current.",
            "所选解读已不可用。",
        )
        .into());
    }
    let Some(account) = crate::data::settings::ready_account() else {
        // Native generation publishes the existing MODEL-NONE failure,
        // without opening a request or retaining any credentials.
        review_reading::generate(key, label, facts);
        return Ok(());
    };
    if !require_confirmation && CONSENTED.with(|kept| kept.borrow().as_ref() == Some(&account)) {
        review_reading::generate(key, label, facts);
        return Ok(());
    }
    let target = format!("{} · {}", account.normalized_base_url(), account.model);
    let answer = alert_dialog()
        .title(copy("Send this period's summary to your model?", "将本期汇总发送给你的模型？"))
        .description(format!(
            "{target}\n\n{}",
            copy(
                "Sends: this period's summary figures and their labels. Not included: individual records, notes or photos. The reading is kept on this device.",
                "发送内容：本期汇总数字及其名称。不包含：逐条记录、备注或照片。解读保存在本机。",
            )
        ))
        .cancel("cancel", s().cancel)
        .action("send", copy("Send", "发送"))
        .show();
    spawn(async move {
        if !answer
            .await
            .is_ok_and(|answer| answer.action.as_deref() == Some("send"))
        {
            return;
        }
        if lifecycle() != Lifecycle::Active
            || !current()
            || crate::data::settings::ready_account().as_ref() != Some(&account)
        {
            show_toast(
                copy(
                    "The reading or model account changed. Generate again.",
                    "解读或模型账户已变更，请重新生成。",
                ),
                None,
            );
            return;
        }
        CONSENTED.with(|kept| *kept.borrow_mut() = Some(account));
        review_reading::generate(key, label, facts);
    });
    Ok(())
}

fn start(key: String, label: String, facts: Vec<Fact>) {
    if let Err(problem) = start_guarded(key, label, facts, false, || true) {
        show_toast(problem, None);
    }
}

pub(crate) fn has_review_data() -> bool {
    super::week_review::has_review_data()
}

fn done(
    reading: Reading,
    facts: Vec<Fact>,
    by: String,
    context: Option<Context>,
    regenerate: impl Fn() + 'static,
) -> AnyElement {
    let cited: Vec<Fact> = reading
        .cited()
        .iter()
        .filter_map(|id| facts.iter().find(|f| &f.id == id).cloned())
        .collect();
    view()
        .gap_3()
        .child(
            text(joined(&reading.text, &facts))
                .typo(Type::Body)
                .text_color(color::INK),
        )
        .child(
            view()
                .test_id("reading-facts")
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(cited.into_iter().map(|f| {
                    let label = format!("{} {}", f.label, f.value);
                    Btn::new(Variant::Tonal)
                        .size(Size::Small)
                        .label(move || label.clone().into())
                        .on_press(move || show_fact(&f))
                })),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(Icon::Bolt, 13.0, color::MUTED))
                .child(
                    text(format!(
                        "{by} · {}",
                        copy(
                            "figures come from your records; tap one to see how",
                            "数字来自你的记录，点数字看来源"
                        )
                    ))
                    .typo(Type::Caption)
                    .text_color(color::MUTED)
                    .flex_1(),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Regenerate", "重新生成").into())
                        .on_press(regenerate),
                ),
        )
        .children(reading.highlights.into_iter().map(|h| {
            let claim = joined(&h.claim, &facts);
            let note = h.note.clone();
            let ask = h.ask.clone();
            crate::ui::surface::row_button(move || {
                if let Some(q) = &ask {
                    open_question(context, q);
                }
            })
            .accessibility_label({
                let (c, n) = (claim.clone(), note.clone());
                move || Some(format!("{c}, {n}").into())
            })
            .child(
                view()
                    .flex_1()
                    .gap(px(2.0))
                    .child(text(claim).typo(Type::Subhead).text_color(color::INK))
                    .child(text(note).typo(Type::Caption).text_color(color::MUTED)),
            )
        }))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(reading.questions.into_iter().map(|q| {
                    let label = q.clone();
                    Btn::ghost()
                        .size(Size::Small)
                        .label(move || label.clone().into())
                        .on_press(move || open_question(context, &q))
                })),
        )
        .into_element()
}

/// The reading for the shown period, with its states.
pub fn reading_section(
    period: Signal<Period>,
    back: Signal<i32>,
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    currency: Signal<Currency>,
) -> impl IntoElement {
    card()
        .test_id("review-reading")
        .p_4()
        .gap_3()
        .child(dynamic(move || {
            if !has_review_data() {
                return crate::ui::feedback::empty_state(Icon::Chart, || copy("Build a week of records", "从记录一周开始").into())
                    .body(|| copy("Review compares spending, intake, weight and net worth across periods.", "回顾会比较各期的支出、摄入、体重和净资产变化。").into())
                    .action(view().w_full().items_center().gap_2()
                        .child(view().w_full().h(px(6.0)).rounded_full().bg(color::TRACK))
                        .child(text(|| copy("0 of 7 days logged", "已记录 0 / 7 天")).typo(Type::Caption).text_color(color::MUTED)))
                    .into_element();
            }
            let (p, b, d) = (period.get(), back.get(), days.get());
            if p == Period::Week && b == 0 {
                return view()
                    .gap_2()
                    .child(text(|| copy("This week is still in progress.", "这一周还在进行中。")).typo(Type::Headline).text_color(color::INK))
                    .child(text(|| copy("A reading can be generated once it ends; look at last week or last month now.", "周日结束后可以生成解读；现在可以看上周或上个月。")).typo(Type::Subhead).text_color(color::MUTED))
                    .into_element();
            }
            let k = key(p, &d);
            let label = name(p, &d);
            let context = Context::selected(p, &d, &before.get(), currency.get());
            let status = review_reading::status(&k);
            let awaiting=super::review_facts::pending(&d);
            let facts = move || {
                untracked(|| super::review_facts::facts(period.get(), &days.get(), &before.get(), currency.get()))
            };
            let regenerate = {
                let (k, label) = (k.clone(), label.clone());
                move || {
                    if untracked(||super::review_facts::pending(&days.get())) {
                        show_toast(copy("Preparing extension figures…","正在准备扩展数字…"),None);
                        return;
                    }
                    start(k.clone(), label.clone(), facts())
                }
            };
            untracked(move || match status {
                Status::Running => view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(crate::ui::feedback::spinner(14.0, color::ACCENT_INK))
                    .child(text(copy("Reading the selected period…", "正在读所选期间…")).typo(Type::Subhead).text_color(color::BODY).flex_1())
                    .child(Btn::ghost().size(Size::Small).label(|| copy("Stop", "停止").into()).on_press(move || review_reading::stop(&k)))
                    .into_element(),
                Status::Done { reading, facts: kept, by } => done(reading, kept, by, context, regenerate),
                Status::Failed { title, detail, code, setup } => view()
                    .gap_2()
                    .child(text(title).typo(Type::Headline).text_color(color::INK))
                    .child(text(detail).typo(Type::Subhead).text_color(color::BODY))
                    .child(text(format!("{} {code}", copy("Code", "代码"))).typo(Type::Caption).text_color(color::MUTED))
                    .child(if setup {
                        Btn::new(Variant::Tonal).label(|| copy("Set up model account", "设置模型账户").into()).on_press(|| nav::push(Route::ModelSettings)).into_element()
                    } else {
                        Btn::new(Variant::Tonal).label(|| copy("Try again", "重试").into()).on_press(regenerate).into_element()
                    })
                    .into_element(),
                Status::Idle => view()
                    .gap_2()
                    .child(text(copy("Let AI read the selected period and say what changed.", "让 AI 读一读所选期间，说说哪里变了。")).typo(Type::Body).text_color(color::INK))
                    .child(Btn::new(Variant::Tonal).icon(Icon::Bolt).label(|| copy("Generate reading", "生成解读").into()).disabled(move||awaiting).on_press(regenerate).self_start())
                    .children(awaiting.then(||text(copy("Preparing extension figures…","正在准备扩展数字…")).typo(Type::Caption).text_color(color::MUTED)))
                    .child(text(|| copy("Sends summary figures only, never individual records or photos. Figures in the reading always come from your records.", "只发送汇总数字，不含逐条记录或照片。解读中的数字始终来自你的记录。")).typo(Type::Caption).text_color(color::MUTED))
                    .into_element(),
            })
        }))
}

/// Ask about the period, or keep a line for it with 「记一下：…」 / "Note: …".
pub fn ask_bar(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    currency: Signal<Currency>,
) -> impl IntoElement {
    let value = signal(String::new());
    let error = signal(None::<String>);
    let context = move || {
        untracked(|| Context::selected(period.get(), &days.get(), &before.get(), currency.get()))
    };

    let submit = move || {
        error.set(None);
        let input = value.get_untracked();
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return;
        }
        let note = navi_extensions::review_note_text(trimmed);
        match note {
            Some(line) => {
                let day = context().map(|c| c.to);
                if let Some(day) = day
                    && notes::set(day, line)
                {
                    value.set(String::new());
                    show_toast(copy("Noted for this period", "已记下这句观察"), None);
                } else {
                    show_toast(copy("Could not keep the note", "无法保存这句备注"), None);
                }
            }
            _ => match ask_question(context(), trimmed) {
                Ok(()) => value.set(String::new()),
                Err(problem) => error.set(Some(problem)),
            },
        }
    };
    let pill = view()
        .test_id("review-ask")
        .flex_row()
        .items_center()
        .gap_2()
        .p(px(4.0))
        .pl_3()
        .rounded_full()
        .style_with(crate::ui::material::glass_float_face)
        .child(
            composer_input(value)
                .min_h(px(size::TOUCH))
                .min_w(px(0.0))
                .flex_1()
                .label(|| SharedString::from(copy("Ask about this period", "问问这一期")))
                .placeholder(|| {
                    copy(
                        "Ask about this period, or “Note: …”",
                        "问问这一期，或说「记一下：…」",
                    )
                })
                .on_submit(move |_: &str| submit()),
        )
        .child(
            crate::ui::IconBtn::new(Icon::Send, || copy("Send", "发送").into())
                .variant(Variant::Primary)
                .on_press(submit),
        );
    // Suggested questions continue in the conversation.
    let suggestions = [
        copy("Where did the money go?", "钱都花在哪了？"),
        copy("How does this compare?", "和上一期比呢？"),
        copy("How is my weight trending?", "体重有什么变化？"),
    ];
    view()
        .gap_3()
        .child(pill)
        .child(when(
            move || error.get().is_some(),
            move || {
                text(move || error.get().unwrap_or_default())
                    .typo(Type::Subhead)
                    .text_color(color::DANGER)
            },
        ))
        .child(when(has_review_data, move || {
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(suggestions.into_iter().map(|q| {
                    nsh_base::button()
                        .on_press(move || {
                            error.set(None);
                            if let Err(problem) = ask_question(context(), q) {
                                error.set(Some(problem));
                            }
                        })
                        .accessibility_label(move || Some(q.into()))
                        .min_h(px(size::TOUCH))
                        .px_4()
                        .justify_center()
                        .rounded_full()
                        .style_with(crate::ui::material::glass_card_face)
                        .child(text(q).typo(Type::Subhead).text_color(color::INK))
                }))
        }))
}
