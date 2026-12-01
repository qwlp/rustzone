use crate::RustZone;
use gpui::{canvas, div, prelude::*, px, *};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Courses,
    Modules,
    Resources,
    Reader,
    Preview,
    ContentPreview,
    Assignment,
    Feed,
    Palette,
}

#[derive(Default)]
pub struct Motion {
    remaining: f32,
    last: Option<Instant>,
}
impl Motion {
    pub fn push(&mut self, delta: f32) {
        if self.remaining.signum() != delta.signum() {
            self.remaining = 0.;
        }
        self.remaining += delta;
    }
    pub fn advance(&mut self, dt: f32) -> f32 {
        let step = if self.remaining.abs() < 0.2 {
            self.remaining
        } else {
            self.remaining * (1. - (-dt / 0.038).exp())
        };
        let step = step.clamp(-160., 160.);
        self.remaining -= step;
        step
    }
    fn tick(&mut self, now: Instant) -> f32 {
        let dt = self.last.replace(now).map_or(1. / 120., |last| {
            now.duration_since(last).as_secs_f32().min(0.05)
        });
        self.advance(dt)
    }
    fn active(&self) -> bool {
        self.remaining.abs() > 0.001
    }
}

impl RustZone {
    pub fn smooth_surface(
        &self,
        area: Area,
        content: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Div {
        let view = cx.entity().downgrade();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(content)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        window.on_mouse_event(
                            move |event: &ScrollWheelEvent, phase, window, cx| {
                                if phase != DispatchPhase::Capture
                                    || !bounds.contains(&event.position)
                                {
                                    return;
                                }
                                let blocked = view
                                    .read_with(cx, |this, _| {
                                        let modal_open = this.palette_open
                                            || this.cookie_modal
                                            || this.settings_modal
                                            || this.note_editor.is_some()
                                            || this.lightbox_image.is_some();
                                        modal_open && area != Area::Palette
                                    })
                                    .unwrap_or(false);
                                if blocked {
                                    return;
                                }
                                if event.delta.precise() {
                                    let _ = view.update(cx, |this, _| {
                                        this.scroll_motion.remove(&area);
                                    });
                                    return;
                                }
                                let delta = event.delta.pixel_delta(px(84.));
                                if delta.y == px(0.)
                                    || event.modifiers.shift
                                    || event.modifiers.control
                                {
                                    return;
                                }
                                let _ = view.update(cx, |this, cx| {
                                    this.scroll_motion
                                        .entry(area)
                                        .or_default()
                                        .push(-f32::from(delta.y));
                                    if area == Area::ContentPreview {
                                        this.maybe_load_more_inline_pdf(cx);
                                    } else if area == Area::Preview {
                                        this.maybe_load_more_preview_pages(cx);
                                    }
                                    cx.notify();
                                });
                                window.prevent_default();
                                cx.stop_propagation();
                            },
                        );
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }

    pub fn tick_scroll(&mut self, window: &mut Window) {
        let now = Instant::now();
        for (area, motion) in &mut self.scroll_motion {
            let delta = motion.tick(now);
            if *area == Area::Reader {
                if let Some(reader) = &self.reader {
                    reader.list.scroll_by(px(delta));
                } else {
                    motion.remaining = 0.;
                }
            } else {
                let handle = match area {
                    Area::Courses => self.dashboard_scroll.0.borrow().base_handle.clone(),
                    Area::Modules => self.module_scroll.clone(),
                    Area::Resources => self.resource_scroll.0.borrow().base_handle.clone(),
                    Area::Assignment => {
                        let Some(assignment) = &self.assignment else {
                            motion.remaining = 0.;
                            continue;
                        };
                        assignment.scroll.clone()
                    }
                    Area::Preview => {
                        let Some(preview) = &self.doc_preview else {
                            motion.remaining = 0.;
                            continue;
                        };
                        preview.pdf_scroll.clone()
                    }
                    Area::ContentPreview => self.content_preview_scroll.clone(),
                    Area::Feed => self.feed_scroll.clone(),
                    Area::Palette => self.palette_scroll.0.borrow().base_handle.clone(),
                    Area::Reader => unreachable!(),
                };
                let offset = handle.offset();
                let y = (offset.y - px(delta)).clamp(-handle.max_offset().height, px(0.));
                handle.set_offset(point(offset.x, y));
                if offset.y == y {
                    motion.remaining = 0.;
                }
            }
        }
        self.scroll_motion.retain(|_, m| m.active());
        if !self.scroll_motion.is_empty() {
            window.request_animation_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Motion;
    #[test]
    fn time_based_easing_matches_at_different_refresh_rates() {
        let distance = |hz: u32| {
            let mut m = Motion::default();
            m.push(300.);
            (0..hz / 5).map(|_| m.advance(1. / hz as f32)).sum::<f32>()
        };
        assert!((distance(60) - distance(240)).abs() < 0.05);
        assert!(distance(200) > 298.);
    }
    #[test]
    fn reversal_responds_immediately_and_stops_without_overshoot() {
        let mut m = Motion::default();
        m.push(90.);
        let first = m.advance(1. / 200.);
        assert!(first > 0. && first < 90.);
        m.push(-90.);
        assert!(m.advance(1. / 200.) < 0.);
        for _ in 0..200 {
            m.advance(1. / 200.);
        }
        assert!(!m.active());
        assert_eq!(m.advance(1. / 200.), 0.);
    }
}
