//! Unified top-bar and corner action controls.

use std::rc::Rc;

use nsh_base::ButtonElement;
use nsh_core::{TransformOrigin, prelude::*};

use super::{
    Type, Typo,
    button::navigation_button,
    icons::{Icon, icon},
    theme::motion,
};

/// Ignore small reversals between the two thresholds.
pub fn title_compaction(offset: f32) -> Option<bool> {
    if offset >= 32.0 {
        Some(true)
    } else if offset <= 16.0 {
        Some(false)
    } else {
        None
    }
}

/// Keep the title's measured line and its neighbours fixed. A restored
/// page snaps to its own scale; only scrolling the same page animates.
pub fn reading_title<K: Copy + PartialEq + 'static>(
    heading: nsh_core::element::Text,
    state: impl Fn() -> (K, bool) + 'static,
) -> nsh_core::element::Text {
    let ratio = Type::PageTitle.metrics().0 / Type::LargeTitle.metrics().0;
    let state = computed(state);
    let (page, compact) = state.get_untracked();
    let previous = stored((page, compact));
    let size = move |small| if small { ratio } else { 1.0 };
    let scale = animated_value(size(compact));
    effect(move || {
        let (page, compact) = state.get();
        let target = size(compact);
        let (last, was_compact) = previous.replace((page, compact));
        if reduce_motion() || last != page || compact == was_compact {
            scale.set(target);
        } else {
            scale.timing(target, motion::REFLOW, motion::SETTLE);
        }
    });
    heading
        .typo(Type::LargeTitle)
        .transform_origin(TransformOrigin {
            x: px(0.0).into(),
            ..TransformOrigin::CENTER
        })
        .bind_scale(&scale)
}

/// Visual height of toolbar controls; hit slop preserves the 48 pt touch target.
pub const BAR_CONTROL: f32 = 40.0;

type Label = Rc<dyn Fn() -> SharedString>;

/// A circular 40 pt (48 pt touch) translucent icon button for page headers.
pub struct ToolbarIcon {
    glyph: Icon,
    label: Label,
}

impl ToolbarIcon {
    pub fn new(glyph: Icon, label: impl Fn() -> SharedString + 'static) -> Self {
        Self {
            glyph,
            label: Rc::new(label),
        }
    }

    pub fn on_press(self, press: impl Fn() + 'static) -> ButtonElement {
        let Self { glyph, label } = self;
        let control = navigation_button(BAR_CONTROL, move || label(), press)
            .style_with(super::material::toolbar);
        control.child(icon(glyph, 19.0, || super::theme::active().ink))
    }
}

pub(crate) type MenuRow = (Icon, &'static str, &'static str, Rc<dyn Fn()>);

/// Secondary actions on a detail page or inline review card.
pub(crate) fn more_menu(test_id: &'static str, rows: Vec<MenuRow>) -> AnyElement {
    use super::{
        Lift, color,
        theme::{shadow, size},
    };
    use crate::i18n::catalog::copy;
    use nsh_base::{MenuPresentation, menu, menu_item};
    menu()
        .presentation(MenuPresentation::Popover)
        .align(nsh_core::overlay::Align::End)
        .offset(px(6.0))
        .margin(px(12.0))
        .popup_style(|s| {
            crate::ui::material::dialog_finish(s)
                .min_w(px(208.0))
                .p(px(6.0))
                .rounded(px(18.0))
                .lift(&shadow::FLOAT)
        })
        .trigger(
            ToolbarIcon::new(Icon::More, || copy("More actions", "更多操作").into())
                .on_press(|| {})
                .test_id(test_id),
        )
        .children(rows.into_iter().map(|(glyph, label, test_id, run)| {
            let danger = matches!(glyph, Icon::Trash);
            menu_item()
                .test_id(test_id)
                .accessibility_label(Some(label.into()))
                .on_select(move || run())
                .min_h(px(size::TOUCH))
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .child(icon(
                    glyph,
                    18.0,
                    if danger {
                        color::danger()
                    } else {
                        color::muted()
                    },
                ))
                .child(text(label).typo(Type::Body).text_color(if danger {
                    color::danger()
                } else {
                    color::ink()
                }))
        }))
        .into_element()
}
