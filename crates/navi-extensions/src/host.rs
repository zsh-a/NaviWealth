//! The extension host: one thread owning every sandbox (a QuickJS runtime cannot move between
//! threads). The app sends install and run requests and awaits typed replies; a slow or broken
//! extension never blocks the UI, and three failures in a row disable it.

use std::{collections::HashMap, sync::mpsc, thread};

use crate::{
    engine::{Limits, Sandbox},
    error::ExtError,
    io::{Inputs, Outputs},
    manifest::{Manifest, Permission},
    reply::{self, Reply, Sender},
};

const DISABLE_AFTER: u32 = 3;

enum Job {
    Install {
        manifest: Manifest,
        script: String,
        reply: Sender<Result<(), ExtError>>,
    },
    Run {
        id: String,
        entry: String,
        inputs: Inputs,
        granted: Vec<Permission>,
        reply: Sender<Result<Outputs, ExtError>>,
    },
    Remove {
        id: String,
    },
}

struct Installed {
    manifest: Manifest,
    sandbox: Sandbox,
    failures: u32,
}

/// A handle to the host thread; cheap to clone and safe to keep in a global.
#[derive(Clone)]
pub struct Host {
    jobs: mpsc::Sender<Job>,
}

impl Host {
    /// Starts the host thread.
    pub fn start(limits: Limits) -> Host {
        let (jobs, inbox) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name("navi-extensions".into())
            .spawn(move || serve(inbox, limits))
            .map(|_| ())
            .unwrap_or_else(|e| eprintln!("navi-extensions: cannot start the host thread: {e}"));
        Host { jobs }
    }

    /// Evaluates the extension's script in a fresh sandbox (replacing an installed one).
    pub fn install(&self, manifest: Manifest, script: String) -> Reply<Result<(), ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::Install {
            manifest,
            script,
            reply,
        });
        rx
    }

    /// Runs `entry` on the snapshot; outputs are checked against the manifest and `granted`.
    pub fn run(
        &self,
        id: &str,
        entry: &str,
        inputs: Inputs,
        granted: &[Permission],
    ) -> Reply<Result<Outputs, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::Run {
            id: id.into(),
            entry: entry.into(),
            inputs,
            granted: granted.to_vec(),
            reply,
        });
        rx
    }

    pub fn remove(&self, id: &str) {
        let _ = self.jobs.send(Job::Remove { id: id.into() });
    }
}

fn serve(inbox: mpsc::Receiver<Job>, limits: Limits) {
    let mut installed: HashMap<String, Installed> = HashMap::new();
    for job in inbox {
        match job {
            Job::Install {
                manifest,
                script,
                reply,
            } => {
                let result = Sandbox::new(&script, limits).map(|sandbox| {
                    installed.insert(
                        manifest.id.clone(),
                        Installed {
                            manifest,
                            sandbox,
                            failures: 0,
                        },
                    );
                });
                reply.send(result);
            }
            Job::Run {
                id,
                entry,
                inputs,
                granted,
                reply,
            } => {
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                let result = serde_json::to_string(&inputs)
                    .map_err(|e| ExtError::InvalidOutput(e.to_string()))
                    .and_then(|json| ext.sandbox.call(&entry, &json, limits.run_budget))
                    .and_then(|out| {
                        Outputs::parse(&out, &ext.manifest, &granted)
                            .map_err(ExtError::InvalidOutput)
                    });
                ext.failures = if result.is_ok() { 0 } else { ext.failures + 1 };
                reply.send(result);
            }
            Job::Remove { id } => {
                installed.remove(&id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::{
        io::Txn,
        view::{Slot, View},
    };

    const MANIFEST: &str = crate::examples::SUBSCRIPTIONS.manifest;
    const SUBS: &str = crate::examples::SUBSCRIPTIONS.script;

    fn charges() -> Vec<Txn> {
        let t = |day: &str, payee: &str, minor: i64| Txn {
            day: day.into(),
            payee: payee.into(),
            minor,
        };
        vec![
            t("2026-10-01", "健身房月卡", -19900),
            t("2026-10-31", "健身房月卡", -19900),
            t("2026-11-30", "健身房月卡", -19900),
            t("2026-10-08", "Apple Music", -1100),
            t("2026-11-07", "Apple Music", -1100),
            t("2026-10-15", "iCloud+ 200GB", -2100),
            t("2026-11-14", "iCloud+ 200GB", -2100),
            t("2026-10-20", "网易云音乐", -1500),
            t("2026-11-19", "网易云音乐", -1500),
            t("2026-11-03", "盒马鲜生", -15630),
            t("2026-11-21", "盒马鲜生", -8820),
            t("2026-12-02", "电影票", -7800),
        ]
    }
    fn inputs(transactions: Option<Vec<Txn>>) -> Inputs {
        Inputs {
            today: "2026-12-05".into(),
            transactions,
            storage: Default::default(),
        }
    }
    const GRANTED: &[Permission] = &[Permission::ReadFinance, Permission::PublishFacts];

    #[test]
    fn the_subscription_tracker_runs_end_to_end() {
        let host = Host::start(Limits::default());
        host.install(Manifest::parse(MANIFEST).unwrap(), SUBS.into())
            .wait()
            .unwrap()
            .unwrap();
        let out = host
            .run("subs", "today", inputs(Some(charges())), GRANTED)
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(out.facts.len(), 1);
        assert_eq!(
            (out.facts[0].id.as_str(), out.facts[0].value),
            ("monthly", 24600)
        );
        let View::Card { title, children } = &out.views[0].view else {
            panic!("a card")
        };
        assert_eq!(
            (out.views[0].slot, title.as_str()),
            (Slot::TodayCards, "订阅")
        );
        assert!(matches!(&children[0], View::Metric { value, .. } if value == "¥246.00"));
    }

    #[test]
    fn without_read_finance_the_snapshot_has_no_transactions_and_nothing_is_shown() {
        let host = Host::start(Limits::default());
        host.install(Manifest::parse(MANIFEST).unwrap(), SUBS.into())
            .wait()
            .unwrap()
            .unwrap();
        let out = host
            .run("subs", "today", inputs(None), &[Permission::PublishFacts])
            .wait()
            .unwrap()
            .unwrap();
        assert!(
            out.views.is_empty() && out.facts.is_empty(),
            "the script degrades instead of failing"
        );
    }

    #[test]
    fn facts_without_the_grant_and_views_for_undeclared_slots_are_refused() {
        let host = Host::start(Limits::default());
        host.install(Manifest::parse(MANIFEST).unwrap(), SUBS.into())
            .wait()
            .unwrap()
            .unwrap();
        let r = host
            .run(
                "subs",
                "today",
                inputs(Some(charges())),
                &[Permission::ReadFinance],
            )
            .wait()
            .unwrap();
        assert!(matches!(r, Err(ExtError::InvalidOutput(m)) if m.contains("publish-facts")));
    }

    #[test]
    fn a_runaway_extension_times_out_without_blocking_others_and_is_disabled_after_three_failures()
    {
        let host = Host::start(Limits {
            run_budget: Duration::from_millis(30),
            ..Limits::default()
        });
        let mut spin = Manifest::parse(MANIFEST).unwrap();
        spin.id = "spin".into();
        host.install(spin, "function today() { while (true) {} }".into())
            .wait()
            .unwrap()
            .unwrap();
        host.install(Manifest::parse(MANIFEST).unwrap(), SUBS.into())
            .wait()
            .unwrap()
            .unwrap();
        for _ in 0..3 {
            assert_eq!(
                host.run("spin", "today", inputs(None), GRANTED)
                    .wait()
                    .unwrap(),
                Err(ExtError::Timeout)
            );
        }
        assert_eq!(
            host.run("spin", "today", inputs(None), GRANTED)
                .wait()
                .unwrap(),
            Err(ExtError::Disabled)
        );
        let t = Instant::now();
        assert!(
            host.run("subs", "today", inputs(Some(charges())), GRANTED)
                .wait()
                .unwrap()
                .is_ok()
        );
        assert!(
            t.elapsed() < Duration::from_millis(200),
            "the healthy extension still answers promptly"
        );
    }
}
