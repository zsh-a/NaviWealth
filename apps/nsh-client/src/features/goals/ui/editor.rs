use super::*;
use crate::features::goals::Native;
use crate::{
    extension_host,
    features::metrics::{Bucket, Dimension, Span, Tracker, Unit},
    ui::{
        date_picker,
        field::{field, form_picker, note, numeric_field, picker_row, submit_number, text_input},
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Input {
    Target,
    Initial,
    Upper,
    Title,
    Dates,
    Rule,
}

type Check = Result<Plan, (Input, String)>;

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
        let next = Draft::new(spec).plan;
        batch(|| {
            self.plan.set(next);
            self.target.set(String::new());
            self.upper.set(String::new());
            self.baseline.set(String::new());
        });
    }

    fn fixed_allocation(self) -> bool {
        self.original
            .with(|d| matches!(d.plan.native(), Some(Native::Allocation(_))))
    }

    fn read(self) -> Check {
        let mut p = self.plan.get();
        let unit = p.spec.unit();
        let parse = |value: Signal<String>, field| {
            value.with(|v| {
                unit.parse(v).ok_or_else(|| {
                    let message = if v.trim().is_empty() {
                        copy("Enter a value.", "请填写数值。")
                    } else {
                        match unit {
                            Unit::Money(_) => copy(
                                "Use up to two decimal places.",
                                "请输入金额，最多两位小数。",
                            ),
                            Unit::Kg | Unit::Grams | Unit::Percent => {
                                copy("Use up to one decimal place.", "请输入数值，最多一位小数。")
                            }
                            _ => copy("Enter a whole number.", "请输入整数。"),
                        }
                    };
                    (field, message.to_owned())
                })
            })
        };
        p.title = self.title.get().trim().into();
        let limits = p.limits();
        let bounded = |value, field| {
            let amount = parse(value, field)?;
            if !limits.contains(&amount) {
                return Err((
                    field,
                    format!(
                        "{} {}–{} {}",
                        copy("Enter", "请输入"),
                        unit.input(*limits.start()),
                        unit.input(*limits.end()),
                        unit.suffix()
                    ),
                ));
            }
            Ok(amount)
        };
        p.value = bounded(self.target, Input::Target)?;
        p.upper = if p.kind == Kind::Range {
            Some(if self.fixed_allocation() {
                p.value
            } else {
                bounded(self.upper, Input::Upper)?
            })
        } else {
            None
        };
        if p.upper.is_some_and(|v| v < p.value) {
            return Err((
                Input::Upper,
                copy(
                    "The upper bound must not be below the lower bound.",
                    "上限不能小于下限。",
                )
                .into(),
            ));
        }
        p.baseline = if p.allows_initial() && !self.baseline.with(|v| v.trim().is_empty()) {
            let initial = parse(self.baseline, Input::Initial)?;
            if !p.valid_initial(initial) {
                return Err((
                    Input::Initial,
                    match unit {
                        Unit::Kg => s().error_weight,
                        Unit::Percent => copy("Enter 0–100%.", "请输入 0–100%。"),
                        _ => copy("Check the starting value.", "请核对起点数值。"),
                    }
                    .into(),
                ));
            }
            Some(initial)
        } else {
            None
        };
        if !p.valid_title() {
            return Err((
                Input::Title,
                copy(
                    "Use a single line of up to 60 characters.",
                    "名称限一行，最多 60 个字。",
                )
                .into(),
            ));
        }
        if p.start.zip(p.deadline).is_some_and(|(s, d)| s > d) {
            return Err((
                Input::Dates,
                copy("End must not be before start.", "截止日不能早于起始日。").into(),
            ));
        }
        if p.state == State::Active && p.deadline.is_some_and(|d| d < clock::today()) {
            return Err((Input::Dates, problem("goal_expired").into()));
        }
        if !p.valid() {
            return Err((Input::Rule, problem("invalid_goal").into()));
        }
        Ok(p)
    }

    fn change(self, plan: Plan) -> Result<Change, String> {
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

    fn scope(self, picking: Signal<bool>) -> Option<AnyElement> {
        let spec = computed(move || self.plan.with(|p| p.spec.clone()));
        let metric = computed(move || spec.with(|s| s.metric));
        if self
            .original
            .with(|d| d.before.is_some() || d.proposal.is_some())
        {
            let plan = self.plan.get_untracked();
            let basis = plan.spec.basis();
            return (basis != plan.label()).then(|| secondary(basis).into_element());
        }
        Some(
            view()
                .child(
                    picker_row(
                        || copy("Measure", "统计指标"),
                        move || metric.get().title().into(),
                        move || {
                            dismiss_keyboard();
                            picking.set(true);
                        },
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
                .into_element(),
        )
    }

    fn condition(
        self,
        issues: Memo<Option<(Input, String)>>,
        apply: impl Fn() -> bool + Copy + 'static,
    ) -> impl IntoElement {
        let fixed = self.original.with(|d| {
            if d.before.is_some() || d.proposal.is_some() {
                d.plan.native()
            } else {
                None
            }
        });
        let locked = fixed.is_some();
        let target_label = match fixed {
            Some(Native::Energy) => copy("Daily limit", "每日上限"),
            Some(Native::Budget) => copy("Monthly limit", "每月上限"),
            _ => copy("Target", "目标值"),
        };
        let frequency = move || self.plan.with(|p| p.kind == Kind::Frequency);
        let range = move || self.plan.with(|p| p.kind == Kind::Range) && !locked;
        let unit = computed(move || self.plan.with(|p| p.spec.unit()));
        let amount = move |field_id: Input, val, id: &'static str| {
            let label = move || match field_id {
                Input::Initial => copy("Starting value (optional)", "起点（选填）"),
                Input::Upper => copy("Upper bound", "上限"),
                _ if range() => copy("Lower bound", "下限"),
                _ => target_label,
            };
            view()
                .gap_1()
                .child(field(
                    label,
                    dynamic(move || {
                        let unit = unit.get();
                        let keyboard = match unit {
                            Unit::Money(_) | Unit::Percent | Unit::Grams | Unit::Kg => {
                                KeyboardType::Decimal
                            }
                            _ => KeyboardType::Numeric,
                        };
                        numeric_field(
                            submit_number(val, apply)
                                .keyboard_type(keyboard)
                                .test_id(id),
                            unit.suffix(),
                            label,
                            Type::Figure,
                        )
                    }),
                ))
                .child(field_error(issues, field_id))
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
            .child(amount(Input::Target, self.target, "goal-value"))
            .child(when(
                move || self.plan.with(Plan::allows_initial),
                move || amount(Input::Initial, self.baseline, "goal-initial"),
            ))
            .child(when(range, move || {
                amount(Input::Upper, self.upper, "goal-upper")
            }))
    }

    fn date(self, dates: date_picker::DateStep, start: bool) -> impl IntoElement {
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
                .child(view().flex_1().child(dates.field(
                    move || label().into(),
                    value,
                    move || date_picker::Limits {
                        include_year: true,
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

fn field_error(issues: Memo<Option<(Input, String)>>, field: Input) -> impl IntoElement {
    note(
        move || {
            issues.with(|problem| {
                problem
                    .as_ref()
                    .filter(|(id, _)| *id == field)
                    .map(|(_, text)| text.clone().into())
            })
        },
        || true,
    )
}

pub(super) fn host(
    edit: Signal<Option<Draft>>,
    save: impl Fn(Change) -> Result<(), String> + Copy + 'static,
    closed: impl Fn() + 'static,
) -> impl IntoElement {
    sheet::retained_after_close(
        move || edit.get(),
        move |draft| {
            let pending = draft.proposal.is_some();
            let editing = draft.before.is_some();
            let details = signal(
                draft.plan.start.is_some()
                    || draft.plan.deadline.is_some()
                    || !draft.plan.title.is_empty(),
            );
            let title = if editing || pending {
                detail::title(&draft.plan)
            } else {
                copy("New goal", "新增目标").to_owned()
            };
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
            let changed = crate::shell::components::parts::changes_since_open(snapshot);
            let checked = computed(move || form.read());
            let dirty = move || {
                changed()
                    && checked.with(|r| {
                        !r.as_ref()
                            .is_ok_and(|p| form.original.with(|original| &original.plan == p))
                    })
            };
            let picking = signal(false);
            let discard = crate::shell::components::parts::guarded_back(
                dirty,
                || false,
                move || {
                    dismiss_keyboard();
                    edit.set(None)
                },
            );
            let close = move || {
                if picking.get_untracked() {
                    dismiss_keyboard();
                    picking.set(false);
                } else {
                    discard();
                }
            };
            let attempted = signal(false);
            let issues = computed(move || {
                let (field, text) = checked.get().err()?;
                let empty = match field {
                    Input::Target => form.target.with(|s| s.trim().is_empty()),
                    Input::Upper => form.upper.with(|s| s.trim().is_empty()),
                    _ => false,
                };
                (!empty || attempted.get()).then_some((field, text))
            });
            let error = nsh_core::element::linked_signal(move || {
                snapshot();
                None::<String>
            });
            let ready = move || dirty() && checked.with(Result::is_ok);
            let heading = move || {
                if picking.get() {
                    copy("Choose a measure", "选择指标").into()
                } else {
                    title.clone().into()
                }
            };
            let apply = move || {
                attempted.set(true);
                let Ok(plan) = checked.get_untracked() else {
                    return false;
                };
                if !untracked(dirty) || edit.with_untracked(Option::is_none) {
                    return false;
                }
                match form.change(plan).and_then(save) {
                    Ok(()) => {
                        dismiss_keyboard();
                        edit.set(None);
                        true
                    }
                    Err(key) => {
                        error.set(Some(problem(&key).into()));
                        false
                    }
                }
            };
            let dates = date_picker::DateStep::new();
            dates
                .task_sheet(
                    move || edit.with(Option::is_some),
                    close,
                    SheetMode::Editor,
                    sheet::step_header(heading, move || picking.get(), close),
                    dynamic(move || {
                        if picking.get() {
                            let current = form.plan.with_untracked(|p| p.spec.metric);
                            return super::measure::picker(
                                current,
                                !trackers().is_empty(),
                                move |m| {
                                    form.switch(m);
                                    close();
                                },
                            )
                            .into_element();
                        }
                        view()
                            .gap_3()
                            .child(form.scope(picking))
                            .child(form.condition(issues, apply))
                            .child(field_error(issues, Input::Rule))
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
                                                .placeholder(move || {
                                                    form.plan.with(|p| p.spec.title())
                                                }),
                                        ))
                                        .child(field_error(issues, Input::Title))
                                        .child(form.date(dates, true))
                                        .child(form.date(dates, false))
                                        .child(field_error(issues, Input::Dates))
                                },
                            ))
                            .into_element()
                    }),
                    when(
                        move || !picking.get(),
                        move || {
                            view()
                                .gap_2()
                                .child(dynamic(move || {
                                    let p = checked.get().ok()?;
                                    let source = p.native()?;
                                    let old = all().ok()?.into_iter().find(|g| g.id == source.id());
                                    let note = match old {
                                        Some(g) if g.plan.value != p.value => {
                                            format!(
                                                "{} · {} → {}",
                                                source.label(),
                                                g.plan.target(),
                                                p.target()
                                            )
                                        }
                                        _ if editing => return None,
                                        _ => p.source()?,
                                    };
                                    Some(secondary(note))
                                }))
                                .child(note(move || error.get().map(Into::into), || true))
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
                                        .disabled(move || !ready())
                                        .on_save(apply)
                                        .test_id("goal-save")
                                        .w_full(),
                                )
                        },
                    ),
                )
                .into_element()
        },
        closed,
    )
}
