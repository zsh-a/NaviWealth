//! Recycled three-column rows. Selection is by logical name, not list position.
use super::*;
use crate::{
    features::assistant,
    shell::components::parts::task_footer,
    ui::sheet::{self, SheetMode},
};

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Meals,
    Chat,
    Favorites,
    Archived,
}
impl Filter {
    fn title(self) -> &'static str {
        match self {
            Self::All => copy("All photos", "全部图片"),
            Self::Meals => copy("Meals", "餐食"),
            Self::Chat => copy("Conversations", "对话"),
            Self::Favorites => copy("Favorites", "收藏"),
            Self::Archived => copy("Archived", "已归档"),
        }
    }
    fn matches(self, item: &Item) -> bool {
        match self {
            Self::All => true,
            Self::Archived => !item.local(),
            Self::Meals => item.links.iter().any(|link| matches!(link, Link::Meal(..))),
            Self::Chat => item
                .links
                .iter()
                .any(|link| matches!(link, Link::Conversation(..))),
            Self::Favorites => item.links.contains(&Link::Favorite),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Largest,
    Latest,
    Oldest,
}
impl Sort {
    fn title(self) -> &'static str {
        match self {
            Self::Largest => copy("Largest first", "最大优先"),
            Self::Latest => copy("Newest first", "最新优先"),
            Self::Oldest => copy("Oldest first", "最早优先"),
        }
    }
}

#[derive(Clone, Copy)]
struct Gallery {
    filter: Signal<Filter>,
    sort: Signal<Sort>,
    selection: Signal<Option<HashSet<String>>>,
    detail: Signal<Option<Arc<Item>>>,
    pending: Signal<Option<Link>>,
}
impl Gallery {
    fn toggle(self, id: &str) {
        crate::ui::haptics::selection();
        self.selection.update(|value| {
            let selected = value.get_or_insert_with(HashSet::new);
            if !selected.remove(id) {
                selected.insert(id.to_owned());
            }
        });
    }
    fn back(self) {
        if self.detail.with_untracked(Option::is_some) {
            self.detail.set(None)
        } else if self.selection.with_untracked(Option::is_some) {
            self.selection.set(None)
        } else {
            nav::pop()
        }
    }
    fn filtered(self) -> Vec<Arc<Item>> {
        let filter = self.filter.get();
        let sort = self.sort.get();
        let mut rows = inventory()
            .iter()
            .flat_map(|data| &data.items)
            .filter(|item| filter.matches(item))
            .cloned()
            .collect::<Vec<_>>();
        rows.sort_unstable_by(|a, b| {
            match sort {
                Sort::Largest => b.asset.bytes.cmp(&a.asset.bytes),
                Sort::Latest => b.day.cmp(&a.day),
                Sort::Oldest => a.day.cmp(&b.day),
            }
            .then_with(|| a.id().cmp(b.id()))
        });
        rows
    }
    fn filters(self) -> impl IntoElement {
        view()
            .flex_row()
            .gap_2()
            .items_center()
            .justify_between()
            .child(
                Btn::tonal()
                    .size(Size::Small)
                    .label(move || self.filter.get().title().into())
                    .icon(Icon::ChevronDown)
                    .on_press(move || {
                        spawn(async move {
                            let result = nsh_base::alert_dialog()
                                .title(copy("Show photos", "显示图片"))
                                .action("all", Filter::All.title())
                                .action("meals", Filter::Meals.title())
                                .action("chat", Filter::Chat.title())
                                .action("favorite", Filter::Favorites.title())
                                .action("archive", Filter::Archived.title())
                                .cancel("cancel", s().cancel)
                                .action_sheet()
                                .show()
                                .await;
                            if let Ok(reply) = result {
                                let filter = match reply.action.as_deref() {
                                    Some("all") => Filter::All,
                                    Some("meals") => Filter::Meals,
                                    Some("chat") => Filter::Chat,
                                    Some("favorite") => Filter::Favorites,
                                    Some("archive") => Filter::Archived,
                                    _ => return,
                                };
                                if self.filter.get_untracked() != filter {
                                    crate::ui::haptics::selection();
                                }
                                self.selection.set(None);
                                self.filter.set(filter);
                            }
                        });
                    }),
            )
            .child(
                Btn::ghost()
                    .size(Size::Small)
                    .icon(Icon::Sliders)
                    .label(move || self.sort.get().title().into())
                    .on_press(move || {
                        spawn(async move {
                            let result = nsh_base::alert_dialog()
                                .title(copy("Sort photos", "图片排序"))
                                .action("largest", Sort::Largest.title())
                                .action("latest", Sort::Latest.title())
                                .action("oldest", Sort::Oldest.title())
                                .cancel("cancel", s().cancel)
                                .action_sheet()
                                .show()
                                .await;
                            if let Ok(reply) = result {
                                let sort = match reply.action.as_deref() {
                                    Some("largest") => Sort::Largest,
                                    Some("latest") => Sort::Latest,
                                    Some("oldest") => Sort::Oldest,
                                    _ => return,
                                };
                                if self.sort.get_untracked() != sort {
                                    crate::ui::haptics::selection();
                                    self.sort.set(sort);
                                }
                            }
                        });
                    }),
            )
    }
    fn open_link(self) {
        match self.pending.get_untracked() {
            Some(Link::Investment(id)) => crate::features::finance::ui::investments::journal(&id),
            Some(Link::Meal(id, _)) => nav::push(Route::EditMeal(id)),
            Some(Link::Record(mut record)) => {
                use navi_extensions::{RecordAction, RecordType};
                let action = if record.kind == RecordType::Garmin {
                    let source = crate::features::health::wearable::selected_source();
                    if !source.is_some_and(|s| record.id == format!("{s}:{}", record.day)) {
                        self.pending.set(None);
                        crate::ui::toast::show_toast(
                            copy("Wearable source unavailable", "该设备的数据源不可用"),
                            None,
                        );
                        return;
                    }
                    record.id = record.day.clone();
                    RecordAction::Photos
                } else {
                    RecordAction::Open
                };
                if crate::shell::record_actions::perform(&record, action).is_err() {
                    crate::ui::toast::show_toast(copy("Record unavailable", "记录不可用"), None);
                }
            }
            Some(Link::Conversation(id, _)) => {
                if assistant::select_segment(&id).is_ok() {
                    nav::push(Route::Assistant)
                } else {
                    crate::ui::toast::show_toast(
                        copy("Conversation unavailable", "对话不可用"),
                        None,
                    );
                }
            }
            _ => (),
        }
        self.pending.set(None);
    }
    fn tile(self, item: Arc<Item>) -> impl IntoElement {
        let id = item.id().to_owned();
        if item
            .needed(cfg!(unix) && untracked(workflow::configured))
            .contains(&true)
        {
            jobs::visible(&id);
        }
        let photo = photos::resource(move || Some(id.clone()), photos::MediaSize::Thumbnail);
        let id = item.id().to_owned();
        let selected = computed(move || {
            self.selection
                .with(|s| s.as_ref().map(|set| set.contains(&id)))
        });
        let label = description(&item);
        let bytes = size(item.asset.bytes);
        let archived = !item.local();
        let id = item.id().to_owned();
        view()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .overflow_hidden()
            .rounded(px(12.))
            .bg(color::photo_well())
            .role(AccessibilityRole::Button)
            .label(label)
            .accessibility_state(move || AccessibilityState {
                selected: selected.get() == Some(true),
                ..Default::default()
            })
            .test_id("storage-thumbnail")
            .on_long_press(move || {
                if !jobs::busy() {
                    self.toggle(&id)
                }
            })
            .on_press(move || {
                if jobs::progress().with_untracked(|p| {
                    p.as_ref()
                        .is_some_and(|p| matches!(p.phase, Phase::Work(_) | Phase::Backup))
                }) {
                    return;
                }
                if self.selection.with_untracked(Option::is_some) {
                    self.toggle(item.id())
                } else {
                    self.detail.set(Some(item.clone()))
                }
            })
            .child(
                image(move || photo.get().unwrap_or_else(|| "".into()))
                    .w_full()
                    .h_full()
                    .object_fit(ResizeMode::Cover)
                    .accessibility_elements_hidden(true),
            )
            .child(
                view()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .px_2()
                    .py_1()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .bg(color::media_scrim().opacity(0.65))
                    .child(archived.then(|| icon(Icon::CloudLock, 13., color::on_media())))
                    .child(
                        text(bytes)
                            .typo(Type::Caption)
                            .text_color(color::on_media()),
                    ),
            )
            .child(when(
                move || selected.get().is_some(),
                move || {
                    view()
                        .absolute()
                        .top_2()
                        .right_2()
                        .size(px(24.))
                        .rounded_full()
                        .border_2()
                        .border_color(color::on_media())
                        .items_center()
                        .justify_center()
                        .bg(move || {
                            if selected.get() == Some(true) {
                                color::action()
                            } else {
                                color::media_scrim().opacity(0.32)
                            }
                        })
                        .child(when(
                            move || selected.get() == Some(true),
                            || icon(Icon::Check, 14., color::on_action()),
                        ))
                },
            ))
    }

    fn actions(self, items: &[Arc<Item>]) -> impl IntoElement {
        let archive = cfg!(unix) && workflow::configured();
        if items.iter().any(|i| i.needed(archive).contains(&true))
            && jobs::progress().with(|p| p.as_ref().is_some_and(|p| p.phase == Phase::Analyzing))
        {
            return view().child(
                text(copy("Checking selected photos…", "正在分析所选图片…"))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            );
        }
        let mut actions = view().gap_2();
        let mut available = false;
        for kind in [Action::Compact, Action::Archive, Action::Download] {
            if kind == Action::Archive && !(cfg!(unix) && workflow::configured()) {
                continue;
            }
            let targets: Vec<_> = items.iter().filter(|i| i.eligible(kind)).cloned().collect();
            if targets.is_empty() {
                continue;
            }
            available = true;
            let title = match kind {
                Action::Compact => copy("Optimize photo size", "优化照片大小"),
                Action::Archive => copy("Archive to WebDAV", "归档到 WebDAV"),
                Action::Download => copy("Download original", "取回原图"),
            };
            let detail = estimate(&targets, kind);
            actions = actions.child(
                surface::row_button(move || {
                    run(targets.clone(), kind, move || {
                        self.selection.try_set(None);
                        self.detail.try_set(None);
                    });
                })
                .disabled(jobs::busy)
                .child(
                    view()
                        .flex_1()
                        .gap_1()
                        .child(
                            text(title)
                                .typo(Type::Callout)
                                .text_color(color::accent_ink()),
                        )
                        .child(text(detail).typo(Type::Subhead).text_color(color::muted())),
                )
                .child(icon(Icon::ChevronRight, 16., color::muted())),
            );
        }
        actions.child((!available && !items.is_empty()).then(|| {
            text(copy(
                "No space-saving actions available for these photos.",
                "这些图片暂无可用的空间优化操作。",
            ))
            .typo(Type::Subhead)
            .text_color(color::muted())
        }))
    }

    /// Stays mounted while photos are analyzed: replacing a button between
    /// press and release would lose the tap. Only the actions follow the data.
    fn footer(self, rows: Memo<Vec<Arc<Item>>>) -> impl IntoElement {
        let items = computed(move || {
            self.selection.with(|set| {
                usage().with(|data| {
                    data.iter()
                        .flat_map(|data| &data.items)
                        .filter(|item| set.as_ref().is_some_and(|set| set.contains(item.id())))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        task_footer(
            view()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text(move || {
                                format!("{} {}", copy("Selected", "已选"), items.with(Vec::len))
                            })
                            .typo(Type::Callout)
                            .text_color(color::ink()),
                        )
                        .child(
                            Btn::ghost()
                                .size(Size::Small)
                                .label(|| copy("Select all", "全选").into())
                                .on_press(move || {
                                    let all = rows.with_untracked(|v| {
                                        v.iter().map(|i| i.id().to_owned()).collect()
                                    });
                                    if self
                                        .selection
                                        .with_untracked(|set| set.as_ref() != Some(&all))
                                    {
                                        crate::ui::haptics::selection();
                                        self.selection.set(Some(all));
                                    }
                                }),
                        ),
                )
                .child(dynamic(move || {
                    items.with(|items| self.actions(items).into_element())
                })),
        )
    }

    fn preview(self, item: Arc<Item>) -> AnyElement {
        let name = item.id().to_owned();
        let viewer = crate::features::records::ui::viewer::Viewer::new();
        let image_src = crate::features::records::ui::gallery::picture(
            name.clone(),
            photos::MediaSize::Detail,
            ResizeMode::Contain,
        );
        let close = move || self.detail.set(None);
        let caption = description(&item);
        let links = item.links.clone();
        sheet::task_sheet(
            move || self.detail.with(Option::is_some),
            close,
            || SheetMode::Detail,
            sheet::sheet_header(
                || copy("Photo details", "图片详情").into(),
                None,
                || s().close.into(),
                close,
            ),
            view()
                .gap_3()
                .child(
                    nsh_base::button()
                        .w_full()
                        .h(px(256.))
                        .items_center()
                        .justify_center()
                        .accessibility_label(|| Some(copy("View photo", "查看照片").into()))
                        .on_press(move || viewer.open(vec![name.clone()], 0))
                        .child(image_src),
                )
                .child(viewer.host())
                .child(text(caption).typo(Type::Callout).text_color(color::body()))
                .children(links.into_iter().map(move |link| {
                    let label = match &link {
                        Link::Meal(_, title) | Link::Conversation(_, title) => title.clone(),
                        Link::Investment(_) => copy("Investment notes", "投资笔记").into(),
                        Link::Record(record) => record_label(record),
                        Link::Favorite => copy("Favorite", "收藏").into(),
                        Link::Draft => copy("Draft", "草稿").into(),
                    };
                    if matches!(link, Link::Favorite | Link::Draft) {
                        return text(label)
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .into_element();
                    }
                    let chat = matches!(link, Link::Conversation(..));
                    let meal = matches!(link, Link::Meal(..));
                    surface::row_button(move || {
                        self.pending.set(Some(link.clone()));
                        close()
                    })
                    .disabled(move || chat && assistant::busy())
                    .child(icon(
                        if chat {
                            Icon::Conversation
                        } else if meal {
                            Icon::Utensils
                        } else {
                            Icon::Photo
                        },
                        18.,
                        color::accent(),
                    ))
                    .child(
                        text(label)
                            .typo(Type::Callout)
                            .text_color(color::body())
                            .flex_1(),
                    )
                    .child(icon(Icon::ChevronRight, 16., color::muted()))
                    .into_element()
                })),
            dynamic(move || {
                usage()
                    .with(|data| {
                        data.iter()
                            .flat_map(|d| &d.items)
                            .find(|i| i.id() == item.id())
                            .cloned()
                    })
                    .map(|current| self.actions(&[current]).into_element())
            }),
        )
        .into_element()
    }
}

fn record_label(record: &navi_extensions::RecordRef) -> String {
    use navi_extensions::RecordType;
    let title = match record.kind {
        RecordType::Transaction => crate::features::finance::ledger::transactions_snapshot()
            .iter()
            .find(|t| t.id == record.id)
            .map(crate::features::records::record_labels::transaction_title)
            .unwrap_or_else(|| s().transactions.into()),
        RecordType::Weight => s().weight.into(),
        RecordType::Garmin => s().garmin.into(),
        RecordType::Event => record
            .day
            .parse()
            .ok()
            .and_then(|day| {
                crate::extension_host::events_on(day)
                    .into_iter()
                    .find(|e| e.id == record.id)
            })
            .map(|e| e.name)
            .unwrap_or_else(|| copy("Event", "日常事件").into()),
        _ => copy("Record", "记录").into(),
    };
    format!("{title} · {}", record.day)
}

fn description(item: &Item) -> String {
    let mut parts = vec![size(item.asset.bytes)];
    if let Some(day) = item.day {
        parts.push(day.to_string());
    }
    if !item.local() {
        parts.push(copy("Archived", "已归档").into());
        if let Some(original) = item.asset.original_bytes() {
            parts.push(format!("{} {}", copy("Original", "原图"), size(original)));
        }
    }
    parts.join(" · ")
}

pub(crate) fn page(archived: bool) -> NavPage {
    let gallery = Gallery {
        filter: signal(if archived {
            Filter::Archived
        } else {
            Filter::All
        }),
        sort: signal(Sort::Largest),
        selection: signal(None),
        detail: signal(None),
        pending: signal(None),
    };
    if usage().with_untracked(Option::is_none) {
        untracked(jobs::load);
    }
    effect(move || {
        let selected = gallery.selection.get().unwrap_or_default();
        let detail = gallery.detail.get();
        jobs::prioritize(
            selected
                .into_iter()
                .chain(detail.map(|i| i.id().to_owned())),
        );
    });
    let rows = computed(move || gallery.filtered());
    // Linked editors can change both the latest-use date and the set of
    // owners of a photo. Keep the grid mounted while refreshing on return.
    let away = std::cell::Cell::new(false);
    effect(move || {
        let routes = nav::open();
        let here = matches!(routes.last(), Some(Route::PhotoLibrary { .. }));
        if away.replace(!here) && here {
            untracked(jobs::load);
        }
    });
    let height = signal(108.);
    let grid = nsh_core::element::list(
        move || rows.with(|v| v.len().div_ceil(3)),
        move |at| {
            let cells = computed(move || {
                rows.with(|v| {
                    v.iter()
                        .skip(at.index() * 3)
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                })
            });
            dynamic(move || {
                let cells = cells.get();
                let empty = 3 - cells.len();
                view()
                    .flex_row()
                    .gap_1()
                    .pb_1()
                    .h(move || px(height.get() + 4.))
                    .children(cells.into_iter().map(move |item| gallery.tile(item)))
                    .children((0..empty).map(|_| view().flex_1()))
            })
        },
    )
    .keys(move || {
        rows.with(|v| {
            v.chunks(3)
                .map(|row| row[0].id().to_owned())
                .collect::<Vec<_>>()
        })
    })
    .viewport(nsh_core::ListViewport::Parent)
    .estimated_item_size(px(116.));
    let back = move || gallery.back();
    kit::managed_page(
        || copy("Photo library", "图片管理").into(),
        back,
        view()
            .gap_2()
            .on_layout(move |b: &Bounds<Points>| height.set(((b.size.width.0 - 8.) / 3.).max(1.)))
            .child(gallery.filters())
            .child(
                text(move || {
                    rows.with(|v| {
                        format!(
                            "{} · {}",
                            count(v.len()),
                            size(v.iter().map(|i| i.asset.bytes).sum())
                        )
                    })
                })
                .typo(Type::Subhead)
                .text_color(color::muted()),
            )
            .child(when(
                move || inventory().is_some() && rows.with(Vec::is_empty),
                || {
                    view()
                        .items_center()
                        .pt_5()
                        .gap_2()
                        .child(icon(Icon::Photo, 30., color::muted()))
                        .child(
                            text(copy("No matching photos", "暂无符合条件的图片"))
                                .typo(Type::Body)
                                .text_color(color::muted()),
                        )
                },
            ))
            .child(grid),
        view()
            .child(when(show_status, || task_footer(status())))
            .child(when(
                move || gallery.selection.with(Option::is_some),
                move || gallery.footer(rows),
            )),
        sheet::retained_after_close(
            move || gallery.detail.get(),
            move |item| gallery.preview(item),
            move || gallery.open_link(),
        ),
        Some(
            Btn::ghost()
                .size(Size::Small)
                .label(move || {
                    if gallery.selection.with(Option::is_some) {
                        s().cancel.into()
                    } else {
                        copy("Select", "选择").into()
                    }
                })
                .disabled(move || rows.with(Vec::is_empty) || jobs::busy())
                .on_press(move || {
                    crate::ui::haptics::selection();
                    gallery.selection.update(|set| {
                        *set = if set.is_some() {
                            None
                        } else {
                            Some(HashSet::new())
                        }
                    })
                })
                .into_element(),
        ),
    )
}
