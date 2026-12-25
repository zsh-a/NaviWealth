use super::*;
use crate::features::goals::Native;
use crate::{
    extension_host,
    features::metrics::{Bucket, Dimension, Span, Tracker},
    ui::{
        date_picker,
        feedback::confirm_discard,
        field::{field, form_picker, text_input},
    },
};
use navi_finance::currency::Currency;
use nsh_core::element::KeyboardType;

#[derive(Clone, PartialEq)]
pub(super) struct Draft {
    before: Option<Goal>,
    proposal: Option<String>,
    plan: Plan,
}

impl Draft {
    pub(super) fn new(spec: Spec) -> Self {
        let (kind, cycle) = defaults(spec.metric);
        Self {
            before: None,
            proposal: None,
            plan: Plan {
                title: String::new(),
                spec,
                kind,
                cycle,
                value: 0,
                upper: None,
                start: (cycle == Cycle::Once).then(clock::today),
                deadline: None,
                state: State::Active,
                baseline: None,
            },
        }
    }

    pub(super) fn edit(goal: Goal) -> Self {
        Self {
            plan: goal.plan.clone(),
            before: Some(goal),
            proposal: None,
        }
    }

    pub(super) fn pending(change: Change) -> Self {
        Self {
            before: change.before,
            proposal: Some(change.after.id),
            plan: change.after.plan,
        }
    }
}

fn defaults(metric: Metric) -> (Kind, Cycle) {
    use Metric::*;
    match metric {
        Spending | PersonalCost | DeliveryCost | CostPerMeal => (Kind::Limit, Cycle::Month),
        Energy | Fat => (Kind::Limit, Cycle::Day),
        Income | Savings | Profit | Return => (Kind::Minimum, Cycle::Month),
        Weight | WeightTrend | NetWorth => (Kind::Reach, Cycle::Once),
        BodyFat | Allocation => (Kind::Range, Cycle::Day),
        Frequency => (Kind::Frequency, Cycle::Week),
        _ => (Kind::Minimum, Cycle::Day),
    }
}

fn trackers() -> Vec<Tracker> {
    extension_host::writable_kinds()
        .into_iter()
        .map(|m| Tracker {
            extension: m.extension_id,
            tracker: m.kind.id,
        })
        .collect()
}

fn allocations() -> Vec<Bucket> {
    Dimension::ALL
        .into_iter()
        .flat_map(|dimension| {
            dimension.keys().iter().map(move |k| Bucket {
                dimension,
                key: (*k).into(),
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Form {
    original: Stored<Draft>,
    plan: Signal<Plan>,
    title: Signal<String>,
    target: Signal<String>,
    baseline: Signal<String>,
    upper: Signal<String>,
}

impl Form {
    fn new(draft: Draft) -> Self {
        let p = &draft.plan;
        let empty = draft.proposal.is_none() && draft.before.is_none();
        let unit = p.spec.unit();
        Self {
            plan: signal(p.clone()),
            title: signal(p.title.clone()),
            target: signal(if empty {
                String::new()
            } else {
                unit.input(p.value)
            }),
            upper: signal(p.upper.map(|n| unit.input(n)).unwrap_or_default()),
            baseline: signal(p.baseline.map(|n| unit.input(n)).unwrap_or_default()),
            original: stored(draft),
        }
    }

    fn switch(self, metric: Metric) {
        if self.plan.with_untracked(|p| p.spec.metric == metric) {
            return;
        }
        let mut spec = Spec::new(metric);
        if metric == Metric::Frequency {
            spec.event = trackers().into_iter().next()
        }
        if metric == Metric::Allocation {
            spec.allocation = allocations().into_iter().next()
        }
        let mut next = Draft::new(spec).plan;
        next.title = self.title.get_untracked();
        batch(|| {
            self.plan.set(next);
            self.target.set(String::new());
            self.upper.set(String::new());
            self.baseline.set(String::new());
        });
    }

    fn read(self) -> Result<Plan, String> {
        let mut p = self.plan.get();
        let unit = p.spec.unit();
        p.title = self.title.get().trim().into();
        let value = self.target.with(|v| unit.parse(v)).ok_or("invalid_goal")?;
        p.baseline = if p.allows_initial() && !self.baseline.with(|v| v.trim().is_empty()) {
            Some(
                self.baseline
                    .with(|v| unit.parse(v))
                    .ok_or("invalid_goal")?,
            )
        } else {
            None
        };
        p.value = value;
        p.upper = if p.kind == Kind::Range {
            let fixed = self.original.with(|d| {
                d.before
                    .as_ref()
                    .is_some_and(|g| matches!(g.plan.native(), Some(Native::Allocation(_))))
            });
            Some(if fixed {
                value
            } else {
                self.upper.with(|v| unit.parse(v)).ok_or("invalid_goal")?
            })
        } else {
            None
        };
        if !p.valid() {
            return Err("invalid_goal".into());
        }
        Ok(p)
    }

    fn change(self) -> Result<Change, String> {
        let plan = self.read()?;
        let original = self.original.get();
        let mut change = prepare(plan, original.before.clone())?;
        if let Some(id) = original.proposal {
            if original.before != change.before
                || (change.after.id != id
                    && (!id.starts_with("goal-") || change.after.plan.native().is_some()))
            {
                return Err("goal_changed".into());
            }
            change.after.id = id;
        }
        Ok(change)
    }

    fn scope(self) -> impl IntoElement {
        let spec = computed(move || self.plan.with(|p| p.spec.clone()));
        let metric = computed(move || spec.with(|s| s.metric));
        if self
            .original
            .with(|d| d.before.is_some() || d.proposal.is_some())
        {
            return secondary(spec.get_untracked().basis()).into_element();
        }
        let can_track = !trackers().is_empty();
        let metrics = Metric::ALL
            .iter()
            .copied()
            .filter(|m| {
                m.can_target()
                    && match m {
                        Metric::Frequency => can_track,
                        Metric::Steps | Metric::Sleep => Spec::new(*m).available(),
                        _ => true,
                    }
            })
            .collect::<Vec<_>>();
        view()
            .child(
                form_picker(
                    || copy("Measure", "统计指标"),
                    metrics,
                    move || metric.get(),
                    |m| m.title().into(),
                    move |m| self.switch(m),
                )
                .test_id("goal-metric"),
            )
            .child(when(
                move || metric.get().native_currency(),
                move || {
                    form_picker(
                        || copy("Currency", "币种"),
                        Currency::ALL,
                        move || spec.with(|s| s.currency.unwrap_or_default()),
                        |c| c.code().into(),
                        move |c| {
                            self.plan.update(|p| {
                                p.spec.currency = Some(c);
                                p.spec.onsite_merchant = None;
                                p.spec.expense_category =
                                    p.spec.expense_category.as_ref().map(|a| a.in_currency(c));
                            })
                        },
                    )
                },
            ))
            .child(dynamic(move || {
                let spec = spec.get();
                let id = if spec.metric == Metric::Spending {
                    "goal-category"
                } else {
                    "goal-payee"
                };
                let to = clock::today();
                spec.filter_picker(
                    Span {
                        from: to.plus_days(-89),
                        to,
                    },
                    move |reading| self.plan.update(|p| p.spec = reading),
                )
                .map(|picker| picker.test_id(id))
            }))
            .child(when(
                move || metric.get() == Metric::Frequency,
                move || {
                    form_picker(
                        || copy("Tracker", "日常追踪"),
                        trackers().into_iter().map(Some).collect::<Vec<_>>(),
                        move || spec.with(|s| s.event.clone()),
                        |t| t.and_then(|v| v.name()).unwrap_or_default().into(),
                        move |t| self.plan.update(|p| p.spec.event = t),
                    )
                },
            ))
            .child(when(
                move || metric.get() == Metric::Allocation,
                move || {
                    form_picker(
                        || copy("Asset group", "资产分组"),
                        allocations().into_iter().map(Some).collect::<Vec<_>>(),
                        move || spec.with(|s| s.allocation.clone()),
                        |b| b.map(|b| b.label().to_owned()).unwrap_or_default().into(),
                        move |b| self.plan.update(|p| p.spec.allocation = b),
                    )
                },
            ))
            .child(dynamic(move || {
                let s = spec.get();
                (s.basis() != s.title()).then(|| secondary(s.basis()))
            }))
            .into_element()
    }

    fn condition(self) -> impl IntoElement {
        let locked = self
            .original
            .with(|d| d.before.as_ref().is_some_and(|g| g.plan.native().is_some()));
        let frequency = move || self.plan.with(|p| p.kind == Kind::Frequency);
        let range = move || self.plan.with(|p| p.kind == Kind::Range) && !locked;
        let amount = move |label: fn() -> &'static str, val, id: &'static str| {
            field(
                move || {
                    format!(
                        "{} · {}",
                        label(),
                        self.plan.with(|p| p.spec.unit().suffix())
                    )
                },
                text_input(val)
                    .keyboard_type(KeyboardType::Decimal)
                    .label(label)
                    .test_id(id),
            )
        };
        view()
            .gap_2()
            .child(when(
                move || !locked && !frequency(),
                move || {
                    form_picker(
                        || copy("Condition", "目标类型"),
                        [Kind::Minimum, Kind::Limit, Kind::Reach, Kind::Range],
                        move || self.plan.with(|p| p.kind),
                        |k| k.title().into(),
                        move |k| {
                            self.plan.update(|p| {
                                if k == Kind::Reach {
                                    p.cycle = Cycle::Once;
                                    p.start.get_or_insert_with(clock::today);
                                } else if p.cycle == Cycle::Once {
                                    p.cycle = Cycle::Day;
                                    if p.state == State::Completed {
                                        p.state = State::Active;
                                    }
                                }
                                p.kind = k;
                            })
                        },
                    )
                    .test_id("goal-condition")
                },
            ))
            .child(when(
                move || !locked && self.plan.with(|p| p.cycle != Cycle::Once),
                move || {
                    form_picker(
                        || copy("Cycle", "周期"),
                        [Cycle::Day, Cycle::Week, Cycle::Month],
                        move || self.plan.with(|p| p.cycle),
                        |c| c.title().into(),
                        move |c| self.plan.update(|p| p.cycle = c),
                    )
                    .test_id("goal-cycle")
                },
            ))
            .child(
                (locked
                    && self
                        .original
                        .with(|d| d.plan.spec.metric != Metric::Allocation))
                .then(|| {
                    secondary(
                        self.original.with(|d| {
                            format!("{} · {}", d.plan.cycle.title(), d.plan.kind.title())
                        }),
                    )
                }),
            )
            .child(amount(
                || copy("Target", "目标值"),
                self.target,
                "goal-value",
            ))
            .child(when(
                move || self.plan.with(Plan::allows_initial),
                move || {
                    amount(
                        || copy("Starting value (optional)", "起点（选填）"),
                        self.baseline,
                        "goal-initial",
                    )
                },
            ))
            .child(when(range, move || {
                amount(|| copy("Upper bound", "区间上限"), self.upper, "goal-upper")
            }))
    }

    fn date(self, start: bool) -> impl IntoElement {
        let label = move || {
            if start {
                copy("Start", "起始日")
            } else {
                copy("Deadline", "截止日")
            }
        };
        let value = move || self.plan.with(|p| if start { p.start } else { p.deadline });
        let update = move |d| {
            self.plan
                .update(|p| if start { p.start = d } else { p.deadline = d })
        };
        field(
            label,
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(view().flex_1().child(date_picker::field(
                    move || label().into(),
                    value,
                    move || date_picker::Limits {
                        year_nav: true,
                        quick: true,
                        earliest: if start {
                            None
                        } else {
                            self.plan.with(|p| p.start)
                        },
                        latest: if start {
                            self.plan.with(|p| p.deadline)
                        } else {
                            None
                        },
                        ..Default::default()
                    },
                    move |d| update(Some(d)),
                )))
                .child(when(
                    move || value().is_some(),
                    move || {
                        IconBtn::new(Icon::Close, move || {
                            format!("{} {}", copy("Clear", "清除"), label()).into()
                        })
                        .on_press(move || update(None))
                    },
                )),
        )
    }

    fn state(self) -> impl IntoElement {
        let once = computed(move || self.plan.with(|p| p.cycle == Cycle::Once));
        dynamic(move || {
            let mut choices = vec![State::Active, State::Paused];
            if once.get() {
                choices.push(State::Completed);
            }
            choices.push(State::Archived);
            form_picker(
                || copy("Status", "状态"),
                choices,
                move || self.plan.with(|p| p.state),
                |s| {
                    match s {
                        State::Active => copy("Active", "进行中"),
                        State::Paused => copy("Paused", "已暂停"),
                        State::Completed => copy("Completed", "已完成"),
                        State::Archived => copy("Archived", "已归档"),
                    }
                    .into()
                },
                move |s| self.plan.update(|p| p.state = s),
            )
            .test_id("goal-state")
        })
    }
}

pub(super) fn host(
    edit: Signal<Option<Draft>>,
    save: impl Fn(Change) -> Result<(), String> + Copy + 'static,
) -> impl IntoElement {
    sheet::retained(
        move || edit.get(),
        move |draft| {
            let pending = draft.proposal.is_some();
            let editing = draft.before.is_some();
            let details = signal(
                draft.plan.start.is_some()
                    || draft.plan.deadline.is_some()
                    || !draft.plan.title.is_empty(),
            );
            let form = Form::new(draft);
            let snapshot = move || {
                (
                    form.plan.get(),
                    form.title.get(),
                    form.target.get(),
                    form.baseline.get(),
                    form.upper.get(),
                )
            };
            let original = stored(untracked(snapshot));
            let asking = signal(false);
            let close = move || {
                if original.with(|s| s != &untracked(snapshot)) {
                    confirm_discard(asking, move || edit.set(None));
                } else {
                    edit.set(None)
                }
            };
            let error = signal(None::<String>);
            let title = move || {
                if editing || pending {
                    copy("Edit goal", "编辑目标")
                } else {
                    copy("New goal", "新增目标")
                }
            };
            let apply = move || match form.change().and_then(save) {
                Ok(()) => {
                    dismiss_keyboard();
                    edit.set(None);
                    true
                }
                Err(key) => {
                    error.set(Some(problem(&key).into()));
                    false
                }
            };
            sheet::task_sheet(
                move || edit.with(Option::is_some),
                close,
                || SheetMode::Editor,
                sheet::sheet_header(move || title().into(), None, || s().cancel.into(), close),
                view()
                    .gap_3()
                    .child(form.scope())
                    .child(form.condition())
                    .child(editing.then(|| form.state()))
                    .child(when(
                        move || !details.get(),
                        move || {
                            Btn::link()
                                .label(|| copy("Name and dates", "名称与起止日期").into())
                                .on_press(move || details.set(true))
                                .test_id("goal-dates")
                        },
                    ))
                    .child(when(
                        move || details.get(),
                        move || {
                            view()
                                .gap_3()
                                .child(field(
                                    || copy("Name", "名称"),
                                    text_input(form.title)
                                        .test_id("goal-title")
                                        .placeholder(move || form.plan.with(|p| p.spec.title())),
                                ))
                                .child(form.date(true))
                                .child(form.date(false))
                        },
                    )),
                view()
                    .gap_2()
                    .child(dynamic(move || {
                        let p = form.read().ok()?;
                        let source = p.native()?;
                        let old = all().ok()?.into_iter().find(|g| g.id == source.id());
                        Some(secondary(
                            if let Some(g) = old.filter(|g| g.plan.value != p.value) {
                                format!("{} · {} → {}", source.label(), g.plan.target(), p.target())
                            } else {
                                p.source()?
                            },
                        ))
                    }))
                    .child(when(
                        move || error.with(Option::is_some),
                        move || {
                            text(move || error.get().unwrap_or_default())
                                .typo(Type::Subhead)
                                .text_color(color::danger())
                        },
                    ))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if pending {
                                    copy("Update proposal", "更新提案")
                                } else {
                                    copy("Save goal", "确认保存")
                                }
                                .into()
                            })
                            .on_save(apply)
                            .test_id("goal-save")
                            .w_full(),
                    ),
            )
            .into_element()
        },
    )
}
