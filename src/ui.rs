use crate::theme::palette;
use gpui::{div, prelude::*, px, rgb, rgba, *};

/// Tasteful, crisp corner radii that scale gently with Hyprland rounding
/// without looking overly bubbly or falling back to harsh 0px boxes.
pub fn r_sm() -> Pixels {
    px(palette().radius.max(4.))
}

pub fn r_md() -> Pixels {
    px(palette().radius.max(6.))
}

pub fn r_lg() -> Pixels {
    px(palette().radius.max(8.))
}

pub fn r_pill() -> Pixels {
    px(palette().radius.max(5.))
}

/// Returns a soft translucent tint of a 24-bit RGB theme color (`alpha` in `0x00..=0xff`).
pub fn tint(color: u32, alpha: u8) -> Rgba {
    rgba((color << 8) | u32::from(alpha))
}

/// Scales a design-time pixel font size proportionally to the active base font size
/// (the detected Omarchy desktop size or a Settings override).
pub fn fs(base_px: f32) -> Pixels {
    let scale = (palette().font_size / 14.0).clamp(0.85, 1.65);
    px((base_px * scale).round())
}

/// Crisp hairline color for section, toolbar, and pane dividers.
pub fn divider_color() -> Rgba {
    tint(palette().foreground, 0x1c)
}

/// Softer hairline color for repeated list-row separators.
pub fn divider_subtle() -> Rgba {
    tint(palette().foreground, 0x14)
}

/// Full-width 1px horizontal divider.
pub fn h_divider() -> Div {
    div()
        .w_full()
        .h(px(1.))
        .flex_shrink_0()
        .bg(divider_color())
}

/// Vertical 1px divider for toolbars and button groups.
pub fn v_divider(height: f32) -> Div {
    div()
        .w(px(1.))
        .h(px(height))
        .flex_shrink_0()
        .bg(divider_color())
}

pub struct Hint(pub SharedString);

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py(px(6.))
            .rounded(r_sm())
            .text_size(fs(12.))
            .font_family(palette().font.clone())
            .bg(rgb(palette().raised))
            .text_color(rgb(palette().foreground))
            .border_1()
            .border_color(tint(palette().foreground, 0x1a))
            .shadow_md()
            .child(self.0.clone())
    }
}

pub fn icon(name: &'static str) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(16.))
        .flex_shrink_0()
        .text_color(rgb(palette().foreground))
}

pub fn icon_button(
    id: impl Into<ElementId>,
    name: &'static str,
    hint: &'static str,
) -> crate::motion::Control {
    icon_control(id, hint, icon(name))
}

pub fn icon_control(
    id: impl Into<ElementId>,
    hint: &'static str,
    child: impl IntoElement,
) -> crate::motion::Control {
    crate::motion::control(
        div()
            .id(id)
            .size(px(36.))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .rounded(r_md())
            .cursor_pointer()
            .hover(|s| s.bg(tint(palette().foreground, 0x12)))
            .active(|s| s.opacity(0.7))
            .tooltip(move |_, cx| cx.new(|_| Hint(hint.into())).into())
            .child(child),
    )
}

pub fn caption(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(fs(12.))
        .text_color(rgb(palette().muted))
        .child(text.into())
}

pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> crate::motion::Control {
    let label = text.into();
    crate::motion::control(
        div()
            .id(id)
            .px_4()
            .py(px(8.))
            .rounded(r_md())
            .border_1()
            .border_color(tint(palette().foreground, 0x16))
            .bg(rgb(palette().raised))
            .text_size(fs(13.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|s| s.bg(tint(palette().foreground, 0x18)))
            .active(|s| s.opacity(0.75))
            .when(!label.is_empty(), |button| button.child(label)),
    )
}

pub fn button_icon(
    id: impl Into<ElementId>,
    name: &'static str,
    text: impl Into<SharedString>,
) -> crate::motion::Control {
    let label = text.into();
    button(id, "")
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .child(TextIcon { name, size: 14. })
        .child(label)
}

pub fn label_icon(name: &'static str, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(TextIcon { name, size: 15. })
        .child(text.into())
}

// GPUI SVGs require an explicit paint color. Resolve it inside the parent's
// text-style scope so icons also remain legible on accent-colored buttons.
#[derive(IntoElement)]
struct TextIcon {
    name: &'static str,
    size: f32,
}

impl RenderOnce for TextIcon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        icon(self.name)
            .size(px(self.size))
            .text_color(window.text_style().color)
    }
}

pub fn pill(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded(r_pill())
        .bg(tint(color, 0x22))
        .font_family(palette().font.clone())
        .text_size(fs(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(text.into())
}
