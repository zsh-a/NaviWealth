use super::*;
#[derive(Clone, Copy)]
pub(super) struct DetailDisclosures {
    permissions: Signal<bool>,
    scopes: Signal<bool>,
    package: Signal<bool>,
    data: Signal<bool>,
}

impl DetailDisclosures {
    pub(super) fn new() -> Self {
        Self {
            permissions: signal(false),
            scopes: signal(false),
            package: signal(false),
            data: signal(false),
        }
    }
}

pub(super) fn detail_body(
    ext: Extension,
    ui: ReviewUi,
    export_status: Signal<Option<crate::features::extensions::ui::extension_export::ExportStatus>>,
    disclosures: DetailDisclosures,
) -> AnyElement {
    use crate::features::settings::ui::overview::setting_details_row;
    let busy = ui.busy;
    let error = ui.error;
    let manifest = ext.manifest();
    let id = manifest.id.clone();
    let toggle_id = id.clone();
    let uninstall_id = id.clone();
    let update_id = id.clone();
    let ai_id = id.clone();
    let ai_version = manifest.version.clone();
    let bundled_id = id.clone();
    let store_id = id.clone();
    let can_download = store::is_configured();
    let manage_id = id.clone();
    let version_id = id.clone();
    let enabled = ext.enabled;
    let kinds = extensions::package_kinds(&id);
    let pinned = kinds
        .iter()
        .filter(|kind| kind.kind.pinned && !kind.archived)
        .count();
    let current_kind_rows: Vec<_> = kinds
        .into_iter()
        .map(|kind| {
            let mut value = kind_value(&kind.kind.value);
            if kind.archived {
                value.push_str(" · ");
                value.push_str(copy("Archived", "已归档"));
            }
            (kind.kind.name, value)
        })
        .collect();
    let groups = capabilities(&manifest.permissions).collect::<Vec<_>>();
    let mut has_scopes = !groups.is_empty();
    let scopes = disclosures.scopes;
    let shortcuts = groups
        .iter()
        .copied()
        .map(|group| {
            let expected = ext.clone();
            let on = group.enabled(&ext.granted);
            let partial = !on && group.permissions.iter().any(|p| ext.granted.contains(p));
            let label = if partial {
                format!("{} · {}", group.label, copy("Partial access", "部分授权"))
            } else {
                group.label.to_owned()
            };
            view()
                .child(hairline(0.0))
                .child(bound_switch(
                    move || on,
                    move |on| {
                        if let Err(e) = extensions::set_grants(&expected, group.permissions, on) {
                            error.set(Some(e));
                        }
                    },
                    move || label.clone().into(),
                ))
                .children((!on).then(|| {
                    let summary = group.summary(manifest);
                    when(
                        move || !scopes.get(),
                        move || {
                            text(summary.clone())
                                .typo(Type::Subhead)
                                .text_color(color::muted())
                                .pb_2()
                        },
                    )
                }))
        })
        .collect::<Vec<_>>();
    let permissions = manifest
        .permissions
        .iter()
        .copied()
        .map(|p| {
            let read_id = id.clone();
            let expected = ext.clone();
            let grouped = groups.iter().any(|g| g.permissions.contains(&p));
            let description = permission_description(manifest, p);
            let detail = description
                .split_once('\n')
                .map(|(_, detail)| detail.to_owned());
            // Only collapse already approved scope descriptions. Show the full scope
            // before enabling, and keep network destinations and device access visible.
            let collapsible = ext.granted.contains(&p)
                && !matches!(
                    p,
                    Permission::RunIntegration
                        | Permission::UseBle
                        | Permission::SourceTasks
                        | Permission::FileTasks
                );
            has_scopes |= collapsible && detail.is_some();
            when(
                move || !grouped || scopes.get(),
                move || {
                    let read_id = read_id.clone();
                    let expected = expected.clone();
                    view()
                        .gap_1()
                        .child(hairline(0.0))
                        .child(bound_switch(
                            move || {
                                extensions::get(&read_id).is_some_and(|e| e.granted.contains(&p))
                            },
                            move |on| {
                                if let Err(e) = extensions::set_grants(&expected, &[p], on) {
                                    error.set(Some(e));
                                }
                            },
                            move || permission_label(p).into(),
                        ))
                        .children(detail.clone().map(|detail| {
                            when(
                                move || !collapsible || scopes.get(),
                                move || {
                                    text(detail.clone())
                                        .typo(Type::Subhead)
                                        .text_color(color::muted())
                                        .pb_2()
                                },
                            )
                        }))
                        .children((p == Permission::AssistantTools).then(assistant_tool_disclosure))
                },
            )
        })
        .collect::<Vec<_>>();
    // Keep the active extension UI mounted while query/action activity,
    // facts and audit history update; only those small sections refresh.
    let status_extension = ext.clone();
    let open_id = id.clone();
    let settings = manifest
        .slots
        .contains(&Slot::Settings)
        .then(|| {
            use_context::<crate::shell::native_slots::NativeSlots>()
                .and_then(|slots| slots.settings)
        })
        .flatten();
    let can_open_page = ext.enabled && manifest.slots.contains(&Slot::ExtensionPage);
    // A settings contribution owns its contextual link (e.g. Health trends).
    // Keep the generic entry reachable under package details for custom modules.
    let custom = settings.is_some() && enabled;
    let mut open_page = can_open_page.then(|| {
        dynamic(move || {
            let page_id = open_id.clone();
            view().children((extensions::management_running(&open_id)).then(|| {
                Btn::tonal()
                    .icon(Icon::Link)
                    .label(|| copy("Open extension page", "打开扩展页面").into())
                    .on_press(move || {
                        if let Err(error) = nav::open_extension_root(&page_id) {
                            crate::ui::toast::show_toast(error, None);
                        }
                    })
                    .mt_2()
                    .mb_2()
            }))
        })
    });
    let pair_id = id.clone();
    let pairs = computed(move || pair_rows(&pair_id));
    let facts_id = id.clone();
    let audits_id = id.clone();
    let data_id = id.clone();
    let has_kinds = !manifest.record_kinds.is_empty() || manifest.owner_defined_kinds;
    let summary_id = stored(id.clone());
    let permission_body = view()
        .gap_3()
        .child(
            view()
                .child(
                    view()
                        .min_h(px(48.0))
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            text(copy("Private storage", "自有数据空间"))
                                .typo(Type::Body)
                                .text_color(color::ink())
                                .flex_1()
                                .min_w(px(0.0)),
                        )
                        .child(
                            text(copy("Always on", "始终开启"))
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                        ),
                )
                .children(shortcuts)
                .child(has_scopes.then(|| {
                    let granular = !groups.is_empty();
                    crate::ui::surface::disclosure(scopes, move || {
                        if granular {
                            copy("Individual permissions", "逐项管理权限").into()
                        } else {
                            copy("Granted access details", "已授权范围").into()
                        }
                    })
                }))
                .children(permissions),
        )
        .child(dynamic(move || {
            view().children(pair_section(pairs.get(), error))
        }));
    let version_label = stored(version_title(&id, &manifest.version));
    let package_body = view()
        .gap_3()
        .child(if custom { open_page.take() } else { None })
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .style_when(
                    || font_scale() > 1.2 || window().width.0 < 350.0,
                    |s| s.flex_col(),
                )
                .child(
                    Btn::secondary()
                        .icon(Icon::Archive)
                        .label(|| copy("Update from file", "从文件更新").into())
                        .disabled(move || busy.get())
                        .on_press(move || ui.pick(Some(update_id.clone())))
                        .flex_grow(1.0),
                )
                .child(
                    Btn::ghost()
                        .icon(Icon::Conversation)
                        .label(|| copy("Edit with AI", "用 AI 修改").into())
                        .on_press(move || {
                            crate::features::assistant::ui::ask(&format!(
                                "{} {ai_id} v{ai_version}. ",
                                copy("Revise extension", "修改扩展")
                            ))
                        })
                        .flex_grow(1.0),
                ),
        )
        .child(dynamic(move || {
            view().children(extensions::bundled_update(&bundled_id).map(|version| {
                let bundled_id = bundled_id.clone();
                view()
                    .gap_2()
                    .child(
                        text(format!(
                            "{} · v{version}",
                            copy("Built-in update available", "有内置更新")
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                    )
                    .child(
                        Btn::tonal()
                            .label(|| copy("Review built-in update", "审查内置更新").into())
                            .busy(move || busy.get())
                            .on_press(move || ui.bundled(bundled_id.clone())),
                    )
            }))
        }))
        .child(dynamic(move || {
            let Some(entry) = store::entry(&store_id).filter(|_| can_download) else {
                return view().into_element();
            };
            let id = store_id.clone();
            if store::update_available(&id) {
                view()
                    .gap_2()
                    .child(
                        text(format!(
                            "{} · v{}",
                            copy("Store update available", "有商店更新"),
                            entry.version
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                    )
                    .child(
                        Btn::tonal()
                            .label(|| copy("Review Store update", "审查商店更新").into())
                            .busy(move || ui.busy.get())
                            .on_press(move || ui.start_store(id.clone(), None)),
                    )
                    .into_element()
            } else {
                Btn::ghost()
                    .label(|| copy("Check Store updates", "检查商店更新").into())
                    .busy(move || ui.busy.get())
                    .on_press(move || ui.refresh_store())
                    .into_element()
            }
        }))
        .child(dynamic(move || version_history(version_id.clone(), ui)))
        .child(detail_kit::facts(
            copy("Mounts", "挂载位置"),
            mounts(manifest, Some(pinned)),
        ))
        .child(detail_kit::facts(
            copy("Compatibility and tests", "兼容与测试"),
            vec![
                (
                    copy("Host API", "宿主 API").into(),
                    format!("v{}", manifest.api),
                ),
                (
                    copy("Package manifest", "扩展清单").into(),
                    copy("Passed", "通过").into(),
                ),
            ],
        ))
        .child(detail_kit::delete_action(|| copy("Uninstall extension", "卸载扩展").into(), move || busy.get(), move || {
            let id = uninstall_id.clone();
            let dialog = nsh_base::alert_dialog().title(copy("Uninstall extension?", "卸载扩展？"))
                .description(copy("Its contributions will disappear. You can keep its private data and reviewed versions for a future installation.", "卸载后挂载的内容会消失；可以保留数据和已审查版本供重新安装时使用。"))
                .cancel("cancel", copy("Cancel", "取消"))
                .action("export", copy("Export first", "先导出"))
                .action("keep", copy("Uninstall and keep data", "卸载并保留数据"))
                .destructive("delete", copy("Uninstall and delete data", "卸载并删除数据")).action_sheet().show();
            spawn(async move {
                let Ok(answer) = dialog.await else { return; };
                let keep = match answer.action.as_deref() {
                    Some("export") => {
                        disclosures.data.try_set(true);
                        crate::features::extensions::ui::extension_export::choose(id, busy, error, export_status);
                        return;
                    }
                    Some("keep") => true, Some("delete") => false, _ => return
                };
                match extensions::uninstall(&id, keep) { Ok(()) => nav::pop(), Err(e) => { error.try_set(Some(e)); } };
            });
        }));
    let data_body = view()
        .gap_3()
        .child(dynamic(move || {
            let count = extensions::record_count(&data_id);
            let mut rows = vec![(
                copy("Private storage", "自有数据空间").into(),
                format!("{} B", extensions::storage_bytes(&data_id)),
            )];
            if count > 0 || has_kinds {
                rows.push((copy("Event records", "事件记录").into(), count.to_string()));
            }
            rows.extend(
                extensions::private_table_counts(&data_id)
                    .into_iter()
                    .map(|(name, count)| (name, format!("{} {}", count, copy("rows", "条记录")))),
            );
            rows.push((
                copy("Encrypted backup", "加密备份").into(),
                copy("Included", "已包含").into(),
            ));
            detail_kit::facts(copy("Data", "数据"), rows)
        }))
        .child(crate::features::extensions::ui::extension_export::action(
            id.clone(),
            busy,
            error,
            export_status,
        ))
        .children(
            (!current_kind_rows.is_empty())
                .then(|| detail_kit::facts(copy("Record kinds", "记录类型"), current_kind_rows)),
        )
        .child(dynamic(move || {
            let today = clock::today();
            let rows = extensions::facts()
                .into_iter()
                .chain(extensions::event_facts(today.plus_days(-6), today, true))
                .filter(|(x, _, _)| x == &facts_id)
                .map(|(_, _, fact)| (fact.label, copy("Review may cite", "回顾解读可引用").into()))
                .collect::<Vec<_>>();
            view().children(
                (!rows.is_empty())
                    .then(|| detail_kit::facts(copy("Published facts", "公开的事实"), rows)),
            )
        }))
        .child(dynamic(move || {
            let mut previous_day = None;
            let audits = extensions::recent(&audits_id)
                .into_iter()
                .map(|(ms, event)| {
                    let day = clock::day_of(ms);
                    let time = clock::time_label(ms);
                    let stamp = if previous_day.replace(day) == Some(day) {
                        time
                    } else {
                        format!("{day} {time}")
                    };
                    (audit_label(&event).into(), stamp)
                })
                .collect::<Vec<_>>();
            view().children(
                (!audits.is_empty())
                    .then(|| detail_kit::facts(copy("Recent activity", "最近调用"), audits)),
            )
        }));
    let identity = view()
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(60.0))
        .py_2()
        .child(compact::glyph(extension_icon(&id, "")))
        .child(dynamic(move || {
            text(status(&status_extension))
                .typo(Type::Headline)
                .text_color(
                    if extensions::management_running(&status_extension.manifest().id) {
                        color::ink()
                    } else {
                        status_tint(&status_extension)
                    },
                )
                .flex_1()
                .min_w(px(0.0))
        }))
        .child(
            Btn::secondary()
                .size(Size::Small)
                .label(move || {
                    if enabled {
                        copy("Disable", "停用").into()
                    } else {
                        copy("Enable", "启用").into()
                    }
                })
                .busy(move || busy.get())
                .on_press(move || set_enabled(toggle_id.clone(), !enabled, busy, error)),
        );
    let status_panel = crate::ui::surface::group().child(identity).child(open_page);
    let management = view()
        .overflow_hidden()
        .children(
            manifest
                .page_tab
                .map(|tab| tab_choice(tab, id.clone(), error)),
        )
        .children(
            manifest
                .entry_points
                .iter()
                .filter_map(|entry| extensions::registry::providers::selectable_entry(entry.kind))
                .map(|key| entry_choice(key, id.clone(), error)),
        )
        .children(
            (manifest.owner_defined_kinds && !manifest.has_tracker_page()).then(|| {
                Btn::ghost()
                    .label(|| copy("Manage event kinds", "管理事件类型").into())
                    .disabled(move || busy.get() || !extensions::can_manage_kinds(&manage_id))
                    .on_press({
                        let id = id.clone();
                        move || {
                            crate::features::extensions::ui::extension_surfaces::manage_event_kinds(
                                id.clone(),
                            )
                        }
                    })
            }),
        )
        .child(setting_details_row(
            Icon::Lock,
            || copy("Permissions", "权限"),
            move || {
                summary_id.with(|id| {
                    extensions::get(id).map_or_else(String::new, |ext| {
                        let (shared, shared_granted) = pairs.with(|rows| {
                            (
                                rows.len(),
                                rows.iter().filter(|(_, pair)| pair.granted).count(),
                            )
                        });
                        let total = ext.manifest().permissions.len() + shared;
                        let granted = ext
                            .manifest()
                            .permissions
                            .iter()
                            .filter(|p| ext.granted.contains(p))
                            .count()
                            + shared_granted;
                        if total == 0 {
                            copy("No requested access", "无需授权").into()
                        } else {
                            format!("{granted}/{total} {}", copy("granted", "已授权"))
                        }
                    })
                })
            },
            color::muted,
            disclosures.permissions,
            permission_body,
        ))
        .child(crate::features::settings::ui::kit::row_divider())
        .child(setting_details_row(
            Icon::Archive,
            || copy("Package & versions", "扩展包与版本"),
            move || {
                summary_id.with(|id| {
                    let update = extensions::bundled_update(id).is_some()
                        || (can_download && store::update_available(id));
                    if update {
                        copy("Update available", "有可用更新").into()
                    } else {
                        version_label.get()
                    }
                })
            },
            move || {
                summary_id.with(|id| {
                    if extensions::bundled_update(id).is_some()
                        || (can_download && store::update_available(id))
                    {
                        color::caution()
                    } else {
                        color::muted()
                    }
                })
            },
            disclosures.package,
            package_body,
        ))
        .child(crate::features::settings::ui::kit::row_divider())
        .child(setting_details_row(
            Icon::List,
            || copy("Data & activity", "数据与活动"),
            || copy("Export & logs", "导出与日志").into(),
            color::muted,
            disclosures.data,
            data_body,
        ));
    let mut body = view()
        .gap(px(space::SECTION))
        .children(device_access(&ext, true));
    if let Some(slot) = settings.filter(|_| enabled) {
        body = body.child(slot.element());
    }
    // The extension's own controls come first. Keep launch and service
    // state together, separate from access, versions and stored data.
    body.child(status_panel)
        .child(crate::ui::surface::group().child(management))
        .into_element()
}

fn version_title(id: &str, version: &str) -> String {
    if is_core_extension(id) {
        format!("v{version}")
    } else {
        format!("v{version} · {}", copy("Local package", "本地扩展"))
    }
}

fn version_history(id: String, ui: ReviewUi) -> impl IntoElement {
    let mut rows = view();
    let mut previous_day = None;
    for version in extensions::history(&id) {
        let revision = version.version;
        if let Some(ms) = version.archived_at_ms {
            let day = clock::day_of(ms);
            if previous_day.replace(day) != Some(day) {
                rows = rows.child(
                    text(format!("{} · {day}", copy("Archived", "已归档")))
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .pt_3()
                        .role(AccessibilityRole::Header),
                );
            }
        }
        let current = version.archived_at_ms.is_none();
        let title = if current {
            version_title(&id, &revision)
        } else {
            format!("v{revision}")
        };
        let action = if current || version.retired {
            text(if current {
                copy("Current", "当前")
            } else {
                copy("Requires retired host", "需要旧版宿主")
            })
            .typo(Type::Subhead)
            .text_color(if current {
                color::positive()
            } else {
                color::muted()
            })
            .into_element()
        } else {
            let target = id.clone();
            let label = format!("{} v{revision}", copy("Rollback to", "回滚到"));
            Btn::ghost()
                .label(|| copy("Rollback", "回滚").into())
                .disabled(move || ui.busy.get())
                .on_press(move || ui.rollback(target.clone(), revision.clone()))
                .accessibility_label(move || Some(label.clone().into()))
                .into_element()
        };
        rows = rows.child(
            view()
                .flex_row()
                .items_center()
                .flex_wrap()
                .gap_2()
                .min_h(px(compact::ROW))
                .child(
                    text(title)
                        .typo(Type::Body)
                        .text_color(color::ink())
                        .flex_1()
                        .min_w(px(96.0)),
                )
                .child(action),
        );
    }
    rows
}
pub(super) fn audit_label(event: &str) -> &'static str {
    match event {
        "contract-passed" => copy("Contract check passed", "契约检查通过"),
        "contract-failed" => copy("Contract check failed", "契约检查未通过"),
        "ran" => copy("Foreground run", "前台运行"),
        "action-ran" => copy("Owner action completed", "已完成你的操作"),
        "effect-failed" => copy("Host request failed", "宿主请求失败"),
        "effect-limit" => copy("Host request limit reached", "已达宿主请求上限"),
        "private-data-failed" => copy("Private data could not be read", "无法读取自有数据"),
        "run-failed" | "storage-failed" => copy("Run failed", "运行失败"),
        "runtime-disabled" => copy("Disabled after failures", "连续失败后停用"),
        "enabled" => copy("Enabled", "已启用"),
        "disabled" => copy("Disabled", "已停用"),
        "grant-added" => copy("Permission granted", "授予权限"),
        "grant-revoked" => copy("Permission revoked", "撤销权限"),
        "installed" => copy("Installed", "已安装"),
        "uninstalled" => copy("Uninstalled", "已卸载"),
        "event-recorded" => copy("Event recorded", "记录事件"),
        "event-updated" => copy("Event edited", "修改追踪记录"),
        "event-removed" => copy("Event removed", "删除事件"),
        "event-restored" => copy("Event restored", "恢复事件"),
        "updated" => copy("Version updated", "版本更新"),
        "rolled-back" => copy("Version rolled back", "版本回滚"),
        "event-kind-added" => copy("Event kind added", "新增事件类型"),
        "event-kind-updated" => copy("Event kind updated", "修改事件类型"),
        "suggestion-dismissed" => copy("Suggestion dismissed", "已关闭建议"),
        "statement-parsed" => copy("Statement parsed", "已解析账单"),
        "statement-parse-failed" => copy("Statement parse failed", "账单解析失败"),
        "pair-granted" => copy("Shared access granted", "授予共享访问"),
        "pair-revoked" => copy("Shared access revoked", "撤销共享访问"),
        "control-changed" => copy("Extension setting changed", "修改扩展设置"),
        "model-review-requested" => copy("Event review requested", "请求事件解读"),
        "model-review-discarded" => copy("Event review discarded", "丢弃事件解读"),
        "model-review-failed" => copy("Event review failed", "事件解读失败"),
        "model-review-completed" => copy("Event review completed", "事件解读完成"),
        "source-task-requested" => copy("Public search sent", "已发送公开搜索"),
        "source-task-cancelled" => copy("Public search cancelled", "已取消公开搜索"),
        "source-task-discarded" => copy("Public search discarded", "已丢弃公开搜索结果"),
        "source-task-failed" => copy("Public search failed", "公开搜索失败"),
        "source-task-completed" => copy("Public search completed", "公开搜索完成"),
        "file-task-requested" => copy("File selection opened", "已打开文件选择"),
        "file-task-cancelled" => copy("File selection cancelled", "已取消文件选择"),
        "file-task-discarded" => copy("File selection discarded", "已丢弃文件选择"),
        "file-task-failed" => copy("File read failed", "文件读取失败"),
        "file-task-completed" => copy("Selected file read", "已读取所选文件"),
        "model-task-requested" => copy("AI task sent", "已发送 AI 任务"),
        "model-task-cancelled" => copy("AI task cancelled", "已取消 AI 任务"),
        "model-task-discarded" => copy("AI task result discarded", "已丢弃 AI 任务结果"),
        "model-task-failed" => copy("AI task failed", "AI 任务失败"),
        "model-task-completed" => copy("AI task completed", "AI 任务已完成"),
        "service-ran" => copy("Read-only service evaluated", "已执行只读服务"),
        "service-failed" => copy("Read-only service failed", "只读服务执行失败"),
        "foreground-ran" => copy("Foreground event checked", "已检查前台事件"),
        "foreground-failed" => copy("Foreground event failed", "前台事件处理失败"),
        "foreground-dismissed" => copy("Event suggestion dismissed", "已关闭事件建议"),
        "foreground-applied" => copy("Event suggestion applied", "已应用事件建议"),
        "import-hook-ran" => copy("Import checked", "账单检查完成"),
        "import-hook-failed" => copy("Import check failed", "账单检查失败"),
        "import-hook-updated" => copy("Import suggestion accepted", "接受账单建议"),
        "import-hook-ignored" => copy("Import suggestion ignored", "忽略账单建议"),
        "statement-enriched" => copy("Statement enrichment suggested", "生成账单补全建议"),
        "statement-enrichment-failed" => copy("Statement enrichment failed", "账单补全失败"),
        "statement-enrichment-applied" => copy("Statement suggestion accepted", "接受账单补全建议"),
        "assistant-tool-requested" => copy("Assistant tool requested", "请求对话工具"),
        "assistant-tool-ran" => copy("Assistant tool completed", "对话工具完成"),
        "assistant-tool-failed" => copy("Assistant tool failed", "对话工具失败"),
        "assistant-tool-discarded" => copy("Assistant tool discarded", "丢弃对话工具结果"),
        _ => copy("Activity", "活动"),
    }
}
