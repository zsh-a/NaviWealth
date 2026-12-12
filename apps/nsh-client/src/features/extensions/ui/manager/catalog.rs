use super::*;
pub(super) fn store_plan_body(plan: StorePlan) -> AnyElement {
    let count = plan.entries.len();
    let current = plan.next;
    let final_name = plan
        .entries
        .last()
        .map(|entry| entry.name.clone())
        .unwrap_or_default();
    view().gap_4()
        .child(text(final_name).typo(Type::Title).text_color(color::ink()))
        .child(text(if count > 1 {
            copy("Required packages are listed first. Review each package and choose its access separately. Going back keeps completed installations and stops the remaining ones.",
                 "依赖扩展排列在前。请逐个审查并选择权限。返回将保留已完成的安装，并停止剩余安装。")
        } else {
            copy("Review the package's code and requested access before installing.", "安装前请审查扩展代码和请求的权限。")
        }).typo(Type::Body).text_color(color::body()))
        .child(card().px(px(space::CARD)).child(view().children(plan.entries.into_iter().enumerate().map(move |(index, entry)| {
            view().children((index > 0).then(|| hairline(0.0))).child(
                view().flex_row().items_center().gap_3().min_h(px(compact::ROW)).py_2()
                    .child(view().flex_1().gap_1().min_w(px(0.0))
                        .child(text(entry.name).typo(Type::Body).text_color(color::ink()))
                        .child(text(format!("v{}",entry.version)).typo(Type::Caption).text_color(color::muted())))
                    .child(text(if index < current {
                        copy("Complete", "已完成")
                    } else if index == current {
                        copy("Next", "待审查")
                    } else {
                        copy("Waiting", "待安装")
                    }).typo(Type::Subhead).text_color(if index < current { color::positive() } else { color::muted() }))
            )
        }))))
        .into_element()
}

pub(super) fn store_category(category: &str) -> &'static str {
    match category {
        "finance" => copy("Finance", "财务"),
        "health" => copy("Health", "健康"),
        "life" => copy("Life", "生活"),
        "import" => copy("Statement import", "账单导入"),
        _ => copy("Other", "其他"),
    }
}

pub(super) fn store_row(entry: store::StoreEntry, ui: ReviewUi, can_download: bool) -> AnyElement {
    let id = entry.id.clone();
    let glyph = extension_icon(&id, &entry.category);
    let installed = extensions::get(&id);
    let update = store::update_available(&id);
    let compatible = store::compatible(&entry);
    let state = if !compatible {
        Some(copy("Requires a newer app", "需要更新应用"))
    } else if update {
        Some(copy("Update available", "有更新"))
    } else if installed.is_some() {
        Some(copy("Installed", "已安装"))
    } else {
        None
    };
    let details = match state {
        Some(state) => format!("v{} · {state}", entry.version),
        None => format!("v{}", entry.version),
    };
    let state_tint = if !compatible || update {
        color::caution()
    } else if installed.is_some() {
        color::positive()
    } else {
        color::muted()
    };
    let description = if crate::i18n::catalog::is_zh() {
        entry.description_zh
    } else {
        entry.description_en
    };
    let action = if can_download && compatible && (installed.is_none() || update) {
        Some(
            Btn::tonal()
                .size(Size::Small)
                .label(move || {
                    if update {
                        copy("Update", "更新").into()
                    } else {
                        copy("Install", "安装").into()
                    }
                })
                .disabled(move || ui.busy.get())
                .on_press({
                    let id = id.clone();
                    move || ui.start_store(id.clone(), None)
                })
                .min_h(px(48.0))
                .into_element(),
        )
    } else if installed.is_some() {
        Some(
            Btn::ghost()
                .size(Size::Small)
                .label(|| copy("Manage", "管理").into())
                .disabled(move || ui.busy.get())
                .on_press({
                    let id = id.clone();
                    move || nav::push(Route::ExtensionDetail(id.clone()))
                })
                .min_h(px(48.0))
                .into_element(),
        )
    } else {
        None
    };
    view()
        .test_id(&format!("store-{id}"))
        .gap_1()
        .py_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(compact::GAP))
                .child(compact::glyph(glyph))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_baseline()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            text(entry.name)
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(text(details).typo(Type::Caption).text_color(state_tint)),
                )
                .children(action),
        )
        .child(
            text(description)
                .pl(px(compact::GLYPH_SLOT + compact::GAP))
                .typo(Type::Subhead)
                .text_color(color::muted()),
        )
        .into_element()
}

pub(super) fn store_body(ui: ReviewUi, query: Signal<String>) -> AnyElement {
    let can_download = store::is_configured();
    view()
        .gap_3()
        .child(
            view().flex_row().items_center().gap_1()
                .child(
                    text_input(query)
                        .test_id("extension-store-search")
                        .label(|| copy("Search extensions", "搜索扩展"))
                        .placeholder(|| copy("Search extensions", "搜索扩展"))
                        .min_w(px(0.0))
                        .flex_1(),
                )
                .child(when(
                    move || query.with(|q| !q.is_empty()),
                    move || IconBtn::new(Icon::Close, || copy("Clear search", "清空搜索").into())
                        .on_press(move || query.set(String::new())),
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        if !can_download {
                            copy(
                                "Offline catalog · downloads unavailable",
                                "离线目录 · 此版本不支持下载",
                            )
                        } else if ui.catalog_refreshed.get() {
                            copy("Catalog verified", "目录已验证")
                        } else {
                            copy(
                                "Offline directory. Refresh to check for updates.",
                                "离线目录。刷新以检查更新。",
                            )
                        }
                    })
                    .typo(Type::Subhead)
                    .text_color(color::muted())
                    .flex_1()
                    .min_w(px(0.0)),
                )
                .children(can_download.then(|| {
                    Btn::ghost()
                        .size(Size::Small)
                        .icon(Icon::Refresh)
                        .label(|| copy("Refresh", "刷新").into())
                        .busy(move || ui.busy.get())
                        .on_press(move || {
                            dismiss_keyboard();
                            ui.refresh_store();
                        })
                        .min_h(px(48.0))
                })),
        )
        .child(if can_download {
            note(copy(
                "Refresh, install and update requests fetch the public signed catalog and selected package; no personal records are sent.",
                "刷新、安装及更新仅请求公开签名目录和所选扩展包，不发送个人记录。",
            )).into_element()
        } else {
            Btn::tonal().size(Size::Small).icon(Icon::Archive)
                .label(|| copy("Import from file", "从文件导入").into())
                .busy(move || ui.busy.get())
                .on_press(move || {
                    dismiss_keyboard();
                    ui.pick(None);
                })
                .min_h(px(48.0))
                .into_element()
        })
        .child(dynamic(move || {
            let search = query.get().trim().to_lowercase();
            let entries: Vec<_> = store::entries()
                .into_iter()
                .filter(|entry| {
                    search.is_empty()
                        || [
                            entry.id.as_str(),
                            entry.name.as_str(),
                            entry.description_en.as_str(),
                            entry.description_zh.as_str(),
                        ]
                        .iter()
                        .any(|value| value.to_lowercase().contains(&search))
                })
                .collect();
            if entries.is_empty() {
                return view().py_4().items_center()
                    .child(text(copy("No matching extensions", "没有符合条件的扩展"))
                        .typo(Type::Body)
                        .text_color(color::muted()))
                    .into_element();
            }
            view()
                .gap_4()
                .children(
                    ["finance", "health", "life", "import"]
                        .into_iter()
                        .filter_map(move |category| {
                            let group = entries
                                .iter()
                                .filter(|entry| entry.category == category)
                                .cloned()
                                .collect::<Vec<_>>();
                            (!group.is_empty()).then(|| {
                                view()
                                    .gap_1()
                                    .child(crate::ui::surface::group_label(store_category(category)))
                                    .child(view().children(group.into_iter().enumerate().map(
                                        move |(index, entry)| {
                                            view()
                                                .children((index > 0).then(|| {
                                                    crate::ui::surface::inset_hairline(compact::GLYPH_SLOT + compact::GAP, 0.0)
                                                }))
                                                .child(store_row(entry, ui, can_download))
                                        },
                                    )))
                            })
                        }),
                )
                .into_element()
        }))
        .into_element()
}
