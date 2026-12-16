use super::*;
pub(super) fn permission_choices(
    manifest: &Manifest,
    added: Vec<Permission>,
    selected: Signal<Vec<Permission>>,
) -> AnyElement {
    let groups = capabilities(&added).collect::<Vec<_>>();
    let choices = groups
        .iter()
        .map(|group| {
            (
                format!("{}\n{}", group.label, group.description(manifest)),
                group.permissions.to_vec(),
            )
        })
        .chain(
            added
                .iter()
                .filter(|p| !groups.iter().any(|g| g.permissions.contains(p)))
                .map(|p| (permission_description(manifest, *p), vec![*p])),
        )
        .collect::<Vec<_>>();
    detail_kit::group(
        copy("New permissions", "新增权限"),
        view()
            .gap_2()
            .child(
                text(copy(
                    "New or expanded access is off by default. Turn on only the scope you want to grant.",
                    "新增或扩大的访问范围默认关闭，只开启你愿意授予的范围。",
                ))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .py_2(),
            )
            .children(choices.into_iter().map(move |(description, permissions)| {
                let assistant = permissions.contains(&Permission::AssistantTools);
                let checked = permissions.clone();
                view()
                    .child(hairline(0.0))
                    .child(bound_switch(
                        move || selected.with(|values| checked.iter().all(|p|values.contains(p))),
                        move |on| {
                            selected.update(|values| {
                                values.retain(|old| !permissions.contains(old));
                                if on {
                                    values.extend_from_slice(&permissions);
                                }
                            })
                        },
                        move || description.clone().into(),
                    ))
                    .children(assistant.then(assistant_tool_disclosure))
            })),
    )
    .into_element()
}
pub(super) fn assistant_tool_disclosure() -> impl IntoElement {
    text(copy("Your model can receive read-only results, context and approved Today facts in chat. Chat tasks can create local receipts but cannot change records or start another model request.","对话时，模型可能收到只读工具结果、上下文和已授权的今日数据。对话任务可生成本地凭证，不会另发模型请求或修改记录。")).typo(Type::Subhead).text_color(color::muted())
}
pub(super) fn permission_review(p: &Prepared, selected: Signal<Vec<Permission>>) -> AnyElement {
    let manifest = &p.package().manifest;
    if p.mode() == ReviewMode::Install {
        let (base, optional): (Vec<_>, Vec<_>) = p
            .added_permissions()
            .into_iter()
            .partition(|p| extensions::default_install_grant(*p));
        return view()
            .gap_4()
            .child(detail_kit::facts(
                copy("Permissions to grant", "将授予的权限"),
                base.into_iter()
                    .map(|p| (permission_label(p).into(), copy("Allow", "允许").into()))
                    .chain([(
                        copy("Private storage", "自有数据空间").into(),
                        copy("Always available", "始终开启").into(),
                    )])
                    .collect(),
            ))
            .children(
                (!optional.is_empty()).then(|| permission_choices(manifest, optional, selected)),
            )
            .into_element();
    }
    let retained = p.retained_permissions();
    let removed = p.removed_permissions();
    let added = p.added_permissions();
    view()
        .gap_4()
        .children((!retained.is_empty()).then(|| {
            detail_kit::facts(
                copy("Existing permissions", "已有权限"),
                retained
                    .into_iter()
                    .map(|(p, on)| {
                        (
                            permission_description(manifest, p),
                            if on {
                                copy("Keep allowed", "继续允许").into()
                            } else {
                                copy("Keep revoked", "继续撤销").into()
                            },
                        )
                    })
                    .collect(),
            )
        }))
        .children((!removed.is_empty()).then(|| {
            detail_kit::facts(
                copy("Removed permissions", "移除权限"),
                removed
                    .into_iter()
                    .map(|p| {
                        (
                            permission_label(p).into(),
                            copy("No access", "不再访问").into(),
                        )
                    })
                    .collect(),
            )
        }))
        .children((!added.is_empty()).then(|| permission_choices(manifest, added, selected)))
        .into_element()
}

pub(super) fn extension_name(id: &str) -> String {
    extensions::get(id)
        .map(|ext| ext.manifest().name.clone())
        .unwrap_or_else(|| id.to_owned())
}
pub(super) fn read_label(dep: &Dependency) -> String {
    format!(
        "{} {}",
        copy("Read from", "读取自"),
        extension_name(&dep.provider)
    )
}
pub(super) fn pair_scope(dep: &Dependency) -> String {
    let mut labels = Vec::new();
    if !dep.facts.is_empty() {
        labels.push(format!(
            "{}: {}",
            copy("Published facts", "公开事实"),
            dep.facts.join(", ")
        ));
    }
    if let Some(days) = dep.events_days {
        labels.push(format!(
            "{}: {} · {}",
            copy("Record kinds", "记录类型"),
            dep.record_kinds.join(", "),
            if days == 1 {
                copy("Today only", "仅今日").into()
            } else {
                format!("{} {days} {}", copy("Last", "最近"), copy("days", "天"))
            }
        ));
    }
    labels.extend(dep.services.iter().map(service_description));
    labels.join(if dep.services.is_empty() {
        " · "
    } else {
        "\n\n"
    })
}
pub(super) fn pair_review(p: &Prepared, selected: Signal<Vec<String>>) -> AnyElement {
    let kept = p.retained_pairs();
    let removed = p.removed_pairs();
    let added = p.added_pairs();
    view().gap_4()
        .children((!kept.is_empty()).then(||detail_kit::facts(copy("Existing shared access","已有共享授权"),kept.into_iter().map(|(dep,on)|(format!("{} · {}",read_label(&dep),pair_scope(&dep)),if on{copy("Keep allowed","继续允许").into()}else{copy("Keep revoked","继续撤销").into()})).collect())))
        .children((!removed.is_empty()).then(||detail_kit::facts(copy("Removed shared access","移除共享授权"),removed.into_iter().map(|dep|(format!("{} · {}",read_label(&dep),pair_scope(&dep)),copy("No access","不再访问").into())).collect())))
        .children((!added.is_empty()).then(||detail_kit::group(copy("New shared access","新增共享授权"),view().gap_2()
            .child(text(copy("Only explicitly selected extension pairs can share these declared data and services. Disabled by default.","仅你明确选择的扩展对可共享这些指定数据和服务，默认关闭。")).typo(Type::Subhead).text_color(color::muted()))
            .children(added.into_iter().map(move|dep|{
                let provider=dep.provider.clone();let read=provider.clone();let write=provider.clone();let label=read_label(&dep);
                view().gap_1().child(hairline(0.0)).child(if extensions::get(&provider).is_some(){bound_switch(move||selected.with(|values|values.contains(&read)),move|on|selected.update(|values|{values.retain(|old|old!=&write);if on{values.push(write.clone());}}),move||label.clone().into()).into_element()}else{text(format!("{label} · {}",copy("Provider not installed","未安装提供方"))).typo(Type::Body).text_color(color::muted()).into_element()}).child(text(pair_scope(&dep)).typo(Type::Subhead).text_color(color::muted())).children(service_dependency_issue(&dep).map(|reason| text(reason).typo(Type::Subhead).text_color(color::muted())))
            })))))
        .into_element()
}
pub(super) fn pair_rows(id: &str) -> Vec<(bool, extensions::PairDecision)> {
    extensions::outgoing_pairs(id)
        .into_iter()
        .map(|pair| (false, pair))
        .chain(
            extensions::incoming_pairs(id)
                .into_iter()
                .map(|pair| (true, pair)),
        )
        .collect()
}
pub(super) fn pair_section(
    rows: Vec<(bool, extensions::PairDecision)>,
    error: Signal<Option<String>>,
) -> Option<AnyElement> {
    if rows.is_empty() {
        return None;
    }
    Some(
        detail_kit::group(
            copy("Shared access", "共享授权"),
            view().gap_2().children(rows.into_iter().enumerate().map(
                move |(index, (incoming, pair))| {
                    let dep = pair.dependency;
                    let reader = pair.reader;
                    let label = if incoming {
                        format!(
                            "{} {} {}",
                            copy("Allow", "允许"),
                            extension_name(&reader),
                            copy("to read", "读取")
                        )
                    } else {
                        read_label(&dep)
                    };
                    let read_reader = reader.clone();
                    let read_dep = dep.clone();
                    let write_dep = dep.clone();
                    let available = extensions::get(&dep.provider).is_some();
                    view()
                        .gap_1()
                        .children((index > 0).then(|| hairline(0.0)))
                        .child(if available {
                            bound_switch(
                                move || {
                                    extensions::outgoing_pairs(&read_reader)
                                        .iter()
                                        .any(|pair| pair.dependency == read_dep && pair.granted)
                                },
                                move |on| {
                                    if let Err(problem) =
                                        extensions::set_pair_granted(&reader, &write_dep, on)
                                    {
                                        error.set(Some(problem));
                                    }
                                },
                                move || label.clone().into(),
                            )
                            .into_element()
                        } else {
                            text(format!(
                                "{label} · {}",
                                copy("Provider not installed", "未安装提供方")
                            ))
                            .typo(Type::Body)
                            .text_color(color::muted())
                            .into_element()
                        })
                        .child(
                            text(pair_scope(&dep))
                                .typo(Type::Subhead)
                                .text_color(color::muted()),
                        )
                        .children(service_dependency_issue(&dep).map(|reason| {
                            text(reason).typo(Type::Subhead).text_color(color::muted())
                        }))
                },
            )),
        )
        .into_element(),
    )
}

pub(super) fn install_review(p: Prepared, ui: ReviewUi, proposal: bool) -> AnyElement {
    let package = p.package();
    let manifest = &package.manifest;
    let manifest_json = serde_json::to_string_pretty(package.manifest_json()).unwrap_or_default();
    let script = package.script.clone();
    let root = package.root().to_owned();
    let subtitle = p
        .previous_version()
        .map(|old| format!("v{old} → v{}", manifest.version))
        .unwrap_or_else(|| {
            format!(
                "v{} · {}",
                manifest.version,
                if proposal {
                    copy("AI-generated proposal", "AI 生成提案")
                } else if ui.plan.get_untracked().is_some() {
                    copy("Official Store", "官方扩展商店")
                } else {
                    copy("Imported package", "外来扩展")
                }
            )
        });
    let permission_body = permission_review(&p, ui.selected);
    let pair_body = pair_review(&p, ui.selected_pairs);
    view().gap_4()
        .child(view().gap_2()
        .child(detail_kit::identity(extension_icon(&manifest.id, ""), manifest.name.clone(), subtitle))
        .children(ui.plan.get_untracked().map(|plan| text(format!("{} {}/{}", copy("Installation plan", "安装计划"), plan.next + 1, plan.entries.len())).typo(Type::Subhead).text_color(color::muted())))
        .child(note(copy("Native modules run in the application's runtime. Install only code you trust. The module has not been executed during this review.", "原生扩展与应用共用运行时。请只安装你信任的代码。本次检查未执行模块。")))
        .child(p.replacing_incompatible().then(|| note(copy("This replaces unreadable package code and incompatible archived revisions. Your retained extension data stays. Choose access again; previous grants are not reused.", "这会替换无法读取的扩展代码，并移除不兼容的历史版本。保留扩展数据，请重新选择权限；不会沿用以前的授权。"))))
        )
        .child(permission_body)
        .child(pair_body)
        .child(detail_kit::facts(copy("Mounts", "挂载位置"), mounts(manifest, None)))
        .children((!manifest.record_kinds.is_empty()).then(|| detail_kit::facts(copy("Record kinds", "记录类型"), kind_rows(manifest))))
        .children(manifest.private_data.as_ref().map(|schema| {
            let mut rows = vec![(copy("Schema version", "数据结构版本").into(),schema.version.to_string())];
            rows.extend(schema.tables.iter().map(|table| (table.name.clone(),format!("{} {} · {} {}",table.fields.len(),copy("fields","字段"),table.indexes.len(),copy("indexes","索引")))));
            detail_kit::facts(copy("Private tables", "自有数据表"),rows)
        }))
        .child(detail_kit::facts(copy("Compatibility and tests", "兼容与测试"), vec![(copy("Host API", "宿主 API").into(), format!("v{}", manifest.api)), (copy("Package manifest", "扩展清单").into(), copy("Passed", "通过").into()), (copy("Verified signing root", "已验证签名根密钥").into(), root)]))
        .child(Btn::ghost().label(move || if ui.code.get() { copy("Hide manifest and code", "收起清单与代码").into() } else { copy("View manifest and code", "查看清单与代码").into() }).on_press(move || ui.code.update(|v| *v = !*v)))
        .child(when(move || ui.code.get(), move || card().p(px(space::CARD)).gap_3().child(text(manifest_json.clone()).typo(Type::Caption).text_color(color::body())).child(hairline(0.0)).child(text(script.clone()).typo(Type::Caption).text_color(color::body()))))
        .into_element()
}

pub(super) fn install_action(
    reviewed: Prepared,
    ui: ReviewUi,
    proposal: Option<assistant::ExtensionProposalTarget>,
) -> impl IntoElement {
    let mode = reviewed.mode();
    Btn::primary()
        .label(move || {
            match mode {
                ReviewMode::Install => copy("Install and enable", "安装并启用"),
                ReviewMode::Update => copy("Apply update", "确认更新"),
                ReviewMode::Rollback => copy("Apply rollback", "确认回滚"),
            }
            .into()
        })
        .busy(move || ui.busy.get())
        .on_press(move || {
            if ui.busy.get_untracked() {
                return;
            }
            ui.busy.set(true);
            ui.error.set(None);
            let reviewed = reviewed.clone();
            let selected = ui.selected.get_untracked();
            let selected_pairs = ui.selected_pairs.get_untracked();
            let target = proposal.clone();
            tasks::spawn_app(async move {
                let result = if let Some(target) = &target {
                    extensions::commit_with_pairs(
                        reviewed,
                        selected,
                        selected_pairs,
                        |tx| assistant::finish_extension_in_transaction(tx, target),
                        assistant::publish_extension_completion,
                    )
                    .await
                } else {
                    extensions::commit_pairs(reviewed, selected, selected_pairs).await
                };
                match result {
                    Ok(()) => {
                        ui.prepared.try_set(None);
                        ui.busy.try_set(false);
                        if let Some(target) = target
                            && nav::open().last()
                                == Some(&Route::ExtensionProposal {
                                    session_id: target.session_id,
                                    proposal_id: target.proposal_id,
                                })
                        {
                            nav::pop();
                        } else {
                            ui.store_committed();
                        }
                    }
                    Err(e) => {
                        ui.error.try_set(Some(e));
                        ui.busy.try_set(false);
                    }
                }
            });
        })
}

pub(super) fn review_footer(
    ui: ReviewUi,
    proposal: Option<assistant::ExtensionProposalTarget>,
) -> impl IntoElement {
    dynamic(move || {
        if let Some(review) = ui.prepared.get() {
            return task_footer(
                view()
                    .gap_2()
                    .child(error_line(ui.error))
                    .child(install_action(review, ui, proposal.clone())),
            )
            .into_element();
        }
        if let Some(plan) = ui.plan.get() {
            let name = plan.entries[plan.next].name.clone();
            return task_footer(
                view().gap_2().child(error_line(ui.error)).child(
                    Btn::primary()
                        .label(move || format!("{} {name}", copy("Review", "审查")).into())
                        .busy(move || ui.busy.get())
                        .on_press(move || ui.review_next()),
                ),
            )
            .into_element();
        }
        view().into_element()
    })
}
