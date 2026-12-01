use gpui::{prelude::*, *};
use std::time::Duration;

/// Preserves the usual div builder API and caller styling across controls.
#[derive(IntoElement)]
pub struct Control {
    element: Stateful<Div>,
}

pub fn control(element: Stateful<Div>) -> Control {
    Control { element }
}

impl Styled for Control {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl InteractiveElement for Control {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl StatefulInteractiveElement for Control {}

impl ParentElement for Control {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}

impl RenderOnce for Control {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        // Preserve positioning and hover handlers supplied by the caller. Moving a
        // control on hover also moves its hitbox and can repeatedly enter/leave it.
        self.element
    }
}

pub fn entrance() -> Animation {
    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint())
}

pub fn fade(panel: Div, t: f32) -> Div {
    // Entrance effects must not change layout or scroll viewport bounds.
    panel.opacity(0.65 + 0.35 * t)
}
