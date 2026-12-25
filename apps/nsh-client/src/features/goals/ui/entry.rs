//! Signed pages place small owner controls. They never receive a goal,
//! a rendered amount, or a callback with what the owner chose.
use super::*;
use crate::extension_host::{
    self,
    registry::providers::{self, ProviderKey},
};
use navi_finance::currency::Currency;

fn showing(key: ProviderKey) -> bool {
    let id = key.default_id();
    if providers::available(key).as_deref() != Some(id)
        || !extension_host::get(id).is_some_and(|e| e.bundled())
    {
        return false;
    }
    match nav::open().last() {
        Some(Route::ExtensionFeature { extension, .. } | Route::ExtensionPage(extension)) => {
            extension == id
        }
        None => matches!(
            (key, nav::tab()),
            (ProviderKey::Review, nav::Tab::Review) | (ProviderKey::Assets, nav::Tab::Assets)
        ),
        _ => false,
    }
}

#[derive(Clone, PartialEq, Props)]
pub struct DesignGoalActionProps {
    /// A supported Review metric.
    pub metric: Prop<String>,
    /// Currency of the linked dining projection.
    pub currency: Prop<Option<String>>,
}

/// Open the current goal or prepare an editable target for this reading.
#[component]
pub fn DesignGoalAction(props: DesignGoalActionProps) -> impl IntoElement {
    dynamic(move || {
        if !showing(ProviderKey::Review) {
            return None;
        }
        let (spec, label) = match props.metric.get().as_str() {
            "nutrition.protein" => (
                Spec::new(Metric::Protein),
                copy("Protein goal", "蛋白质目标"),
            ),
            "dining.personal_cost" => {
                let mut spec = Spec::new(Metric::PersonalCost);
                spec.currency = Some(Currency::parse(&props.currency.get()?)?);
                (spec, copy("Meal spending goal", "餐费目标"))
            }
            _ => return None,
        };
        Some(
            Btn::link()
                .icon(Icon::Target)
                .label(move || label.into())
                .on_press(move || open_metric(&spec))
                .test_id("review-metric-goal"),
        )
    })
}

#[derive(Clone, PartialEq, Props)]
pub struct DesignAllocationGoalsProps {
    /// The selected asset grouping, never a holding ID.
    pub dimension: Prop<String>,
}

/// Supplement the signed provider's exact weights with owner-defined bands.
#[component]
pub fn DesignAllocationGoals(props: DesignAllocationGoalsProps) -> impl IntoElement {
    dynamic(move || {
        if !showing(ProviderKey::Assets) {
            return None;
        }
        let key = props.dimension.get();
        let day = clock::today();
        let goals = all().ok()?;
        let bands = goals
            .iter()
            .filter(|g| {
                g.plan.active(day)
                    && g.plan.native().is_none()
                    && g.plan
                        .spec
                        .allocation
                        .as_ref()
                        .is_some_and(|b| b.dimension.key() == key)
            })
            .collect::<Vec<_>>();
        if bands.is_empty() {
            return None;
        }
        let mut windows = Windows::default();
        Some(view().children(bands.into_iter().map(|goal| {
            let id = goal.id.clone();
            let progress = goal.progress_in(day, &mut windows);
            let plan = &goal.plan;
            let delta = progress.as_ref().and_then(|r| {
                if r.met.is_some() {
                    r.difference(plan)
                } else {
                    r.point.note(r.span)
                }
            });
            row_button(move || open(id.clone()))
                .px_0()
                .gap_2()
                .test_id("allocation-band")
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .gap_1()
                        .child(
                            text(plan.label())
                                .typo(Type::Callout)
                                .text_color(color::ink()),
                        )
                        .child(secondary(plan.target())),
                )
                .child(delta.map(|v| {
                    text(v)
                        .typo(Type::Callout)
                        .tabular_nums()
                        .text_color(color::body())
                }))
                .child(icon(Icon::ChevronRight, 16., color::muted()))
        })))
    })
}
