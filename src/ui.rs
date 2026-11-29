use crate::theme::palette;
use gpui::{div, prelude::*, px, rgb, *};

pub struct Hint(pub SharedString);

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .text_size(px(12.))
            .bg(rgb(palette().raised))
            .text_color(rgb(palette().foreground))
            .border_1()
            .border_color(rgb(palette().border))
            .child(self.0.clone())
    }
}

pub fn icon(name: &'static str) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(19.))
        .flex_shrink_0()
        .text_color(rgb(palette().foreground))
}

pub fn icon_button(
    id: impl Into<ElementId>,
    name: &'static str,
    hint: &'static str,
) -> Stateful<Div> {
    icon_control(id, hint, icon(name))
}

pub fn icon_control(
    id: impl Into<ElementId>,
    hint: &'static str,
    child: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(36.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .rounded(px(palette().radius.min(4.)))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(palette().raised)))
        .tooltip(move |_, cx| cx.new(|_| Hint(hint.into())).into())
        .child(child)
}

pub fn caption(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(palette().muted))
        .child(text.into())
}

pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .px_4()
        .py_2()
        .rounded(px(palette().radius.min(4.)))
        .border_1()
        .border_color(rgb(palette().border))
        .bg(rgb(palette().panel))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(palette().raised)))
        .child(text.into())
}

pub fn pill(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .px_2()
        .py(px(2.))
        .rounded(px(palette().radius.min(4.)))
        .bg(rgb(palette().raised))
        .text_size(px(10.))
        .text_color(rgb(color))
        .child(text.into())
}
