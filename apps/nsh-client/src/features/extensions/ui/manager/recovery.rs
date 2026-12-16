use super::*;
pub fn provider_recovery(key: extensions::registry::providers::ProviderKey) -> AnyElement {
    dynamic(move || {
        let id = key.default_id();
        let installed = extensions::get(id);
        view()
            .test_id("provider-unavailable")
            .gap_3()
            .child(
                card()
                    .p_4()
                    .gap_3()
                    .child(
                        text(copy("Feature provider unavailable", "功能提供者不可用"))
                            .typo(Type::Headline)
                            .text_color(color::ink()),
                    )
                    .child(note(match &installed {
                        None => copy(
                            "Install the extension to use this feature.",
                            "安装对应扩展后即可使用。",
                        ),
                        Some(ext) if ext.bundled() => copy(
                            "Enable the built-in extension to continue.",
                            "启用内置扩展后即可继续。",
                        ),
                        Some(_) => copy(
                            "Check that the extension is enabled and has access.",
                            "请检查扩展是否已启用并获得所需权限。",
                        ),
                    }))
                    .child(
                        Btn::primary()
                            .label(move || {
                                if installed.is_some() {
                                    copy("Manage extension", "管理扩展")
                                } else {
                                    copy("Manage extensions", "管理扩展列表")
                                }
                                .into()
                            })
                            .on_press(move || {
                                if extensions::get(id).is_some() {
                                    nav::push(Route::ExtensionDetail(id.into()));
                                } else {
                                    nav::push(Route::Extensions);
                                }
                            }),
                    ),
            )
            .into_element()
    })
    .into_element()
}

pub fn provider_recovery_page(
    kind: navi_extensions::EntryPointKind,
    params: std::collections::BTreeMap<String, navi_extensions::RouteParam>,
) -> NavPage {
    let key = ProviderKey::for_entry(kind);
    let ui = ReviewUi::new();
    let destination = FeatureDestination { kind, params };
    page(
        move || {
            ui.title()
                .unwrap_or_else(|| copy("Extension provider", "扩展提供者"))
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
                let offer = (!key.is_core() && extensions::get(key.default_id()).is_none())
                    .then(|| store::entry(key.default_id()))
                    .flatten();
                if let Some(entry) = offer {
                    let description = if crate::i18n::catalog::is_zh() {
                        entry.description_zh
                    } else {
                        entry.description_en
                    };
                    let id = entry.id;
                    let can_download = store::is_configured();
                    let target = destination.clone();
                    return view()
                        .test_id("provider-unavailable")
                        .gap_3()
                        .child(text(entry.name).typo(Type::Title).text_color(color::ink()))
                        .child(text(description).typo(Type::Body).text_color(color::body()))
                        .child(
                            text(copy(
                                "Install this optional extension to open the feature.",
                                "安装此可选扩展后即可使用该功能。",
                            ))
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                        )
                        .child(
                            Btn::primary()
                                .label(move || {
                                    if can_download {
                                        copy("Install and open", "安装并打开")
                                    } else {
                                        copy("Import from file", "从文件导入")
                                    }
                                    .into()
                                })
                                .busy(move || ui.busy.get())
                                .on_press(move || {
                                    if can_download {
                                        ui.start_store(id.clone(), Some(target.clone()));
                                    } else {
                                        ui.pick(Some(id.clone()));
                                    }
                                }),
                        )
                        .child(
                            Btn::ghost()
                                .label(|| copy("Manage extensions", "管理扩展列表").into())
                                .disabled(move || ui.busy.get())
                                .on_press(|| nav::push(Route::Extensions)),
                        )
                        .into_element();
                }
                let params = destination.params.clone();
                view()
                    .gap_3()
                    .child(provider_recovery(key))
                    .child(
                        Btn::secondary()
                            .label(|| copy("Try again", "重试").into())
                            .on_press(move || {
                                nav::pop();
                                nav::open_semantic_or_recovery(kind, params.clone());
                            }),
                    )
                    .into_element()
            })),
        review_footer(ui, None),
        None,
    )
}
