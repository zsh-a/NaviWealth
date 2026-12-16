//! Extension management and Store: reviewed packages, permissions and status.
use crate::{
    i18n::catalog::copy,
    shell::{
        components::parts::{reading_bar, status_bar, task_footer},
        nav,
    },
    ui::{Type, Typo, color, space},
};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

/// Managed package review is a full-page decision. Both native and header
/// Back must consult its staged review state rather than remove its route.
fn page(
    title: impl Fn() -> SharedString + 'static + Clone,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
    trailing: Option<AnyElement>,
) -> NavPage {
    crate::features::settings::ui::kit::managed_page(
        title,
        back,
        body,
        footer,
        when(
            || !crate::shell::record_actions::overlay_open(),
            || crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
        ),
        trailing,
    )
}

fn page_with_action(
    title: impl Fn() -> SharedString + 'static + Clone,
    back: impl Fn() + 'static,
    body: impl IntoElement,
    trailing: Option<AnyElement>,
    shared_title: Option<std::sync::Arc<str>>,
) -> NavPage {
    let animation = match shared_title {
        None => nsh_core::ScreenAnimation::Default,
        Some(_) => nsh_core::ScreenAnimation::Shared,
    };
    nav_page()
        .animation(animation)
        .title(title.clone())
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(reading_bar(title, back, trailing, None, shared_title))
                .child(
                    crate::ui::surface::form_scroll()
                        .flex_1()
                        .fading_edge_length(|| nsh_core::FadingEdge {
                            start: px(0.0),
                            end: px(16.0),
                        })
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_3()
                                .pb(move || px(safe_area().bottom.0 + 32.0))
                                .gap_4()
                                .child(body),
                        ),
                )
                // A pushed native navigation surface does not share home's
                // overlay. Mirror the same timed Undo here while no task
                // sheet covers it; the home host still owns the deadline.
                .child(when(
                    || !crate::shell::record_actions::overlay_open(),
                    || crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
                )),
        )
}

use crate::{
    extension_host as extensions,
    extension_host::{
        Extension, Prepared, ReviewMode,
        registry::{providers::ProviderKey, store},
    },
    features::assistant,
    infrastructure::{clock, tasks},
    shell::{components::detail_kit, nav::Route},
    ui::{
        Btn, Icon, Size, compact, icon,
        segmented::{Segment, segmented},
        surface::{card, hairline},
        toggle::{bound_switch, compact_switch},
    },
};
use navi_extensions::{
    Dependency, DraftKind, ForegroundEventKind, HealthRecordKind, HealthSeriesKind, Manifest,
    Permission, PrivateField, PrivateFieldType, RecordType, ServiceSpec, Slot, ValueSpec,
};

mod permissions;
pub(crate) use permissions::*;
mod mounts;
use mounts::*;
fn note(text_: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .gap_2()
        .items_start()
        .child(icon(Icon::Lock, 16.0, color::muted()))
        .child(
            text(text_)
                .typo(Type::Subhead)
                .text_color(color::body())
                .flex_1(),
        )
}
fn error_line(error: Signal<Option<String>>) -> impl IntoElement {
    when(
        move || error.get().is_some(),
        move || {
            text(move || error.get().unwrap_or_default())
                .typo(Type::Subhead)
                .text_color(color::danger())
        },
    )
}
fn set_enabled(id: String, value: bool, busy: Signal<bool>, error: Signal<Option<String>>) {
    if busy.get_untracked() {
        return;
    }
    busy.set(true);
    error.set(None);
    tasks::spawn_app(async move {
        if let Err(e) = extensions::set_enabled(&id, value).await {
            error.try_set(Some(e));
        }
        busy.try_set(false);
    });
}
fn status(ext: &Extension) -> &'static str {
    if !ext.enabled {
        copy("Disabled", "已停用")
    } else if !extensions::management_running(&ext.manifest().id) {
        copy("Waiting for dependency", "等待依赖扩展")
    } else {
        copy("Extension enabled", "扩展已启用")
    }
}
fn status_tint(ext: &Extension) -> AdaptiveColor {
    if !ext.enabled {
        color::muted()
    } else if !extensions::management_running(&ext.manifest().id) {
        color::caution()
    } else {
        color::positive()
    }
}

fn is_core_extension(id: &str) -> bool {
    extensions::registry::providers::is_core_package(id)
}

fn extension_icon(id: &str, category: &str) -> Icon {
    match id {
        "today-overview" => Icon::TabToday,
        "records-overview" => Icon::TabRecords,
        "asset-overview" => Icon::TabAssets,
        "review-overview" => Icon::TabReview,
        "valuation-maintenance" | "asset-history" | "recorded-net-worth" => Icon::Chart,
        "events" | "subs" => Icon::Calendar,
        "statement-importers" => Icon::Receipt,
        "afu-wl-scale" => Icon::Scale,
        "garmin-health" => Icon::Watch,
        _ => match category {
            "finance" => Icon::Wallet,
            "health" => Icon::Heart,
            "life" => Icon::Calendar,
            "import" => Icon::Receipt,
            _ => Icon::Chip,
        },
    }
}

fn package_notice(ext: &Extension) -> Option<&'static str> {
    let id = &ext.manifest().id;
    if !extensions::management_running(id) && (ext.enabled || ext.bundled()) {
        Some(status(ext))
    } else if store::update_available(id) {
        Some(copy("Update available", "可更新"))
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PackageGroup {
    Attention,
    AddOns,
    BuiltIn,
}

fn management(busy: Signal<bool>, error: Signal<Option<String>>) -> AnyElement {
    view()
        .gap(px(space::SECTION))
        .child(when(
            || extensions::installed().is_empty(),
            || {
                text(copy("No extensions installed", "未安装扩展"))
                    .typo(Type::Body)
                    .text_color(color::muted())
                    .py_2()
            },
        ))
        .child(installed_group(PackageGroup::Attention, busy, error))
        .child(installed_group(PackageGroup::AddOns, busy, error))
        .child(installed_group(PackageGroup::BuiltIn, busy, error))
        .into_element()
}

fn installed_group(
    section: PackageGroup,
    busy: Signal<bool>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let items = computed(move || {
        let mut group = extensions::installed()
            .into_iter()
            .filter(|ext| {
                let group = if package_notice(ext).is_some() {
                    PackageGroup::Attention
                } else if is_core_extension(&ext.manifest().id) {
                    PackageGroup::BuiltIn
                } else {
                    PackageGroup::AddOns
                };
                group == section
            })
            .collect::<Vec<_>>();
        if section == PackageGroup::BuiltIn {
            group.sort_by_key(|ext| {
                ProviderKey::ALL
                    .iter()
                    .position(|key| key.default_id() == ext.manifest().id)
                    .unwrap_or(usize::MAX)
            });
        }
        group
    });
    let expanded = signal(false);
    when(
        move || items.with(|group| !group.is_empty()),
        move || {
            let label = move || {
                let title = match section {
                    PackageGroup::Attention => copy("Needs attention", "需要处理"),
                    PackageGroup::AddOns => copy("Installed add-ons", "已安装扩展"),
                    PackageGroup::BuiltIn => copy("Built-in features", "内置功能"),
                };
                format!("{} · {}", title, items.with(Vec::len))
            };
            let rows = crate::ui::surface::group().child(each(
                move || items.get(),
                |ext| ext.manifest().id.clone(),
                move |ext, index| {
                    let core = ext.with(|e| is_core_extension(&e.manifest().id));
                    view()
                        .child(when(
                            move || index.get() > 0,
                            crate::features::settings::ui::overview::row_divider,
                        ))
                        .child(installed_row(ext, core, busy, error))
                },
            ));
            if section == PackageGroup::BuiltIn {
                crate::ui::surface::reveal(
                    expanded,
                    rows,
                    crate::ui::surface::disclosure(expanded, move || label().into())
                        .test_id("built-in-features"),
                )
                .into_element()
            } else {
                view()
                    .gap_2()
                    .child(crate::ui::surface::group_label(label))
                    .child(rows)
                    .into_element()
            }
        },
    )
}

/// Core pages are switched on or off deliberately from their details. An
/// add-on keeps a separate quick toggle beside the package detail target.
fn installed_row(
    ext: ReadSignal<Extension>,
    core: bool,
    busy: Signal<bool>,
    error: Signal<Option<String>>,
) -> AnyElement {
    let id = ext.get_untracked().manifest().id.clone();
    let detail_id = id.clone();
    let name = move || ext.with(|e| e.manifest().name.clone());
    let version = move || ext.with(|e| format!("v{}", e.manifest().version));
    let row = compact::row(move || nav::push(Route::ExtensionDetail(detail_id.clone())))
        .accessibility_label(move || {
            Some(format!("{}, {}, {}", name(), version(), ext.with(status)).into())
        })
        .child(compact::glyph(extension_icon(&id, "")))
        .child(compact::title_status(
            name,
            move || ext.with(|e| package_notice(e).unwrap_or_default().to_owned()),
            color::caution,
        ))
        .child(icon(Icon::ChevronRight, 15.0, color::faint()));
    if core {
        return row.test_id(&format!("extension-{id}")).into_element();
    }
    view()
        .test_id(&format!("extension-{id}"))
        .flex_row()
        .items_center()
        .child(row.flex_1().min_w(px(0.0)))
        .child(compact_switch(
            move || ext.with(|e| e.enabled),
            move |on| set_enabled(id.clone(), on, busy, error),
            move || format!("{} {}", copy("Enable", "启用"), name()).into(),
        ))
        .into_element()
}

#[derive(Clone, PartialEq)]
struct FeatureDestination {
    kind: navi_extensions::EntryPointKind,
    params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
}

#[derive(Clone, PartialEq)]
struct StorePlan {
    entries: Vec<store::StoreEntry>,
    next: usize,
    destination: Option<FeatureDestination>,
}

#[derive(Clone, Copy)]
struct ReviewUi {
    // Store catalog state can remount the rows that initiate downloads.
    // Keep unconfirmed fetch/review work under the stable page owner so
    // row updates never cancel it, but leaving the page still does.
    owner: Owner,
    prepared: Signal<Option<Prepared>>,
    selected: Signal<Vec<Permission>>,
    selected_pairs: Signal<Vec<String>>,
    busy: Signal<bool>,
    error: Signal<Option<String>>,
    code: Signal<bool>,
    plan: Signal<Option<StorePlan>>,
    catalog_refreshed: Signal<bool>,
}
impl ReviewUi {
    fn new() -> Self {
        Self {
            owner: Owner::current(),
            prepared: signal(None),
            selected: signal(Vec::new()),
            selected_pairs: signal(Vec::new()),
            busy: signal(false),
            error: signal(None),
            code: signal(false),
            plan: signal(None),
            catalog_refreshed: signal(false),
        }
    }
    fn begin(self) -> bool {
        if self.busy.get_untracked() {
            return false;
        }
        self.busy.set(true);
        self.error.set(None);
        self.code.set(false);
        true
    }
    fn checked(self, result: Result<Prepared, String>) {
        match result {
            Ok(review) => {
                self.selected_pairs.try_set(Vec::new());
                self.selected.try_set(
                    if review.mode() == ReviewMode::Install && !review.replacing_incompatible() {
                        capabilities(&review.added_permissions())
                            .into_iter()
                            .filter(|group| {
                                group
                                    .permissions
                                    .iter()
                                    .copied()
                                    .all(extensions::default_install_grant)
                            })
                            .flat_map(|group| group.permissions)
                            .collect()
                    } else {
                        Vec::new()
                    },
                );
                self.prepared.try_set(Some(review));
            }
            Err(error) => {
                self.error.try_set(Some(error));
            }
        }
        self.busy.try_set(false);
    }
    fn pick(self, expected: Option<String>) {
        if !self.begin() {
            return;
        }
        spawn(async move {
            let request = nsh_core::picker::FilePickRequest::default()
                .max_size(navi_extensions::MAX_PACKAGE_BYTES as u64)
                .filter(nsh_core::file_dialog::FileFilter::new(
                    "NaviWealth extension",
                    ["nshpkg"],
                ));
            let Some(file) = pick_files(request).await.into_iter().next() else {
                self.busy.try_set(false);
                return;
            };
            if file.status != nsh_core::picker::PickedStatus::Read {
                self.checked(Err(copy(
                    "The extension package exceeds 256 KiB.",
                    "扩展安装包超过 256 KiB。",
                )
                .into()));
                return;
            }
            let package = match extensions::parse_import(file.data.bytes()) {
                Ok(package) => Ok(package),
                Err(error) if file.data.bytes().starts_with(b"NSHP") => {
                    let request = nsh_core::picker::FilePickRequest::default()
                        .max_size(256)
                        .filter(nsh_core::file_dialog::FileFilter::new(
                            copy("Publisher verification key", "发布者验证密钥"),
                            ["pub"],
                        ));
                    match pick_files(request).await.into_iter().next() {
                        Some(root) if root.status == nsh_core::picker::PickedStatus::Read => {
                            std::str::from_utf8(root.data.bytes())
                                .map_err(|_| "Invalid publisher verification key".into())
                                .and_then(|root| {
                                    navi_extensions::Package::parse_with_root(
                                        file.data.bytes(),
                                        root.trim(),
                                    )
                                })
                        }
                        _ => Err(error),
                    }
                }
                Err(error) => Err(error),
            };
            let result = match package {
                Ok(package) => extensions::prepare_package(package).await,
                Err(error) => Err(error),
            }
            .and_then(|p| {
                if expected
                    .as_ref()
                    .is_some_and(|id| *id != p.package().manifest.id)
                {
                    Err(copy(
                        "Choose a package for this extension",
                        "请选择此扩展的版本包",
                    )
                    .into())
                } else {
                    Ok(p)
                }
            });
            self.checked(result);
        });
    }
    fn bundled(self, id: String) {
        if self.begin() {
            spawn(async move {
                self.checked(extensions::prepare_bundled(&id).await);
            });
        }
    }
    fn bundled_recovery(self, id: String) {
        if self.begin() {
            spawn(async move {
                self.checked(extensions::prepare_bundled_recovery(&id).await);
            });
        }
    }
    fn rollback(self, id: String, version: String) {
        if self.begin() {
            spawn(async move {
                self.checked(extensions::prepare_rollback(&id, &version).await);
            });
        }
    }
    fn refresh_store(self) {
        if !self.begin() {
            return;
        }
        self.owner.run(|| {
            spawn(async move {
                match store::refresh().await {
                    Ok(()) => {
                        self.catalog_refreshed.try_set(true);
                    }
                    Err(error) => {
                        self.error.try_set(Some(error));
                    }
                }
                self.busy.try_set(false);
            })
        });
    }

    fn start_store(self, id: String, destination: Option<FeatureDestination>) {
        if !self.begin() {
            return;
        }
        self.owner.run(|| {
            spawn(async move {
                let result = async {
                    // The installation plan is based on the latest verified catalog,
                    // not the browse-only directory embedded in the app.
                    store::refresh().await?;
                    self.catalog_refreshed.try_set(true);
                    let entries = store::install_plan(&id)?;
                    if entries.is_empty() {
                        return Err(copy(
                            "This extension is already current.",
                            "此扩展已是当前版本。",
                        )
                        .into());
                    }
                    Ok(StorePlan {
                        entries,
                        next: 0,
                        destination,
                    })
                }
                .await;
                match result {
                    Ok(plan) => {
                        self.plan.try_set(Some(plan));
                    }
                    Err(error) => {
                        self.error.try_set(Some(error));
                    }
                }
                self.busy.try_set(false);
            })
        });
    }

    fn review_next(self) {
        let Some(entry) = self
            .plan
            .get_untracked()
            .and_then(|plan| plan.entries.get(plan.next).cloned())
        else {
            return;
        };
        if !self.begin() {
            return;
        }
        self.owner.run(|| {
            spawn(async move {
                let result = store::prepare(&entry.id).await.and_then(|prepared| {
                    if prepared.package().manifest.id != entry.id
                        || prepared.package().manifest.version != entry.version
                    {
                        return Err(copy(
                            "The Store catalog changed. Cancel and start a new installation plan.",
                            "商店目录已更新，请取消并重新开始安装计划。",
                        )
                        .into());
                    }
                    Ok(prepared)
                });
                self.checked(result);
            })
        });
    }

    fn store_committed(self) {
        let Some(Some(mut plan)) = self.plan.try_get() else {
            return;
        };
        plan.next += 1;
        if plan.next < plan.entries.len() {
            self.plan.try_set(Some(plan));
            return;
        }
        self.plan.try_set(None);
        if let Some(destination) = plan.destination {
            let route = Route::ProviderUnavailable {
                kind: destination.kind,
                params: destination.params.clone(),
            };
            // Navigation must still belong to the initiating screen. An
            // declined permission never auto-enables a feature.
            if nav::open().last() == Some(&route) {
                if extensions::registry::providers::available_entry(destination.kind).is_some() {
                    nav::pop();
                    nav::open_semantic_or_recovery(destination.kind, destination.params);
                } else {
                    self.error.try_set(Some(copy(
                            "Installed. Review the extension's permissions or enable its dependencies to open this feature.",
                            "已安装。请检查扩展权限或启用依赖扩展后打开此功能。",
                        ).into()));
                }
            }
        }
    }

    fn cancel(self) {
        if self.plan.get_untracked().is_some_and(|plan| plan.next > 0) {
            crate::ui::toast::show_toast(
                copy(
                    "Remaining installations cancelled. Completed installations kept.",
                    "已取消剩余安装；已完成的安装将保留。",
                ),
                None,
            );
        }
        self.prepared.set(None);
        self.plan.set(None);
        self.error.set(None);
    }
    fn back(self) {
        if self.busy.get_untracked() {
            return;
        }
        if self.prepared.get_untracked().is_some() {
            self.prepared.set(None);
            self.code.set(false);
            self.error.set(None);
        } else if self.plan.get_untracked().is_some() {
            self.cancel();
        } else {
            nav::pop();
        }
    }
    fn title(self) -> Option<&'static str> {
        self.prepared
            .with(|p| {
                p.as_ref().map(|p| match p.mode() {
                    ReviewMode::Install => copy("Review extension", "审查扩展"),
                    ReviewMode::Update => copy("Review update", "审查更新"),
                    ReviewMode::Rollback => copy("Review rollback", "审查回滚"),
                })
            })
            .or_else(|| {
                self.plan
                    .get()
                    .map(|_| copy("Installation plan", "安装计划"))
            })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ManagementTab {
    Installed,
    Store,
}

mod catalog;
use catalog::*;
pub fn management_page() -> NavPage {
    let ui = ReviewUi::new();
    let tab = signal(ManagementTab::Installed);
    let query = signal(String::new());
    page(
        move || {
            ui.title()
                .unwrap_or_else(|| copy("Extensions", "扩展"))
                .into()
        },
        move || ui.back(),
        view()
            .gap_4()
            .child(when(
                move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                move || error_line(ui.error),
            ))
            .child(dynamic(move || {
                if let Some(p) = ui.prepared.get() {
                    return install_review(p, ui, false);
                }
                if let Some(plan) = ui.plan.get() {
                    return store_plan_body(plan);
                }
                view()
                    .gap_4()
                    .child(segmented(
                        vec![
                            Segment::new(ManagementTab::Installed, || {
                                copy("Installed", "已安装").into()
                            }),
                            Segment::new(ManagementTab::Store, || copy("Store", "扩展商店").into()),
                        ],
                        move || tab.get(),
                        move |value| {
                            if !ui.busy.get_untracked() {
                                ui.error.set(None);
                                tab.set(value);
                            }
                        },
                    ))
                    .child(dynamic(move || {
                        if tab.get() == ManagementTab::Store {
                            store_body(ui, query)
                        } else {
                            installed_body(ui)
                        }
                    }))
                    .into_element()
            })),
        review_footer(ui, None),
        Some(
            when(
                move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                move || {
                    crate::ui::toolbar::ToolbarIcon::new(Icon::Archive, || {
                        copy("Import from file", "从文件导入").into()
                    })
                    .on_press(move || {
                        dismiss_keyboard();
                        ui.pick(None);
                    })
                    .disabled(move || ui.busy.get())
                },
            )
            .into_element(),
        ),
    )
}

fn installed_body(ui: ReviewUi) -> AnyElement {
    view().gap_4()
                    .child(when(|| !extensions::recoverable_packages().is_empty(), move || view().gap_2()
                        .child(text(copy("Needs attention", "需要处理")).typo(Type::Headline).text_color(color::ink()))
                        .child(each(
                        extensions::recoverable_packages,
                        |(id, _)| id.clone(),
                        move |entry, _| {
                            let (id, name) = entry.get_untracked();
                            let bundled = name.is_some();
                            let offered = store::is_configured() && store::entry(&id).is_some();
                            card().p_3().gap_2()
                                .child(text(name.unwrap_or_else(|| id.clone())).typo(Type::Body).text_color(color::ink()))
                                .child(note(copy("Package missing or incompatible. Review a replacement before enabling it.", "扩展包缺失或不兼容，请审查替换版本后再启用。")))
                                .child(Btn::tonal()
                                    .label(move || if bundled {copy("Review replacement", "审查替换版本")} else {copy("Import replacement", "导入替换版本")}.into())
                                    .busy(move || ui.busy.get())
                                    .on_press({let id = id.clone(); move || if bundled {ui.bundled_recovery(id.clone())} else {ui.pick(Some(id.clone()))}}))
                                .children((!bundled && offered).then(|| Btn::secondary()
                                    .label(|| copy("Review Store replacement", "审查商店替换版本").into())
                                    .disabled(move || ui.busy.get())
                                    .on_press(move || ui.start_store(id.clone(), None))))
                        },
                    ))))
                    .child(management(ui.busy, ui.error))
                    .child(Btn::ghost().icon(Icon::Conversation).label(||copy("Create with AI","用 AI 制作").into()).disabled(move||ui.busy.get()).on_press(||crate::features::assistant::ui::ask(copy("Create an extension that ","制作一个扩展，用来")))).into_element()
}

/// The shell can recover a disabled, revoked or removed provider without
/// retaining a second implementation of its business page.
mod recovery;
pub(crate) use recovery::*;
mod installation;
use installation::*;
mod details;
use details::*;
pub fn proposal_page(session_id: String, proposal_id: String) -> NavPage {
    let ui = ReviewUi::new();
    let target = assistant::extension_target(&session_id, &proposal_id);
    match &target {
        Ok(target) => {
            let package = target.package.clone();
            ui.begin();
            spawn(async move {
                ui.checked(extensions::prepare_package(package).await);
            });
        }
        Err(error) => ui.error.set(Some(error.clone())),
    }
    let target = target.ok();
    let is_proposal = target.is_some();
    page(
        move || {
            ui.title()
                .unwrap_or_else(|| copy("Review extension", "审查扩展"))
                .into()
        },
        move || {
            if !ui.busy.get_untracked() {
                nav::pop();
            }
        },
        view()
            .gap_3()
            .child(when(
                move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                move || error_line(ui.error),
            ))
            .child(dynamic(move || {
                if let Some(review) = ui.prepared.get() {
                    install_review(review, ui, is_proposal)
                } else if ui.busy.get() {
                    text(copy("Checking extension…", "正在检查扩展…"))
                        .typo(Type::Body)
                        .text_color(color::muted())
                        .into_element()
                } else {
                    view().into_element()
                }
            })),
        review_footer(ui, target),
        None,
    )
}
mod content;
pub(crate) use content::*;
pub fn detail_page(id: String) -> NavPage {
    let ui = ReviewUi::new();
    let export_status = signal(None);
    let disclosures = DetailDisclosures::new();
    let title_id = id.clone();
    page(
        move || {
            ui.title()
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    extensions::get(&title_id)
                        .map(|e| e.manifest().name.clone())
                        .unwrap_or_else(|| copy("Extension", "扩展").into())
                })
                .into()
        },
        move || ui.back(),
        view()
            .gap_3()
            .child(when(
                move || ui.prepared.get().is_none() && ui.plan.get().is_none(),
                move || error_line(ui.error),
            ))
            .child(dynamic(move || {
                if let Some(p) = ui.prepared.get() {
                    return install_review(p, ui, false);
                }
                if let Some(plan) = ui.plan.get() {
                    return store_plan_body(plan);
                }
                extensions::get(&id)
                    .map(|e| detail_body(e, ui, export_status, disclosures))
                    .unwrap_or_else(|| {
                        text(copy(
                            "This extension is no longer installed.",
                            "这个扩展已卸载。",
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .into_element()
                    })
            })),
        review_footer(ui, None),
        None,
    )
}

pub(crate) use self::{
    content_page as extension_content_page, detail_page as extension_detail_page,
    feature_page as extension_feature_page, management_page as extensions_page,
    proposal_page as extension_proposal_page,
};
