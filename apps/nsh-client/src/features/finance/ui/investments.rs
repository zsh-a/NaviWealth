//! Owner actions for an instrument. A watch never creates a posting.
use super::security_picker::Search;
use crate::{
    features::{finance::ledger, records::ui::gallery},
    i18n::{catalog::copy, s},
    infrastructure::{clock, database as db},
    shell::nav::{self, Route},
    ui::{
        Btn, Icon, Type, Typo, color,
        field::editing_input,
        icon,
        segmented::{Segment, pill_segmented},
        sheet::{self, SheetMode},
        surface::row_button,
        toast::show_toast,
    },
};
use navi_finance::{catalog::Entry, currency::Currency, holdings, research};
use nsh_core::{prelude::*, storage::Storage};
use rusqlite::Connection;
use std::rc::Rc;

#[derive(Clone, Default, PartialEq)]
struct Active(Option<Panel>);
#[derive(Clone, PartialEq)]
enum Panel {
    Journal(String),
    Photos(String),
}

fn show(panel: Panel) {
    global::<Active>().set(Active(Some(panel)))
}
pub(crate) fn journal(id: &str) {
    show(Panel::Journal(id.into()))
}

fn sql<T, E: ToString>(run: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, String> {
    db::with(run)
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}
/// The saved security behind a listing, and whether it is followed (tracked).
fn saved(row: &Entry) -> Option<(String, bool)> {
    use crate::features::finance::catalog;
    let id = catalog::bindings()
        .into_iter()
        .find(|b| b.market == row.market && b.symbol == row.symbol && b.currency == row.currency)?
        .security;
    let watched = catalog::watched().contains(&id);
    Some((id, watched))
}
fn report(result: Result<(), String>) {
    if let Err(cause) = result {
        log::warn!("watchlist: {cause}");
        show_toast(s().error_transaction_storage, None);
    }
}
fn follow(row: &Entry) -> Result<String, String> {
    let id = sql(|c| research::follow(c, row))?;
    ledger::load()?;
    crate::features::finance::catalog::watchlist_changed();
    Ok(id)
}
fn follow_id(id: &str) -> Result<(), String> {
    sql(|c| research::watch(c, id))?;
    crate::features::finance::catalog::watchlist_changed();
    Ok(())
}

/// Stop following. Undo puts the listing back in its old place.
pub(crate) fn unwatch(id: &str) -> Result<(), String> {
    let rank = sql(|c| research::unwatch(c, id))?.ok_or("not followed")?;
    crate::features::finance::catalog::watchlist_changed();
    let id = id.to_owned();
    show_toast(
        copy("Removed from watchlist", "已移出自选"),
        Some((
            s().undo.into(),
            Rc::new(move || {
                let result = sql(|c| research::watch_at(c, &id, rank));
                crate::features::finance::catalog::watchlist_changed();
                report(result);
            }),
        )),
    );
    Ok(())
}

/// Follow or stop following the listing open in a detail page.
pub(crate) fn toggle(id: &str) {
    report(
        if crate::features::finance::catalog::watched().contains(&id.to_owned()) {
            unwatch(id)
        } else {
            follow_id(id)
        },
    );
}

const RECENT: &str = crate::infrastructure::kv_key!("finance.search.recent");
const MAX_RECENT: usize = 8;
fn recent() -> Vec<String> {
    Storage::get_item(RECENT)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}
fn remember(term: String) {
    if term.is_empty() {
        return;
    }
    let mut terms = recent();
    terms.retain(|saved| *saved != term);
    terms.insert(0, term);
    terms.truncate(MAX_RECENT);
    if let Ok(raw) = serde_json::to_string(&terms) {
        let _ = Storage::set_item(RECENT, raw);
    }
}

fn star(entry: &Entry) -> AnyElement {
    let entry = stored(entry.clone());
    let watched = computed(move || entry.with(|e| saved(e)).is_some_and(|(_, watched)| watched));
    nsh_base::button()
        .test_id(&format!("follow-{}", entry.with(|e| e.symbol.clone())))
        .accessibility_label(move || {
            Some(
                if watched.get() {
                    copy("Remove from watchlist", "移出自选")
                } else {
                    copy("Add to watchlist", "加入自选")
                }
                .into(),
            )
        })
        .on_press(move || {
            let row = entry.get();
            report(match untracked(|| saved(&row)) {
                Some((id, true)) => unwatch(&id),
                _ => follow(&row).map(|_| ()),
            });
        })
        .size(px(48.0))
        .mr(px(-12.0))
        .items_center()
        .justify_center()
        .child(dynamic(move || {
            if watched.get() {
                icon(Icon::StarFilled, 20.0, color::accent()).into_element()
            } else {
                icon(Icon::Star, 20.0, color::muted()).into_element()
            }
        }))
        .into_element()
}

fn new_purchase(name: &str, currency: Currency, listing: Option<&Entry>) {
    let mut bytes = [0; 12];
    if getrandom::fill(&mut bytes).is_err() {
        show_toast(s().error_transaction_storage, None);
        return;
    }
    let id = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let book = ledger::holdings_snapshot();
    let name = listing.map_or_else(
        || name.to_owned(),
        |entry| holdings::suggested_name(entry.name(), &entry.symbol, &book.securities),
    );
    match holdings::Security::new_in(&id, &name, currency) {
        Ok(security) => {
            super::holdings::open_purchase(security, listing.map(|entry| entry.binding(&id)))
        }
        Err(error) => show_toast(super::holdings::failure(&error), None),
    }
}

/// Offer saved securities even when the catalog is unavailable. A manual
/// name is a draft until the owner explicitly saves a purchase or opening.
fn purchase_choices(search: Search) -> impl IntoElement {
    let unit = signal(Currency::CNY);
    dynamic(move || {
        let query = search.term();
        let needle = query.to_lowercase();
        let book = ledger::holdings_snapshot();
        let bindings = super::super::catalog::bindings();
        let mut list = view().gap_2();
        let mut exact = false;
        let mut shown = 0;
        for security in &book.securities {
            let binding = bindings.iter().find(|b| b.security == security.id);
            let code = binding.map_or("", |b| b.symbol.as_str());
            exact |= security.name.to_lowercase() == needle || code.to_lowercase() == needle;
            if shown >= 12
                || (!needle.is_empty()
                    && !security.name.to_lowercase().contains(&needle)
                    && !code.to_lowercase().contains(&needle))
            {
                continue;
            }
            let name = if binding.is_some_and(|b| b.market == "us_stock") {
                code
            } else {
                &security.name
            };
            let selected = security.clone();
            list = list.child(
                row_button(move || {
                    dismiss_keyboard();
                    super::holdings::open_purchase(selected.clone(), None);
                })
                .test_id(&format!("trade-existing-{}", security.id))
                .min_h(px(48.0))
                .items_center()
                .gap_2()
                .child(text(name.to_owned()).typo(Type::Headline).flex_1())
                .child(
                    text(security.currency().code())
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .child(icon(Icon::ChevronRight, 15.0, color::muted())),
            );
            shown += 1;
        }
        if !query.is_empty() && !exact && query.chars().count() <= holdings::Security::MAX_NAME {
            let label = format!("{} · {}", copy("Enter manually", "手动录入"), query);
            list = list
                .child(pill_segmented(
                    Currency::ALL
                        .into_iter()
                        .map(|code| Segment::new(code, move || code.code().into()))
                        .collect(),
                    move || unit.get(),
                    move |next| unit.set(next),
                ))
                .child(
                    Btn::secondary()
                        .label(move || label.clone().into())
                        .on_press(move || {
                            dismiss_keyboard();
                            new_purchase(&query, unit.get_untracked(), None);
                        })
                        .test_id("trade-manual"),
                );
        }
        list
    })
}

/// One picker, with explicit watch and purchase destinations.
pub(crate) fn search_page(buy: bool) -> nsh_core::element::NavPage {
    let search = Search::new();
    let terms = signal(recent());
    let open = move |entry: Entry| {
        remember(search.text());
        dismiss_keyboard();
        let known = untracked(|| saved(&entry));
        if buy {
            if let Some((id, _)) = known {
                if let Some(sec) = ledger::holdings_snapshot()
                    .securities
                    .iter()
                    .find(|s| s.id == id)
                {
                    super::holdings::open_purchase(sec.clone(), None);
                }
            } else if let Some(currency) = Currency::parse(&entry.currency) {
                new_purchase(entry.name(), currency, Some(&entry));
            }
            return;
        }
        let id = match known {
            Some((id, _)) => Ok(id),
            // Prices are only collected for a followed listing.
            None => follow(&entry).inspect(|_| {
                show_toast(copy("Added to watchlist", "已加入自选"), None);
            }),
        };
        match id {
            Ok(id) => nav::push(Route::Holding(id)),
            Err(cause) => report(Err(cause)),
        }
    };
    let body = view()
        .gap_4()
        .child(search.input())
        .child(when(
            move || search.is_empty() && !terms.with(Vec::is_empty),
            move || {
                view()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                text(|| copy("Recent searches", "最近搜索"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                            .child(
                                Btn::ghost()
                                    .size(crate::ui::Size::Small)
                                    .label(|| copy("Clear", "清除").into())
                                    .on_press(move || {
                                        Storage::remove_item(RECENT);
                                        terms.set(Vec::new());
                                    }),
                            ),
                    )
                    .child(view().flex_row().flex_wrap().gap_2().children(
                        terms.get().into_iter().map(move |term| {
                            let label = term.clone();
                            crate::ui::button::suggestion_chip(
                                move || label.clone().into(),
                                || false,
                                move || search.set(term.clone()),
                            )
                        }),
                    ))
            },
        ))
        .child(when(
            move || !buy && search.is_empty() && terms.with(Vec::is_empty),
            || {
                text(|| {
                    copy(
                        "Follow a listing without buying it.",
                        "关注证券，无需先记录买入。",
                    )
                })
                .typo(Type::Subhead)
                .text_color(color::muted())
            },
        ))
        .child(buy.then(|| purchase_choices(search)))
        .child(search.results(open, if buy { None } else { Some(star) }));
    crate::features::settings::ui::kit::managed_page(
        move || {
            if buy {
                copy("Buy security", "买入证券")
            } else {
                copy("Search securities", "搜索证券")
            }
            .into()
        },
        nav::pop,
        body,
        view(),
        crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
        None,
    )
}

#[derive(Clone, Copy)]
struct Journal {
    security: Stored<String>,
    draft: Signal<String>,
    editing: Signal<Option<research::Note>>,
    revision: Signal<u32>,
    visible: Signal<usize>,
    error: Signal<bool>,
}

impl Journal {
    fn dirty(self) -> bool {
        self.editing.with(|note| {
            let saved = note.as_ref().map_or("", |n| n.body.trim());
            self.draft.with(|s| s.trim() != saved)
        })
    }

    fn can_save(self) -> bool {
        self.dirty() && self.draft.with(|s| !s.trim().is_empty())
    }

    fn reset(self) {
        dismiss_keyboard();
        self.editing.set(None);
        self.draft.set(String::new());
        self.error.set(false);
    }

    fn save(self) -> bool {
        if !self.can_save() {
            return false;
        }
        let text = self.draft.get_untracked();
        let result = sql(|c| {
            if let Some(note) = self.editing.get_untracked() {
                return research::edit_note(c, &note.id, &text);
            }
            let day = clock::today().0;
            let id = self.security.get();
            let book = ledger::holdings_snapshot();
            let price = book
                .quotes
                .iter()
                .rev()
                .find(|q| q.security == id && q.day == day)
                .map(|q| q.price);
            research::add_note(c, &id, day, price, &text).map(|()| true)
        });
        if matches!(result, Ok(true)) {
            self.reset();
            self.revision.update(|n| *n += 1);
            true
        } else {
            self.error.set(true);
            false
        }
    }
}

fn notes(form: Journal) -> Result<AnyElement, String> {
    let Journal {
        security,
        draft,
        editing,
        revision,
        visible,
        error,
    } = form;
    let id = security.get();
    let book = ledger::holdings_snapshot();
    let sec = book
        .securities
        .iter()
        .find(|s| s.id == id)
        .ok_or("Unknown listing")?;
    let mut body = view()
        .gap_3()
        .child(text(sec.name.clone()).typo(Type::Headline))
        .child(
            editing_input(draft, move |_| error.set(false))
                .label(|| copy("Investment note", "投资笔记"))
                .placeholder(|| copy("What changed your view?", "记录判断和关注点"))
                .return_key_type(nsh_core::element::ReturnKeyType::Done)
                .on_submit(move |text: &str| {
                    draft.set(text.to_owned());
                    if form.can_save() {
                        crate::ui::haptics::outcome(form.save());
                    }
                }),
        );
    let selected = signal(None::<String>);
    enum Event<'a> {
        Note(research::Note),
        Trade(&'a holdings::Trade),
    }
    let today = clock::today().0;
    let mut history = Vec::new();
    for note in sql(|c| research::notes(c, &id))? {
        history.push((
            note.day
                .parse::<jiff::civil::Date>()
                .map_err(|_| "Invalid note date")?,
            Event::Note(note),
        ));
    }
    for trade in crate::features::finance::portfolio::holding::trades(&book, &id, today) {
        history.push((trade.at.date(), Event::Trade(trade)));
    }
    // Notes are dated to a day; preserve both the saved note order and trade times within it.
    history.sort_by_key(|(day, _)| std::cmp::Reverse(*day));
    let count = history.len();
    for (index, (date, event)) in history.into_iter().take(visible.get()).enumerate() {
        let day = s().axis_date(navi_health::meal::Day(date), date.year() != today.year());
        let is_trade = matches!(event, Event::Trade(_));
        let rail = view()
            .w(px(12.0))
            .items_center()
            .child(
                view()
                    .mt(px(6.0))
                    .size(px(7.0))
                    .rounded_full()
                    .bg(if is_trade {
                        color::muted()
                    } else {
                        color::accent()
                    }),
            )
            .child(
                (index + 1 < count)
                    .then(|| view().flex_1().mt(px(4.0)).w(px(1.0)).bg(color::line())),
            );
        let note = match event {
            Event::Note(note) => note,
            Event::Trade(t) => {
                let detail = if t.kind.changes_shares() {
                    holdings::format_units(t.quantity)
                } else if t.kind == holdings::Kind::Dividend {
                    super::currency::format(t.amount - t.fee, sec.currency())
                } else {
                    format!(
                        "{} × {}",
                        holdings::format_units(t.quantity),
                        super::currency::unit_price(t.price, sec.currency())
                    )
                };
                let label = format!("{} · {detail}", super::holdings::kind_label(t.kind));
                let files = crate::features::records::attachments::current(
                    "transaction",
                    &format!("trade:{}", t.id),
                );
                let row = view()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .pb_4()
                    .child(text(day).typo(Type::Caption).text_color(color::muted()))
                    .child(
                        text(label)
                            .typo(Type::Body)
                            .tabular_nums()
                            .text_color(color::ink()),
                    )
                    .child((!files.is_empty()).then(|| gallery::preview(files, 110.)));
                body = body.child(view().flex_row().gap_3().child(rail).child(row));
                continue;
            }
        };
        let label = if let Some(p) = note.price {
            format!("{day} · {}", super::currency::unit_price(p, sec.currency()))
        } else {
            day
        };
        let files = crate::features::records::attachments::current("investment", &note.id);
        let note_id = stored(note.id.clone());
        let delete = move || {
            spawn(async move {
                if crate::ui::confirm::destructive(
                    copy("Delete note?", "删除笔记？"),
                    copy(
                        "Photos will be detached from this note.",
                        "同时移除本笔记关联的照片。",
                    ),
                    s().cancel,
                    copy("Delete", "删除"),
                )
                .await
                {
                    if matches!(sql(|c| research::remove_note(c, &note_id.get())), Ok(true)) {
                        revision.update(|n| *n += 1);
                    } else {
                        error.set(true)
                    }
                }
            })
        };
        let chosen = move || selected.with(|id| note_id.with(|n| id.as_ref() == Some(n)));
        let entry = view()
            .flex_1()
            .min_w(px(0.0))
            .gap_1()
            .pb_4()
            .child(
                crate::ui::surface::row_button(move || {
                    selected.set((!chosen()).then(|| note_id.get()));
                })
                .flex_col()
                .items_start()
                .gap_1()
                .px_0()
                .py_0()
                .child(text(label).typo(Type::Caption).text_color(color::muted()))
                .child(
                    text(note.body.clone())
                        .typo(Type::Body)
                        .text_color(color::ink()),
                ),
            )
            .child((!files.is_empty()).then(|| gallery::preview(files, 110.)))
            .child(when(chosen, move || {
                let original = note.clone();
                view()
                    .flex_row()
                    .child(
                        Btn::ghost()
                            .label(|| copy("Edit", "编辑").into())
                            .disabled(move || editing.with(Option::is_some) || form.dirty())
                            .on_press(move || {
                                editing.set(Some(original.clone()));
                                draft.set(original.body.clone());
                            }),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Photos", "照片").into())
                            .disabled(move || editing.with(Option::is_some) || form.dirty())
                            .on_press(move || show(Panel::Photos(note_id.get()))),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Delete", "删除").into())
                            .disabled(move || editing.with(Option::is_some) || form.dirty())
                            .on_press(move || {
                                delete();
                            }),
                    )
            }));
        body = body.child(view().flex_row().gap_3().child(rail).child(entry));
    }
    if count > visible.get() {
        body = body.child(
            Btn::ghost()
                .label(|| copy("Show more", "查看更多").into())
                .on_press(move || visible.update(|n| *n += 20)),
        );
    }
    Ok(body.into_element())
}

pub(crate) fn host() -> impl IntoElement {
    let state = global::<Active>();
    let owner = signal(String::new());
    sheet::retained(
        move || state.get().0,
        move |panel| {
            let nested = matches!(panel, Panel::Photos(_));
            let title = match &panel {
                Panel::Journal(id) => {
                    owner.set(id.clone());
                    copy("Investment notes", "投资笔记")
                }
                Panel::Photos(_) => copy("Photos", "照片"),
            };
            let form = Journal {
                security: stored(owner.get_untracked()),
                draft: signal(String::new()),
                editing: signal(None),
                revision: signal(0u32),
                visible: signal(20),
                error: signal(false),
            };
            let back = crate::shell::components::parts::guarded_back(
                move || form.dirty(),
                || false,
                move || {
                    dismiss_keyboard();
                    if nested {
                        journal(&owner.get_untracked())
                    } else {
                        state.set(Active(None))
                    }
                },
            );
            let body = dynamic(move || {
                form.revision.get();
                let result = match &panel {
                    Panel::Journal(_) => notes(form),
                    Panel::Photos(id) => {
                        Ok(gallery::editor("investment", id.clone()).into_element())
                    }
                };
                result.unwrap_or_else(|_| text(s().error_transaction_storage).into_element())
            });
            let cancel = crate::shell::components::parts::guarded_back(
                move || form.dirty(),
                || false,
                move || form.reset(),
            );
            let footer = view()
                .gap_2()
                .child(crate::ui::field::note(
                    move || {
                        form.error
                            .get()
                            .then(|| s().error_transaction_storage.into())
                    },
                    || true,
                ))
                .child((!nested).then(move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(when(
                            move || form.editing.with(Option::is_some),
                            move || Btn::quiet().label(|| s().cancel.into()).on_press(cancel),
                        ))
                        .child(
                            Btn::primary()
                                .label(|| copy("Save note", "保存笔记").into())
                                .disabled(move || !form.can_save())
                                .on_save(move || form.save())
                                .flex_1(),
                        )
                }));
            sheet::task_sheet(
                move || state.with(|s| s.0.is_some()),
                back,
                || SheetMode::Detail,
                sheet::step_header(move || title.into(), move || nested, back),
                body,
                footer,
            )
            .into_element()
        },
    )
}
