use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

const HOVER_DURATION: Duration = Duration::from_millis(150);

struct HoverState {
    started: Instant,
    from: f32,
    target: f32,
}

impl HoverState {
    fn value(&self, now: Instant) -> f32 {
        let t = (now.duration_since(self.started).as_secs_f32() / HOVER_DURATION.as_secs_f32())
            .clamp(0., 1.);
        let eased = 1. - (1. - t).powi(3);
        self.from + (self.target - self.from) * eased
    }

    fn target(&mut self, hovered: bool, now: Instant) {
        self.from = self.value(now);
        self.target = if hovered { 1. } else { 0. };
        self.started = now;
    }
}

/// Preserves the usual div builder API while sharing hover motion across controls.
#[derive(IntoElement)]
pub struct Control {
    element: Stateful<Div>,
    lift: f32,
}

pub fn control(element: Stateful<Div>) -> Control {
    Control { element, lift: 1.5 }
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Element::id(&self.element).expect("motion controls have an ID");
        let state = window.with_id(id, |window| {
            window.use_keyed_state("hover-motion", cx, |_, _| HoverState {
                started: Instant::now(),
                from: 0.,
                target: 0.,
            })
        });
        let value = state.read(cx).value(Instant::now());
        if (value - state.read(cx).target).abs() > 0.001 {
            window.request_animation_frame();
        }
        self.element
            .relative()
            .top(px(-self.lift * value))
            .on_hover(move |hovered, _, cx| {
                state.update(cx, |state, cx| {
                    state.target(*hovered, Instant::now());
                    cx.notify();
                });
            })
    }
}

pub fn entrance() -> Animation {
    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint())
}

pub fn slide(panel: Div, t: f32) -> Div {
    panel
        .opacity(0.65 + 0.35 * t)
        .relative()
        .top(px((1. - t) * 8.))
}

#[cfg(test)]
mod tests {
    use super::{HOVER_DURATION, HoverState};
    use std::time::Instant;

    #[test]
    fn hover_reverses_continuously_and_settles() {
        let start = Instant::now();
        let mut state = HoverState {
            started: start,
            from: 0.,
            target: 0.,
        };
        state.target(true, start);
        let midway = start + HOVER_DURATION / 2;
        let before = state.value(midway);
        assert!(before > 0. && before < 1.);
        state.target(false, midway);
        assert!((state.value(midway) - before).abs() < f32::EPSILON);
        assert_eq!(state.value(midway + HOVER_DURATION), 0.);
        state.target(true, midway + HOVER_DURATION);
        assert_eq!(state.value(midway + HOVER_DURATION * 2), 1.);
    }
}
