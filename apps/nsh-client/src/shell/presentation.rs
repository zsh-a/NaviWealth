//! Native presentation state lives alongside the page stack, not inside it.
//! A task covers the still-mounted caller; its owner retains the modal until
//! the real native Close event. Record links preserve a bounded reading trail.

use nsh_core::prelude::*;

use crate::{
    features::{
        finance::ui::{assets, holdings, prices_and_rates, transactions as finance},
        health::ui::meal_detail,
        records::ui::quick_edit,
    },
    shell::{
        nav,
        nav::{AccountTask, HoldingTask, Route, Tab},
    },
};
use navi_finance::currency::Currency;
use navi_health::meal::Day;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Task {
    Goal,
    SetGoal(crate::features::metrics::Spec),
    QuickExpense(Day),
    Transfer(finance::Transfer),
    WeightGoal,
    SearchSettings,
    ModelPicker,
    FavoriteMeals,
    Dining {
        period: (Day, Day),
        currency: Currency,
    },
    Budget,
    Account {
        id: String,
        task: AccountTask,
    },
    Holding {
        id: String,
        task: HoldingTask,
    },
    FxRate {
        currency: Currency,
        day: Day,
        range: Option<(Day, Day)>,
    },
}

/// Every native sheet, including a Settings-local picker, owns a lease from
/// the open request through the real close. Incoming routes and covered
/// extension actions cannot race its exit animation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModalRole {
    General,
    Consent,
}

#[derive(Clone, Default, PartialEq)]
struct ModalCount {
    general: usize,
    consent: usize,
}

pub(crate) fn modal_open() -> bool {
    global::<ModalCount>().with(|count| count.general > 0 || count.consent > 0)
}

// The single external task's own consent sheet must not invalidate its lease.
// Unrelated native modals still invalidate the captured foreground context.
pub(crate) fn unrelated_modal_open() -> bool {
    global::<ModalCount>().with(|count| count.general > 0)
}

pub(crate) fn modal_lease(role: ModalRole) -> impl Fn(bool) + Clone {
    let count = global::<ModalCount>();
    // The native Close or owner cleanup can arrive after the mounted scope
    // has been disposed. The small lease state must survive that callback.
    let leased = std::rc::Rc::new(std::cell::Cell::new(false));
    move |active| {
        if leased.replace(active) != active {
            untracked(|| {
                if let Some(mut count_value) = count.try_get() {
                    let current = match role {
                        ModalRole::General => &mut count_value.general,
                        ModalRole::Consent => &mut count_value.consent,
                    };
                    if active {
                        *current += 1;
                    } else {
                        *current -= 1;
                    }
                    count.try_set(count_value);
                }
            });
        }
    }
}

#[derive(Clone, PartialEq)]
struct Origin {
    pages: Vec<Route>,
    tab: Tab,
}
impl Origin {
    fn current() -> Self {
        Self {
            pages: nav::open(),
            tab: nav::tab(),
        }
    }
}

#[derive(Clone, PartialEq)]
struct TaskFrame {
    serial: u64,
    task: Task,
    origin: Origin,
}
#[derive(Clone, Default, PartialEq)]
struct Tasks {
    serial: u64,
    active: Option<TaskFrame>,
}

pub(crate) fn task_open() -> bool {
    global::<Tasks>().with(|state| state.active.is_some())
}

/// Called only by native owner actions or an accepted typed extension command.
/// A second tap cannot replace a task whose form is still open or animating.
pub(crate) fn present(task: Task) {
    let origin = untracked(Origin::current);
    global::<Tasks>().update(|state| {
        if state.active.is_none() {
            state.serial += 1;
            state.active = Some(TaskFrame {
                serial: state.serial,
                task,
                origin,
            });
        }
    });
}

pub(crate) fn task_active(serial: u64) -> bool {
    global::<Tasks>().with(|state| {
        state
            .active
            .as_ref()
            .is_some_and(|frame| frame.serial == serial)
    })
}

fn finish(serial: u64) {
    global::<Tasks>().update(|state| {
        if state
            .active
            .as_ref()
            .is_some_and(|frame| frame.serial == serial)
        {
            state.active = None;
        }
    });
}

fn finish_account(serial: u64, new: &str) {
    let frame = global::<Tasks>().with_untracked(|state| state.active.clone());
    if let Some(frame) = frame
        && frame.serial == serial
        && let Task::Account { id, .. } = frame.task
        && frame.origin == untracked(Origin::current)
    {
        nav::retarget_account_detail(&id, new);
    }
    finish(serial);
}

pub(crate) fn host() -> impl IntoElement {
    observe_record_pages();
    dynamic(|| {
        let Some(frame) = global::<Tasks>().with(|state| state.active.clone()) else {
            return view().into_element();
        };
        let serial = frame.serial;
        untracked(move || {
            let closed = move || finish(serial);
            match frame.task {
                Task::QuickExpense(day) => {
                    finance::quick_entry_sheet(finance::QuickEntry::Expense(day), closed)
                        .into_element()
                }
                Task::Transfer(preset) => {
                    finance::quick_entry_sheet(finance::QuickEntry::Transfer(preset), closed)
                        .into_element()
                }
                Task::Goal => quick_edit::goal_sheet(closed).into_element(),
                Task::SetGoal(spec) => {
                    crate::features::goals::ui::new_goal(spec, closed).into_element()
                }
                Task::Dining { period, currency } => {
                    crate::features::dining::ui::review_sheet(period, currency, closed)
                        .into_element()
                }
                Task::FavoriteMeals => {
                    crate::features::capture::ui::favorites::favorite_sheet(closed).into_element()
                }
                Task::ModelPicker => {
                    crate::features::models::ui::model_picker::picker_sheet(closed).into_element()
                }
                Task::SearchSettings => {
                    crate::features::settings::ui::connections::search_sheet(closed).into_element()
                }
                Task::WeightGoal => quick_edit::weight_goal_sheet(closed).into_element(),
                Task::Budget => quick_edit::budget_sheet(closed).into_element(),
                Task::Account { id, task } => {
                    assets::account_task(&id, task, move |new| finish_account(serial, new))
                }
                Task::Holding { id, task } => holdings::holding_task(&id, &task, serial, closed),
                Task::FxRate {
                    currency,
                    day,
                    range,
                } => prices_and_rates::rate_task(currency, day, range, closed).into_element(),
            }
        })
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Detail {
    Transaction(String),
    Meal(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DetailKind {
    Transaction,
    Meal,
}
impl Detail {
    fn kind(&self) -> DetailKind {
        match self {
            Self::Transaction(_) => DetailKind::Transaction,
            Self::Meal(_) => DetailKind::Meal,
        }
    }
    fn show(self) {
        match self {
            Self::Transaction(id) => finance::open_record(id),
            Self::Meal(id) => meal_detail::open(id),
        }
    }
}

pub(crate) enum Link {
    Page(Route),
    Detail(Detail),
}
#[derive(Clone, PartialEq)]
enum Destination {
    Page { origin: Origin, reached: Origin },
    Detail(Detail),
}
#[derive(Clone, PartialEq)]
struct ReturnFrame {
    source: Detail,
    scroll: f32,
    destination: Destination,
}
#[derive(Clone, PartialEq)]
struct PendingLink {
    source: Detail,
    destination: PendingDestination,
    scroll: f32,
}
#[derive(Clone, PartialEq)]
enum PendingDestination {
    Page(Route),
    Detail(Detail),
}
#[derive(Clone, Default, PartialEq)]
struct RecordTrail {
    frames: Vec<ReturnFrame>,
    pending: Option<PendingLink>,
}

pub(crate) fn link_pending() -> bool {
    global::<RecordTrail>().with(|trail| trail.pending.is_some())
}

#[derive(Clone, Default, PartialEq)]
struct RecordScroll {
    offset: f32,
    restore: Option<f32>,
}

pub(crate) fn record_scroll(offset: f32) {
    global::<RecordScroll>().update(|scroll| scroll.offset = offset.max(0.0));
}

/// Read once when the restored detail's body mounts (normal opens start at 0).
pub(crate) fn take_record_scroll() -> Option<f32> {
    let mut restore = None;
    global::<RecordScroll>().update(|scroll| {
        restore = scroll.restore.take();
        scroll.offset = restore.unwrap_or_default();
    });
    restore
}

/// Suspend the visible detail; do not attempt to mount another native dialog
/// while its Close animation is running. Only exact identities are retained.
pub(crate) fn follow(source: Detail, link: Link, close: impl FnOnce()) {
    let destination = match link {
        Link::Page(route) => PendingDestination::Page(route),
        Link::Detail(detail) => PendingDestination::Detail(detail),
    };
    let can_follow = global::<RecordTrail>().with_untracked(|trail| {
        trail.frames.len() < 8 || matches!(&destination, PendingDestination::Detail(target) if trail.frames.iter().any(|frame| &frame.source == target))
    });
    if !can_follow {
        crate::ui::toast::show_toast(
            crate::i18n::catalog::copy(
                "Go back before opening another linked detail.",
                "请先返回，再打开其他关联详情。",
            ),
            None,
        );
        return;
    }
    let offset = global::<RecordScroll>().with_untracked(|scroll| scroll.offset);
    let accepted = {
        let mut accepted = false;
        global::<RecordTrail>().update(|trail| {
            if trail.pending.is_none() {
                trail.pending = Some(PendingLink {
                    source,
                    destination,
                    scroll: offset,
                });
                accepted = true;
            }
        });
        accepted
    };
    if accepted {
        close();
    }
}

fn restore(frame: ReturnFrame) {
    global::<RecordScroll>().update(|scroll| scroll.restore = Some(frame.scroll));
    frame.source.show();
}

/// Called after a detail's native Close event, never when merely requesting
/// dismissal. The previous sheet can now be safely replaced or resumed.
pub(crate) fn detail_closed(kind: DetailKind) {
    let mut pending = None;
    let mut previous = None;
    global::<RecordTrail>().update(|trail| {
        if trail
            .pending
            .as_ref()
            .is_some_and(|p| p.source.kind() == kind)
        {
            pending = trail.pending.take();
        } else if trail.frames.last().is_some_and(
            |frame| matches!(&frame.destination, Destination::Detail(d) if d.kind() == kind),
        ) {
            previous = trail.frames.pop();
        }
    });
    global::<RecordScroll>().update(|scroll| scroll.offset = 0.0);
    if let Some(previous) = previous {
        restore(previous);
        return;
    }
    let Some(PendingLink {
        source,
        destination,
        scroll,
    }) = pending
    else {
        return;
    };
    match destination {
        PendingDestination::Page(route) => {
            let origin = untracked(Origin::current);
            nav::push(route);
            let reached = untracked(Origin::current);
            if reached == origin {
                global::<RecordScroll>().update(|state| state.restore = Some(scroll));
                source.show();
            } else {
                global::<RecordTrail>().update(|trail| {
                    trail.frames.push(ReturnFrame {
                        source,
                        scroll,
                        destination: Destination::Page { origin, reached },
                    })
                });
            }
        }
        PendingDestination::Detail(detail) => {
            // Following a reciprocal meal/expense link behaves like Back,
            // instead of growing a loop of the same two records forever.
            let mut earlier = None;
            global::<RecordTrail>().update(|trail| {
                if let Some(index) = trail
                    .frames
                    .iter()
                    .rposition(|frame| frame.source == detail)
                {
                    earlier = Some(trail.frames.remove(index));
                    trail.frames.truncate(index);
                } else {
                    trail.frames.push(ReturnFrame {
                        source,
                        scroll,
                        destination: Destination::Detail(detail.clone()),
                    });
                }
            });
            if let Some(earlier) = earlier {
                restore(earlier);
            } else {
                detail.show();
            }
        }
    }
}

fn observe_record_pages() {
    effect(|| {
        let current = Origin::current();
        let previous = global::<RecordTrail>().with(|trail| trail.frames.last().cloned());
        let Some(frame) = previous else {
            return;
        };
        let Destination::Page { origin, reached } = &frame.destination else {
            return;
        };
        if current == *origin {
            untracked(|| {
                global::<RecordTrail>().update(|trail| {
                    trail.frames.pop();
                });
                restore(frame);
            });
        } else if current.tab != reached.tab || !current.pages.starts_with(&reached.pages) {
            // A real external navigation replaced the origin rather than
            // going Back. Do not surface an old receipt in an unrelated tab.
            untracked(|| global::<RecordTrail>().update(|trail| trail.frames.clear()));
        }
    });
}
