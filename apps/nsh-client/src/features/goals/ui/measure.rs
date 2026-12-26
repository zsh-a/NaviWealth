//! A nested step in the goal editor. Only offer measures the owner can track.
use super::*;
use crate::{
    features::metrics::Domain,
    ui::field::{filter_matches, search_field},
};

fn group(domain: Domain) -> &'static str {
    match domain {
        Domain::Money => copy("Money", "收支"),
        Domain::Assets => copy("Assets", "资产"),
        Domain::Meal => copy("Nutrition", "饮食"),
        Domain::Body => copy("Body", "身体"),
        Domain::Activity => copy("Activity", "活动与追踪"),
        Domain::Dining => copy("Dining costs", "餐费与关联"),
    }
}

pub(super) fn picker(
    current: Metric,
    can_track: bool,
    select: impl Fn(Metric) + Copy + 'static,
) -> impl IntoElement {
    let options = Metric::ALL
        .iter()
        .copied()
        .filter(|m| {
            m.can_target()
                && match m {
                    Metric::Frequency => can_track,
                    Metric::Steps | Metric::Sleep => Spec::new(*m).available(),
                    _ => true,
                }
        })
        .collect::<Vec<_>>();
    let query = signal(String::new());
    let search = || copy("Search measures", "搜索指标");
    view()
        .child(search_field(
            query,
            "goal-measure-search",
            search,
            search(),
            false,
            None::<fn()>,
            move || query.set(String::new()),
        ))
        .child(dynamic(move || {
            let term = query.get();
            let matches = options
                .iter()
                .copied()
                .filter(|m| filter_matches(&term, &[m.title(), group(m.domain())]))
                .collect::<Vec<_>>();
            if matches.is_empty() {
                return view().pt_4().child(secondary(
                    copy("No matching measures", "没有匹配的指标").into(),
                ));
            }
            view().children(
                matches
                    .chunk_by(|a, b| a.domain() == b.domain())
                    .map(|section| {
                        view()
                            .pt_4()
                            .child(
                                text(group(section[0].domain()))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                            .children(section.iter().copied().map(|metric| {
                                let selected = current == metric;
                                row_button(move || select(metric))
                                    .px_0()
                                    .min_h(px(48.))
                                    .selected(move || selected)
                                    .child(
                                        text(metric.title())
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .flex_1(),
                                    )
                                    .child(
                                        selected
                                            .then(|| icon(Icon::Check, 18., color::accent_ink())),
                                    )
                            }))
                    }),
            )
        }))
}
