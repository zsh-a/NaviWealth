//! Presentation only. Each operation retains its own cancellation and recovery.
use super::nav::{self, Route, Tab};
use crate::{
    features::{
        assistant, backup::workflow as backup, health::wearable, reminders, review::review_reading,
    },
    i18n::catalog::copy,
    platform::updates,
    ui::{Icon, Type, Typo, color, icon, material, toast},
};
use nsh_base::button;
use nsh_core::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Assistant,
    Sync,
    Backup,
    Review,
    Update,
}

impl Job {
    fn open(self) {
        match self {
            Job::Assistant => assistant::ui::open_to(assistant::ui::Opening::Read),
            Job::Sync => {
                if let Some(id) = crate::extension_host::capabilities::integrations::health_source()
                {
                    nav::push(Route::ExtensionDetail(id));
                }
            }
            Job::Backup => nav::push(Route::BackupSettings),
            Job::Review => nav::select(Tab::Review),
            Job::Update => nav::push(Route::UpdateSettings),
        }
    }

    fn label(self) -> String {
        match self {
            Job::Sync => {
                let title = copy("Syncing health data", "正在同步健康数据");
                if let Some(p) = wearable::progress().filter(|p| p.total > 0) {
                    return format!("{title}  {} / {}", p.completed, p.total);
                }
                title
            }
            Job::Backup => copy("Backing up", "正在备份"),
            Job::Update => copy("Checking for updates", "正在检查更新"),
            Job::Review => copy("Preparing review", "正在生成回顾"),
            Job::Assistant => copy("Assistant working", "助理正在处理"),
        }
        .into()
    }
}

fn running() -> Vec<Job> {
    if lifecycle() != nsh_core::platform::Lifecycle::Active
        || !nav::open().is_empty()
        || super::presentation::modal_open()
    {
        return vec![];
    }
    [
        (Job::Assistant, assistant::busy()),
        (
            Job::Sync,
            wearable::sync_state() == wearable::SyncState::Syncing,
        ),
        (Job::Backup, backup::task() == Some(backup::Task::Backup)),
        (
            Job::Review,
            review_reading::busy() && nav::tab() != Tab::Review,
        ),
        (Job::Update, updates::status() == updates::Check::Running),
    ]
    .into_iter()
    .filter_map(|(job, active)| active.then_some(job))
    .collect()
}

pub(super) fn floating() -> impl IntoElement {
    let jobs = computed(running);
    let first = computed(move || jobs.with(|v| v.first().copied()));
    // A change of job cancels the previous effect's timer.
    let ready = nsh_core::element::linked_signal(move || {
        first.get();
        None
    });
    effect(move || {
        if let Some(job) = first.get() {
            spawn(async move {
                timer(std::time::Duration::from_millis(650)).await;
                ready.set(Some(job));
            });
        }
    });
    view()
        .absolute()
        .left_0()
        .right_0()
        .z_index(11)
        .bottom(|| px(super::home::dock_top_inset() + 10.0))
        .items_center()
        .pointer_events(PointerEvents::BoxNone)
        .child(dynamic(move || {
            let job = first.get()?;
            if ready.get() != Some(job) || toast::visible() {
                return None;
            }
            Some(
                button()
                    .test_id("home-activity")
                    .on_press(move || job.open())
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_h(px(48.0))
                    .px_4()
                    .max_w(relative(0.90))
                    .rounded_full()
                    .style_with(material::floating)
                    .child(crate::ui::feedback::spinner(15.0, color::accent_ink()))
                    .child(
                        text(move || {
                            let mut label = job.label();
                            let others = jobs.with(|v| v.len().saturating_sub(1));
                            if others > 0 {
                                label.push_str(&format!("  +{others}"));
                            }
                            label
                        })
                        .typo(Type::Callout)
                        .tabular_nums()
                        .text_color(color::ink())
                        .number_of_lines(1)
                        .flex_shrink(1.0),
                    )
                    .child(icon(Icon::ChevronRight, 14.0, color::muted())),
            )
        }))
}

fn attention_link(job: Job, label: &'static str) -> impl IntoElement {
    button()
        .on_press(move || job.open())
        .min_h(px(48.0))
        .flex_row()
        .gap_2()
        .items_center()
        .child(icon(Icon::Alert, 16.0, color::caution()))
        .child(
            text(label)
                .typo(Type::Callout)
                .text_color(color::ink())
                .flex_1(),
        )
        .child(icon(Icon::ChevronRight, 16.0, color::muted()))
}

/// What needs the owner: failed jobs first, then today's unanswered reminders.
pub(super) fn attention(limit: Memo<usize>, count: impl Fn(usize) + 'static) -> impl IntoElement {
    let backup =
        computed(|| !backup::busy() && matches!(backup::status(), backup::Status::Failed(_)));
    let sync = computed(|| matches!(wearable::sync_state(), wearable::SyncState::Failed(_)));
    let failed = computed(move || usize::from(backup.get()) + usize::from(sync.get()));
    let due = computed(reminders::outstanding);
    effect(move || count(failed.get() + due.with(Vec::len)));
    view()
        .child(when(
            move || backup.get() && limit.get() > 0,
            || {
                attention_link(
                    Job::Backup,
                    copy("Backup failed · Review backup", "备份失败 · 查看备份"),
                )
            },
        ))
        .child(when(
            move || sync.get() && limit.get() > usize::from(backup.get()),
            || {
                attention_link(
                    Job::Sync,
                    copy("Sync failed · Review connection", "同步失败 · 检查连接"),
                )
            },
        ))
        .child(reminders::ui::due(
            due,
            computed(move || limit.get().saturating_sub(failed.get())),
        ))
}
