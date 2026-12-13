//! Composer, attachment staging and send consent.
use super::*;
use assistant::context::{Preview, Selection};
mod delivery;
mod palette;
mod sources;

/// With asking before sending on (V5), shows exactly what this message sends — its text, how many
/// photos, the local context the assistant may add, and where it goes — and offers to stop asking
/// for the rest of this conversation. Nothing is sent before an answer.
fn check_then_send(
    thread_scroll: ThreadScroll,
    input: Signal<String>,
    error: Signal<Option<String>>,
    asking: Signal<bool>,
    preview: Signal<Preview>,
    chosen: Preview,
) {
    let selection = chosen.selection();
    let Some(id) = assistant::selected_thread() else {
        send(thread_scroll, input, error, selection);
        return;
    };
    if !crate::features::settings::preferences::asks_before_send_in(&id) {
        send(thread_scroll, input, error, selection);
        return;
    }
    let destination = crate::features::settings::preferences::ready_account();
    let typed = input.get_untracked();
    let excerpt: String = typed.trim().chars().take(140).collect();
    let more = if typed.trim().chars().count() > 140 {
        "…"
    } else {
        ""
    };
    let photos = assistant::attachments().len();
    let day = assistant::composer_day();
    let mut lines = vec![
        format!("{} “{excerpt}{more}”", copy("Text:", "文字：")),
        format!("{} {photos}", copy("Photos:", "照片：")),
        copy(
            "Local context: account and category names, bounded earlier messages from this thread; recent records, favorites and approved memories when needed",
            "本地上下文：账户与分类名称、同一主题中的部分历史消息；任务需要时附带近期记录、常吃餐食及已确认记忆",
        )
        .to_owned(),
        format!("{} {}", copy("To:", "发送到："), assistant::target()),
    ];
    if let Some(day) = day {
        lines.insert(0, record_date_label(day));
    }
    let workspace = work::workspace();
    if let Some(lens) = &workspace.lens {
        lines.insert(0, lens.title());
    }
    for lens in &workspace.references {
        lines.push(lens.title());
    }
    for item in chosen.selected() {
        lines.push(format!("{} · {}", item.label, item.text));
    }
    if workspace.pause_memory || chosen.search_off() {
        lines.push(
            copy(
                "Saved memory search off; thread history remains.",
                "已暂停检索记忆，仍会使用本主题的对话历史。",
            )
            .into(),
        );
    }
    asking.set(true);
    let answer = alert_dialog()
        .title(copy("Send this message?", "发送这条消息？"))
        .description(lines.join("\n"))
        .cancel("cancel", s().cancel)
        .action(
            "quiet",
            copy("Send, stop asking here", "发送，此对话不再询问"),
        )
        .action("send", copy("Send", "发送"))
        .show();
    spawn(async move {
        let choice = answer.await.ok().and_then(|a| a.action);
        asking.set(false);
        if matches!(choice.as_deref(), Some("quiet" | "send"))
            && (crate::features::settings::preferences::ready_account() != destination
                || assistant::selected_thread().as_ref() != Some(&id)
                || work::workspace() != workspace
                || preview.get_untracked().selection() != selection
                || assistant::composer_day() != day
                || input.get_untracked() != typed)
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
        match choice.as_deref() {
            Some("quiet") => {
                crate::features::settings::preferences::stop_asking_in(&id);
                send(thread_scroll, input, error, selection);
            }
            Some("send") => send(thread_scroll, input, error, selection),
            _ => {}
        }
    });
}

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
    input: Signal<String>,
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
            check_then_send(thread_scroll, input, error, asking, preview, chosen);
            return;
        }
        let destination = crate::features::settings::preferences::ready_account();
        let thread = assistant::selected_thread();
        let original = input.get_untracked();
        asking.set(true);
        let target = assistant::target();
        let answer = alert_dialog()
            .title(copy("Send to your configured model?", "将内容发送给这个模型？"))
            .description(format!("{target}\n\n{}", copy(
                "Your messages, attached photos, and local account and category names go to the model account shown above. Depending on your settings and request, it may also receive bounded earlier messages from this thread, recent records, favorites, approved memories, observations you select and tool query results. Search queries go to Brave Search; opened pages are fetched directly. Records and proposed memories are saved only after your confirmation. This choice is remembered for this model account.",
                "消息、附加照片以及本地账户和分类名称会发送给上方你配置的模型账户。按你的设置或任务需要，还可能附带同一主题中的部分历史消息、近期记录、常吃餐食、已确认的记忆、你勾选的洞察及工具查询结果。搜索词会发送给 Brave Search，网页会直接访问。记录和建议的记忆需经你确认后保存。此选择仅对当前模型账户生效。"
            )))
            .cancel("cancel", s().cancel)
            .action("send", copy("Agree and send", "同意并发送"))
            .show();
        spawn(async move {
            let accepted = answer
                .await
                .is_ok_and(|a| a.action.as_deref() == Some("send"));
            asking.set(false);
            if accepted {
                if crate::features::settings::preferences::ready_account() != destination
                    || assistant::selected_thread() != thread
                    || input.get_untracked() != original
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
                match assistant::grant_consent() {
                    Ok(()) => {
                        let mut reviewed = preview.get_untracked();
                        reviewed.items.retain(|item| chosen.items.contains(item));
                        check_then_send(thread_scroll, input, error, asking, preview, reviewed);
                    }
                    Err(problem) => error.set(Some(problem)),
                }
            }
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
                        view()
                            .flex_row()
                            .flex_wrap()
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
                                        .size(px(64.0))
                                        .child(
                                            view()
                                                .size(px(64.0))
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
                                    haptic(nsh_core::Haptic::Selection);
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
            let bytes = file.data.to_vec();
            let prepared = blocking(move || photos::prepare_capture(&bytes))
                .await
                .ok()
                .flatten();
            if assistant::selected_segment() != selected {
                break;
            }
            let Some((upload, _)) = prepared else {
                error.try_set(Some(s().failure_photo.0.into()));
                continue;
            };
            let serial = NEXT_PHOTO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let extension = if upload.starts_with(b"\x89PNG") {
                "png"
            } else {
                "jpg"
            };
            let name = format!("conversation-{}-{serial}.{extension}", clock::now_ms());
            if photos::keep(&name, &upload).is_err() {
                error.try_set(Some(s().error_transaction_storage.into()));
                continue;
            }
            report(error, assistant::add_attachment(name));
        }
        picking.try_set(false);
    });
}

fn send(
    thread: ThreadScroll,
    input: Signal<String>,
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
