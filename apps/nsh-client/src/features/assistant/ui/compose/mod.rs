//! Composer, attachment staging and send consent.
use super::*;
use assistant::context::{Preview, Selection};
mod delivery;
mod palette;
mod sources;

fn record_date(error: Signal<Option<String>>) -> impl IntoElement {
    use crate::ui::date_picker::{Limits, Picker, sheet};
    let open = signal(false);
    let picker = Picker::new(untracked(assistant::composer_day), clock::today());
    let label = || {
        assistant::composer_day()
            .map(record_date_label)
            .unwrap_or_default()
    };
    view()
        .test_id("composer-date")
        .rounded(px(radius::FIELD))
        .bg(color::accent_soft())
        .px_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    button()
                        .test_id("change-record-date")
                        .accessibility_label(move || Some(label().into()))
                        .on_press(move || {
                            dismiss_keyboard();
                            picker.reset(assistant::composer_day(), clock::today());
                            open.set(true);
                        })
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(size::TOUCH))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .active(|s| s.opacity(0.65))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .child(icon(Icon::Calendar, 17.0, color::accent_ink()))
                        .child(
                            text(move || {
                                if window().width.0 / font_scale() < 345.0 {
                                    assistant::composer_day()
                                        .map(|day| {
                                            s().axis_date(
                                                day,
                                                day.0.year() != clock::today().0.year(),
                                            )
                                        })
                                        .unwrap_or_default()
                                } else {
                                    label()
                                }
                            })
                            .typo(Type::Callout)
                            .tabular_nums()
                            .text_color(color::accent_ink())
                            .flex_shrink(1.0),
                        )
                        .child(icon(Icon::ChevronDown, 14.0, color::accent_ink())),
                )
                .child(
                    IconBtn::new(Icon::Close, || {
                        copy("Remove record date", "移除记录日期").into()
                    })
                    .on_press(move || report(error, assistant::set_composer_day(None))),
                ),
        )
        .child(hairline(8.0))
        .child(sheet(
            open,
            || copy("Record date", "记录日期").into(),
            picker,
            Limits {
                no_future: true,
                year_nav: true,
                quick: true,
                ..Default::default()
            },
            None,
            move |day| report(error, assistant::set_composer_day(Some(day))),
        ))
}

pub(super) fn composer(
    input: nsh_core::element::LinkedSignal<String>,
    tools: ComposerTools,
    composer_height: Signal<f32>,
    error: Signal<Option<String>>,
    asking: Signal<bool>,
    keyboard_open: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    // Streaming events update the session throughout a press. Keep the Stop
    // button mounted until the run actually finishes.
    let busy = computed(assistant::busy);
    let choosing = signal(false);
    let explained = signal(None);
    let live = computed(assistant::queue::live);
    let ComposerTools {
        focus: composer_focus,
        favorites,
        menu: options,
    } = tools;
    let height = signal(48.0f32);
    let rotation = animated_value(0.);
    let composer_ref = element_ref();
    effect(move || {
        let angle = if options.get() { 45. } else { 0. };
        if reduce_motion() {
            rotation.set(angle);
        } else {
            rotation.timing(angle, motion::FAST, motion::SETTLE);
        }
    });
    let previous_target = stored(None::<String>);
    effect(move || {
        let target = assistant::editing_capture();
        if previous_target.replace(target.clone()) != target && target.is_some() {
            set_timeout(Duration::from_millis(40), move || composer_focus.focus());
        }
    });
    let picking = signal(false);
    match untracked(take_opening) {
        Opening::Read => {}
        Opening::Type => {
            set_timeout(Duration::from_millis(320), move || composer_focus.focus());
        }
        Opening::Photos => {
            set_timeout(Duration::from_millis(320), move || {
                if !picking.get_untracked() {
                    pick_photos(picking, error, false);
                }
            });
        }
    }
    let preview = use_context::<Signal<Preview>>().expect("turn context");
    let thread_scroll = use_context::<ThreadScroll>().expect("conversation scroll context");
    let empty_input = move || !has_composer_content(input);
    let submit = move || {
        if !assistant::ready()
            || assistant::busy()
            || empty_input()
            || asking.get_untracked()
            || picking.get_untracked()
        {
            return;
        }
        let chosen = preview.get_untracked();
        if assistant::consented() {
            send(thread_scroll, input, error, chosen.selection());
            return;
        }
        use assistant::access::{self, Access};
        let Some(account) = crate::features::settings::preferences::ready_account() else {
            return;
        };
        let thread = assistant::selected_thread();
        let original = input.get_untracked();
        let photos = assistant::attachments();
        let workspace = work::workspace();
        let draft = work::draft();
        let day = assistant::composer_day();
        asking.set(true);
        let offer_history = assistant::with_current(|s| {
            s.and_then(|session| session.model_target.as_deref())
                .is_some_and(|source| !access::can_read(&account.fingerprint(), source))
        });
        let info = copy(
            "Models at this address can receive messages, photos, account names, thread history, requested records, memories and reviews. Search uses Brave and opens pages directly. Change access in model settings.",
            "同一服务的模型可接收消息、照片、账户名称、对话历史、按需查询的记录、记忆和复盘数据。联网时会访问 Brave 或目标网页。可在模型设置中撤销授权。",
        );
        let history_note = if offer_history {
            copy(
                "\n\nIncluding other services’ history allows this service to use earlier messages within each thread on future sends.",
                "\n\n若允许带入其他服务的历史，此服务今后也可在各主题内使用该主题此前的消息。",
            )
        } else {
            copy(
                "\n\nAll-topic search also includes messages, tasks and saved skills from other topics and services.",
                "\n\n若允许跨主题检索，此服务还可按需查找其他主题和服务的消息、任务及已保存技能。",
            )
        };
        let mut dialog = alert_dialog()
            .title(copy(
                "Send to your configured model?",
                "允许向此服务发送消息？",
            ))
            .description(format!(
                "{} · {}\n\n{info}{history_note}",
                account.model,
                account.normalized_base_url()
            ))
            .cancel("cancel", s().cancel);
        if offer_history {
            dialog = dialog.action(
                "shared",
                copy(
                    "Send with other services’ history",
                    "允许带入其他服务的历史并发送",
                ),
            );
        }
        if !offer_history {
            dialog = dialog.action(
                "topics",
                copy(
                    "Send and allow search across all topics and services",
                    "发送并允许跨主题、跨服务检索",
                ),
            );
        }
        let answer = dialog
            .action("send", copy("Agree and send", "同意并发送"))
            .show();
        spawn(async move {
            let answer = answer.await.ok().and_then(|a| a.action);
            asking.set(false);
            let grant = match answer.as_deref() {
                Some("send") => Access::Chat,
                Some("shared") => Access::Shared,
                Some("topics") => Access::AllTopics,
                _ => return,
            };
            if crate::features::settings::preferences::ready_account().as_ref() != Some(&account)
                || assistant::selected_thread() != thread
                || input.get_untracked() != original
                || assistant::attachments() != photos
                || work::workspace() != workspace
                || work::draft() != draft
                || assistant::composer_day() != day
            {
                error.set(Some(
                    copy(
                        "Model or conversation changed. Review and send again.",
                        "模型或对话已切换，请重新确认发送。",
                    )
                    .into(),
                ));
                return;
            }
            if access::set(&account, grant).is_err() {
                error.set(Some(
                    copy("Could not save model access.", "无法保存模型授权。").into(),
                ));
                return;
            }
            // Late suggestions cannot widen a submission while the dialog is open.
            let mut reviewed = preview.get_untracked();
            reviewed.items.retain(|item| chosen.items.contains(item));
            send(thread_scroll, input, error, reviewed.selection());
        });
    };
    view()
        .test_id("conversation-composer")
        .on_layout(move |bounds: &Bounds<Points>| composer_height.set(bounds.size.height.0))
        .px(px(space::GUTTER))
        .pt_2()
        .pb(move || {
            px(12.0
                + if keyboard_open() {
                    0.0
                } else {
                    safe_area().bottom.0
                })
        })
        .gap_2()
        .child(
            view()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(-18.))
                .h(px(24.))
                .pointer_events(PointerEvents::None)
                .bg_linear_to_b()
                .gradient_from(|| color::canvas().opacity(0.))
                .gradient_to(|| color::canvas().opacity(0.86)),
        )
        .child(delivery::options(choosing, explained, input, error))
        .child(delivery::waiting(error))
        .child(when(
            move || !options.get(),
            move || palette::picker(input, error, composer_focus),
        ))
        .child(when(
            || {
                assistant::editing_capture()
                    .and_then(|id| crate::features::capture::workflow::get(&id))
                    .is_some_and(|draft| !draft.records.is_empty())
            },
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(radius::FIELD))
                    .bg(color::accent_soft())
                    .child(icon(Icon::Pencil, 15.0, color::accent_ink()))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(|| copy("Editing selected record", "正在修改选中的记录"))
                                    .typo(Type::Caption)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::accent_ink()),
                            )
                            .child(
                                text(|| {
                                    assistant::editing_capture()
                                        .and_then(|id| crate::features::capture::workflow::get(&id))
                                        .map(|draft| {
                                            crate::features::capture::ui::record_brief(
                                                &draft.records,
                                            )
                                        })
                                        .unwrap_or_default()
                                })
                                .typo(Type::Caption)
                                .text_color(color::body())
                                .number_of_lines(2),
                            ),
                    )
                    .child(
                        Btn::ghost()
                            .size(Size::Small)
                            .label(|| copy("Locate", "定位").into())
                            .on_press(|| {
                                dismiss_keyboard();
                                if let Some(id) = assistant::editing_capture() {
                                    assistant::focus_capture(&id);
                                }
                            }),
                    )
                    .child(
                        IconBtn::new(Icon::Close, || {
                            copy("Cancel record editing", "取消修改记录").into()
                        })
                        .on_press(move || report(error, assistant::cancel_edit_capture())),
                    )
            },
        ))
        .child(when(
            move || options.get(),
            move || {
                let stacked = || window().width.0 / font_scale() < 320.0;
                let tile = move |glyph: Icon,
                                 label: fn() -> &'static str,
                                 disabled: Option<std::rc::Rc<dyn Fn() -> bool>>,
                                 press: Box<dyn Fn()>| {
                    let is_disabled = {
                        let disabled = disabled.clone();
                        move || disabled.as_ref().is_some_and(|f| f())
                    };
                    button()
                        .disabled(is_disabled)
                        .on_press(press)
                        .accessibility_label(move || Some(label().into()))
                        .min_w(px(0.0))
                        .items_center()
                        .style_when(
                            move || !stacked(),
                            |s| {
                                s.flex_1()
                                    .min_h(px(64.0))
                                    .px_1()
                                    .py_2()
                                    .gap(px(6.0))
                                    .justify_center()
                            },
                        )
                        .style_when(stacked, |s| {
                            s.flex_row().min_h(px(size::TOUCH)).px_2().gap_3()
                        })
                        .rounded(px(radius::FIELD))
                        .transition_colors()
                        .duration(motion::INSTANT)
                        .hover(|s| s.bg(color::surface_2()))
                        .active(|s| s.bg(color::sunken()))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .disabled_style(|s| s.opacity(0.4))
                        .child(icon(glyph, 21.0, color::accent_ink()))
                        .child(
                            text(label)
                                .typo(Type::Caption)
                                .style_when(stacked, |s| s.typo(Type::Body))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color::body())
                                .text_center()
                                .flex_shrink(1.0),
                        )
                };
                appear(
                    0,
                    view()
                        .rounded(px(radius::WELL))
                        .border_curve(BorderCurve::Continuous)
                        .style_with(crate::ui::material::floating)
                        .p_2()
                        .child(
                            view()
                                .flex_row()
                                .style_when(stacked, |s| s.flex_col())
                                .gap_1()
                                .child(tile(
                                    Icon::Chart,
                                    || copy("Analysis", "分析"),
                                    None,
                                    Box::new(move || {
                                        options.set(false);
                                        studio::open();
                                    }),
                                ))
                                .child(tile(
                                    Icon::Photo,
                                    || copy("Add photos", "添加照片"),
                                    Some(std::rc::Rc::new(move || {
                                        picking.get()
                                            || assistant::busy()
                                            || assistant::attachments().len()
                                                >= crate::features::capture::model::MAX_ATTACHMENTS
                                    })),
                                    Box::new(move || {
                                        options.set(false);
                                        pick_photos(picking, error, false);
                                    }),
                                ))
                                .child(tile(
                                    Icon::Camera,
                                    || copy("Camera", "拍照"),
                                    Some(std::rc::Rc::new(move || {
                                        picking.get()
                                            || assistant::busy()
                                            || assistant::attachments().len()
                                                >= crate::features::capture::model::MAX_ATTACHMENTS
                                    })),
                                    Box::new(move || {
                                        options.set(false);
                                        pick_photos(picking, error, true);
                                    }),
                                )),
                        )
                        .child(
                            view()
                                .flex_row()
                                .style_when(stacked, |s| s.flex_col())
                                .gap_1()
                                .child(tile(
                                    Icon::Bolt,
                                    || copy("Commands", "快捷指令"),
                                    None,
                                    Box::new(move || {
                                        options.set(false);
                                        let value = input.get_untracked();
                                        report(
                                            error,
                                            assistant::set_composer(format!(
                                                "{}{}{}",
                                                value,
                                                if value.is_empty() { "" } else { " " },
                                                "/"
                                            )),
                                        );
                                        composer_focus.focus();
                                    }),
                                ))
                                .child(tile(
                                    Icon::Link,
                                    || copy("Reference", "引用记录"),
                                    Some(std::rc::Rc::new(assistant::busy)),
                                    Box::new(move || {
                                        options.set(false);
                                        let value = input.get_untracked();
                                        report(
                                            error,
                                            assistant::set_composer(format!(
                                                "{}{}{}",
                                                value,
                                                if value.is_empty() { "" } else { " " },
                                                "@"
                                            )),
                                        );
                                        composer_focus.focus();
                                    }),
                                ))
                                .child(when(crate::features::health::favorites::any, move || {
                                    tile(
                                        Icon::Bookmark,
                                        || copy("Favorite meals", "常吃餐食"),
                                        None,
                                        Box::new(move || {
                                            options.set(false);
                                            favorites.set(true);
                                        }),
                                    )
                                }))
                                .child(tile(
                                    Icon::Receipt,
                                    crate::i18n::statement_import::title,
                                    None,
                                    Box::new(move || {
                                        options.set(false);
                                        nav::push(Route::StatementImport);
                                    }),
                                )),
                        ),
                )
            },
        ))
        .child(when(
            move || picking.get(),
            || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(spinner(13.0, color::accent_ink()))
                    .child(
                        text(|| copy("Preparing photos…", "正在准备照片…"))
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
            },
        ))
        .child(
            view()
                .element_ref(&composer_ref)
                .rounded(px(28.0))
                .border_curve(BorderCurve::Continuous)
                .style_with(crate::ui::material::floating)
                .transition_colors()
                .duration(motion::FAST)
                .focus_within(|s| {
                    s.bg(color::surface())
                        .border_color(|| color::accent().opacity(0.42))
                })
                .child(studio::context_bar(error))
                .child(when(move || !busy.get(), move || sources::bar(preview)))
                .child(when(
                    || assistant::composer_day().is_some(),
                    move || record_date(error),
                ))
                .child(when(
                    move || !assistant::ready() && !empty_input(),
                    || {
                        button()
                            .test_id("composer-setup")
                            .accessibility_label(|| {
                                Some(copy("Not sent. Set up a model", "尚未发送，设置模型").into())
                            })
                            .on_press(configure_model)
                            .min_h(px(size::TOUCH))
                            .px_4()
                            .gap_2()
                            .flex_row()
                            .items_center()
                            .active(|s| s.opacity(0.65))
                            .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                            .child(
                                text(copy("Not sent", "尚未发送"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted())
                                    .min_w(px(0.0))
                                    .flex_1(),
                            )
                            .child(
                                text(copy("Set up model", "设置模型"))
                                    .typo(Type::Callout)
                                    .text_color(color::accent_ink()),
                            )
                            .child(icon(Icon::ChevronRight, 14.0, color::accent_ink()))
                    },
                ))
                .child(when(
                    || !assistant::attachments().is_empty(),
                    move || {
                        // Reserve one rail for all four attachments, even on a
                        // narrow phone. Picking a fourth photo never adds a row.
                        let side = || {
                            px(((window().width.0 - 2.0 * space::GUTTER - 50.0) / 4.0)
                                .clamp(48.0, 64.0))
                        };
                        view()
                            .test_id("composer-attachments")
                            .flex_row()
                            .gap_2()
                            .px_3()
                            .pt_3()
                            .child(each(
                                assistant::attachments,
                                |name| name.clone(),
                                move |name, _| {
                                    let source = photos::resource(
                                        move || Some(name.get()),
                                        photos::MediaSize::Thumbnail,
                                    );
                                    view()
                                        .size(side)
                                        .child(
                                            view()
                                                .size_full()
                                                .rounded(px(radius::THUMB))
                                                .bg(color::photo_well())
                                                .border(px(HAIRLINE))
                                                .border_color(color::line())
                                                .overflow_hidden()
                                                .child(
                                                    image(move || {
                                                        source.get().unwrap_or_else(|| "".into())
                                                    })
                                                    .size_full()
                                                    .object_fit(ResizeMode::Cover)
                                                    .accessibility_elements_hidden(true),
                                                ),
                                        )
                                        .child(
                                            button()
                                                .accessibility_label(|| {
                                                    Some(copy("Remove photo", "移除照片").into())
                                                })
                                                .disabled(assistant::busy)
                                                .on_press(move || {
                                                    report(
                                                        error,
                                                        assistant::remove_attachment(
                                                            &name.get_untracked(),
                                                        ),
                                                    )
                                                })
                                                .absolute()
                                                .top_0()
                                                .right_0()
                                                .size(px(size::TOUCH))
                                                .rounded_full()
                                                .items_end()
                                                .justify_start()
                                                .active(|s| {
                                                    s.bg(color::media_scrim().opacity(0.12))
                                                })
                                                .focus_visible(|s| {
                                                    s.outline(px(2.0)).outline_color(color::ink())
                                                })
                                                .child(
                                                    view()
                                                        .size(px(22.0))
                                                        .rounded_full()
                                                        .items_center()
                                                        .justify_center()
                                                        .bg(color::media_scrim()
                                                            .opacity(material::MEDIA_OPACITY))
                                                        .child(icon(
                                                            Icon::Close,
                                                            12.0,
                                                            color::on_media(),
                                                        )),
                                                ),
                                        )
                                },
                            ))
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .items_end()
                        .gap_1()
                        .p(px(4.0))
                        .child(
                            view().bind_rotate(&rotation).child(
                                IconBtn::new(Icon::Plus, || {
                                    copy("Add to conversation", "添加到对话").into()
                                })
                                .on_press(move || {
                                    dismiss_keyboard();
                                    options.update(|value| *value = !*value);
                                })
                                .expanded(move || Some(options.get()))
                                .style_when(move || options.get(), |s| s.bg(color::accent_soft())),
                            ),
                        )
                        .child(
                            composer_input(input)
                                .element_ref(&composer_focus)
                                .on_change(move |value: &str| {
                                    options.set(false);
                                    input.set(value.into());
                                    report(error, assistant::set_composer(value.into()));
                                })
                                .multiline(true)
                                .min_w(px(0.0))
                                .flex_1()
                                .h(move || px(height.get()))
                                .on_content_size_change(move |size: &nsh_core::Size<Points>| {
                                    let next = (size.height.0 + 16.).clamp(48., 120.);
                                    let delta = next - height.get_untracked();
                                    if delta.abs() > 1. {
                                        height.set(next);
                                        if !reduce_motion() {
                                            composer_ref.animate_layout(
                                                nsh_core::element::LayoutTransition::new(
                                                    nsh_core::element::LayoutCurve::EaseOut,
                                                    motion::FAST,
                                                ),
                                            );
                                        }
                                    }
                                })
                                .label(|| copy("Message", "消息"))
                                .placeholder(move || {
                                    if busy.get() {
                                        copy("Reply…", "继续输入…")
                                    } else if window().width.0 < 350.0 || font_scale() > 1.15 {
                                        copy("Message…", "说点什么…")
                                    } else {
                                        copy("Record or ask…", "记一笔或提问…")
                                    }
                                }),
                        )
                        .child(when(
                            move || busy.get() && !empty_input() && live.get().is_some(),
                            || {
                                IconBtn::new(Icon::Close, || copy("Stop reply", "停止回复").into())
                                    .on_press(assistant::cancel)
                            },
                        ))
                        .child(dynamic(move || {
                            if busy.get() && !empty_input() && live.get().is_some() {
                                delivery::send_button(
                                    choosing, explained, input, error, asking, picking,
                                )
                                .into_element()
                            } else if busy.get() {
                                Btn::primary()
                                    .size(Size::Small)
                                    .label(|| copy("Stop", "停止").into())
                                    .on_press(assistant::cancel)
                                    .min_h(px(48.0))
                                    .into_element()
                            } else {
                                IconBtn::new(Icon::Send, || copy("Send message", "发送消息").into())
                                    .variant(Variant::Primary)
                                    .disabled(move || {
                                        !assistant::ready()
                                            || empty_input()
                                            || asking.get()
                                            || picking.get()
                                    })
                                    .on_press(submit)
                                    .into_element()
                            }
                        })),
                ),
        )
        .child(crate::features::capture::ui::favorites::sheet(
            favorites,
            assistant::composer_day,
        ))
}

static NEXT_PHOTO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn pick_photos(picking: Signal<bool>, error: Signal<Option<String>>, camera: bool) {
    if assistant::selected_segment().is_none()
        && let Err(problem) = assistant::set_composer(String::new())
    {
        error.try_set(Some(problem));
        return;
    }
    let selected = assistant::selected_segment();
    let remaining = crate::features::capture::model::MAX_ATTACHMENTS
        .saturating_sub(assistant::attachments().len());
    if remaining == 0 {
        error.try_set(Some(
            copy(
                "Remove a photo before adding another.",
                "请先移除一张照片再添加。",
            )
            .into(),
        ));
        return;
    }
    picking.set(true);
    let request = async move {
        if !camera {
            return pick_images(PickRequest::new(true, remaining as u32)).await;
        }
        match nsh_extra::camera::take_photo(Default::default()).await {
            Ok(photo) => photo.into_iter().collect(),
            Err(_) => {
                error.try_set(Some(
                    copy(
                        "Camera unavailable. Choose a photo instead.",
                        "无法打开相机，请从相册选择。",
                    )
                    .into(),
                ));
                Vec::new()
            }
        }
    };
    crate::infrastructure::tasks::spawn_app(async move {
        for file in request.await.into_iter().take(remaining) {
            let prepared = photos::capture(file.data.to_vec()).await;
            if assistant::selected_segment() != selected {
                break;
            }
            let Some(upload) = prepared else {
                error.try_set(Some(s().failure_photo.0.into()));
                continue;
            };
            let serial = NEXT_PHOTO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Ok(name) = upload.save(&format!("conversation-{}-{serial}", clock::now_ms()))
            else {
                error.try_set(Some(s().error_transaction_storage.into()));
                continue;
            };
            report(error, assistant::add_attachment(name));
        }
        picking.try_set(false);
    });
}

fn send(
    thread: ThreadScroll,
    input: nsh_core::element::LinkedSignal<String>,
    error: Signal<Option<String>>,
    selection: Selection,
) {
    let text = input.get_untracked();
    // If an unresolved question card already has staged option choices, submit
    // them together with the typed answer instead of silently bypassing them.
    let pending = assistant::with_current(|session| {
        session?.pending.iter().find_map(|p| match &p.kind {
            assistant::PendingKind::Questions { answers, .. } if !answers.is_empty() => {
                Some((p.id.clone(), answers.clone()))
            }
            _ => None,
        })
    });
    let result = if let Some((id, answers)) = pending {
        assistant::answer_questions(&id, answers, text, selection)
    } else {
        assistant::send(text, selection)
    };
    match result {
        Ok(()) => {
            thread.latest();
            input.set(String::new());
            error.set(None);
            dismiss_keyboard();
        }
        Err(problem) => error.set(Some(problem)),
    }
}
