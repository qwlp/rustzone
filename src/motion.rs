//! Spring physics and transition presets powered by Rune's render-thread motion engine.
use rune::{Curve, Easing, Edge, El, Spring, Transition};

/// Crisp, responsive spring for interactive controls, active tabs, and selection indicators.
pub const SNAPPY: Spring = Spring::new(0.24, 0.08);

/// Smooth, zero-overshoot spring for layout panels, sidebars, and drawers.
pub const SMOOTH: Spring = Spring::new(0.32, 0.0);

/// Organic pop spring for modals, command palette, and toast notifications.
pub const POP: Spring = Spring::new(0.30, 0.14);

/// Fast hover enter / smooth exit curves for buttons and list rows.
pub fn hover_enter() -> Curve {
    Curve::tween(0.11, Easing::EASE_OUT)
}

pub fn hover_exit() -> Curve {
    Curve::tween(0.18, Easing::EASE_OUT)
}

/// Tactile press scale for buttons and cards.
pub const BTN_PRESS_SCALE: f32 = 0.965;
pub const CARD_PRESS_SCALE: f32 = 0.988;

/// Subtle vertical rise + fade for switching main views and detail panels.
pub fn view_transition() -> Transition {
    Transition::opacity().combined(Transition::offset(0.0, 10.0))
}

/// Crisp scale + rise + fade for modals and command palette.
pub fn modal_transition() -> Transition {
    Transition::opacity()
        .combined(Transition::scale(0.96))
        .combined(Transition::offset(0.0, 12.0))
}

/// Backdrop dimmer fade.
pub fn backdrop_transition() -> Transition {
    Transition::opacity()
}

/// Slide-in from trailing edge for outline/inspector panels.
pub fn side_panel_transition() -> Transition {
    Transition::opacity().combined(Transition::move_edge(Edge::Trailing))
}

/// Toast notification pop-in from bottom.
pub fn toast_transition() -> Transition {
    Transition::opacity()
        .combined(Transition::offset(0.0, 14.0))
        .combined(Transition::scale(0.96))
}

/// Attaches standard smooth hover/press physics to an interactive control.
pub fn interactive(el: El) -> El {
    el.press_scale(BTN_PRESS_SCALE)
        .hover_motion(hover_enter(), hover_exit())
}

/// Attaches subtle card press physics and hover motion.
pub fn interactive_card(el: El) -> El {
    el.press_scale(CARD_PRESS_SCALE)
        .hover_motion(hover_enter(), hover_exit())
}
