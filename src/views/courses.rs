#[allow(unused_imports)]
use crate::{
    CourseTab, PaletteItem, RustZone, View,
    api::{Course, Module, format_iso_short},
    cache::{CourseViewMode, ResourceViewMode},
    scroll,
    theme::palette,
    ui::{Hint, button, caption, fs, icon, icon_button, icon_control, pill, r_lg, r_md, r_pill, r_sm, tint},
};
#[allow(unused_imports)]
use super::{kind_icon_and_color, topic_icon_and_color};
use gpui::{div, img, prelude::*, px, rgb, *};
#[allow(unused_imports)]
use std::{sync::Arc, time::Duration};

impl RustZone {
    fn course_card(&self, ix: usize, course: &Course, cx: &mut Context<Self>) -> AnyElement {
        let chosen = course.clone();
        let pin_id = course.id;
        let pinned = self.state.is_course_pinned(course.id);
        let focused = self.keyboard_nav && ix == self.selected_index && !self.searching;
        let image = self.images.get(&course.id);
        let resource_count = self
            .content_cache
            .get(&course.id)
            .map(|toc| toc.modules.iter().map(Module::count).sum::<usize>());
        let cover = div()
            .relative()
            .h(px(154.))
            .w_full()
            .bg(rgb(palette().raised))
            .overflow_hidden()
            .when_some(image, |s, path| {
                s.child(
                    img(Arc::<std::path::Path>::from(path.as_path()))
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Cover),
                )
            })
            .when(image.is_none(), |s| {
                s.flex().items_center().justify_center().child(
                    icon("cap")
                        .size(px(34.))
                        .text_color(rgb(palette().accent)),
                )
            })
            .child(
                div()
                    .id(("pin-course", course.id))
                    .absolute()
                    .top_3()
                    .right_3()
                    .size(px(30.))
                    .rounded(r_pill())
                    .bg(tint(palette().background, 0xc8))
                    .border_1()
                    .border_color(if pinned {
                        tint(palette().accent, 0xcc)
                    } else {
                        tint(palette().foreground, 0x22)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(palette().accent)))
                    .tooltip(move |_, cx| {
                        cx.new(|_| {
                            Hint(
                                if pinned {
                                    "Unpin course · P"
                                } else {
                                    "Pin course · P"
                                }
                                .into(),
                            )
                        })
                        .into()
                    })
                    .child(
                        icon(if pinned { "star_filled" } else { "star" })
                            .size(px(14.))
                            .text_color(rgb(if pinned {
                                palette().accent
                            } else {
                                palette().muted
                            })),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.state.toggle_pin_course(pin_id);
                        this.rebuild_visible_courses();
                        cx.notify();
                    })),
            );

        crate::motion::control(div()
            .id(("course", course.id))
            .flex_1()
            .min_w_0()
            .h(px(292.))
            .bg(rgb(palette().raised))
            .border_1()
            .border_color(if focused {
                tint(palette().accent, 0xdd)
            } else {
                tint(palette().foreground, 0x12)
            })
            .rounded(r_lg())
            .overflow_hidden()
            .cursor_pointer()
            .hover(|s| {
                s.border_color(tint(palette().accent, 0xbb))
                    .bg(tint(palette().foreground, 0x0e))
            })
            .flex()
            .flex_col()
            .on_click(cx.listener(move |this, _, _, cx| this.open_course(chosen.clone(), cx)))
            .child(cover)
            .child(
                div()
                    .p_4()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(palette().font.clone())
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().muted))
                                    .truncate()
                                    .child(course.label().to_owned()),
                            )
                            .when(pinned, |s| s.child(pill("PINNED", palette().accent))),
                    )
                    .child(
                        div()
                            .text_size(fs(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(fs(22.))
                            .child(course.title().to_owned()),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .when_some(resource_count, |s, count| {
                                        s.child(
                                            icon("layers")
                                                .size(px(12.))
                                                .text_color(rgb(palette().muted)),
                                        )
                                        .child(caption(format!("{count} resources")))
                                    }),
                            )
                            .child(
                                icon("arrow")
                                    .size(px(15.))
                                    .text_color(rgb(palette().accent)),
                            ),
                    ),
            )
            )
            .with_animation(
                ("card-enter", course.id),
                Animation::new(Duration::from_millis(220 + ix.min(6) as u64 * 20))
                    .with_easing(ease_out_quint()),
                |card, t| card.opacity(0.65 + 0.35 * t),
            )
            .into_any_element()
    }

    fn course_list_row(&self, ix: usize, course: &Course, cx: &mut Context<Self>) -> AnyElement {
        let chosen = course.clone();
        let pin_id = course.id;
        let pinned = self.state.is_course_pinned(course.id);
        let focused = self.keyboard_nav && ix == self.selected_index && !self.searching;
        let image = self.images.get(&course.id);
        let resource_count = self
            .content_cache
            .get(&course.id)
            .map(|toc| toc.modules.iter().map(Module::count).sum::<usize>());

        crate::motion::control(div()
            .id(("course-row", course.id))
            .w_full()
            .h(px(72.))
            .px_3()
            .my(px(2.))
            .rounded(r_md())
            .flex()
            .items_center()
            .gap_4()
            .when(focused, |s| s.bg(tint(palette().accent, 0x1c)))
            .hover(|s| s.bg(rgb(palette().raised)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open_course(chosen.clone(), cx)))
            .child(
                div()
                    .w(px(76.))
                    .h(px(48.))
                    .flex_shrink_0()
                    .rounded(r_sm())
                    .bg(rgb(palette().raised))
                    .overflow_hidden()
                    .when_some(image, |s, path| {
                        s.child(
                            img(Arc::<std::path::Path>::from(path.as_path()))
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Cover),
                        )
                    })
                    .when(image.is_none(), |s| {
                        s.flex().items_center().justify_center().child(
                            icon("cap")
                                .size(px(20.))
                                .text_color(rgb(palette().accent)),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(fs(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(course.title().to_owned()),
                            )
                            .when(pinned, |s| s.child(pill("PINNED", palette().accent))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(caption(course.label().to_owned()))
                            .when_some(resource_count, |s, count| {
                                s.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            icon("layers")
                                                .size(px(11.))
                                                .text_color(rgb(palette().muted)),
                                        )
                                        .child(caption(format!("{count} resources"))),
                                )
                            }),
                    ),
            )
            .child(
                icon_control(
                    ("pin-course-row", course.id),
                    if pinned { "Unpin · P" } else { "Pin course · P" },
                    icon(if pinned { "star_filled" } else { "star" })
                        .size(px(15.))
                        .text_color(rgb(if pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_course(pin_id);
                    this.rebuild_visible_courses();
                    cx.notify();
                })),
            )
            .child(
                icon("arrow")
                    .size(px(15.))
                    .text_color(rgb(palette().muted)),
            )
            )
            .with_animation(
                ("card-enter", course.id),
                Animation::new(Duration::from_millis(220 + ix.min(6) as u64 * 20))
                    .with_easing(ease_out_quint()),
                |card, t| card.opacity(0.65 + 0.35 * t),
            )
            .into_any_element()
    }

    pub fn dashboard(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut years: Vec<u32> = self.courses.iter().filter_map(Course::year).collect();
        years.sort_unstable_by(|a, b| b.cmp(a));
        years.dedup();
        let mut tabs = div().flex().items_center().gap_2().mb_5().flex_wrap();
        for year in years.into_iter().map(Some).chain([None]) {
            let active = self.year == year;
            let label = year
                .map(|y| format!("{y}/{}", (y + 1) % 100))
                .unwrap_or("All courses".into());
            let count = self
                .courses
                .iter()
                .filter(|c| year.is_none() || c.year() == year)
                .count();
            tabs = tabs.child(
                div()
                    .id(("year", year.unwrap_or(0)))
                    .px_3()
                    .py(px(6.))
                    .rounded(r_pill())
                    .bg(if active {
                        tint(palette().accent, 0x26)
                    } else {
                        tint(palette().foreground, 0x0b)
                    })
                    .text_color(rgb(if active {
                        palette().accent
                    } else {
                        palette().muted
                    }))
                    .text_size(fs(12.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .cursor_pointer()
                    .hover(|s| {
                        if active {
                            s.bg(tint(palette().accent, 0x30))
                        } else {
                            s.bg(tint(palette().foreground, 0x14))
                                .text_color(rgb(palette().foreground))
                        }
                    })
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        icon(if year.is_some() { "calendar" } else { "grid" })
                            .size(px(13.))
                            .text_color(rgb(if active {
                                palette().accent
                            } else {
                                palette().muted
                            })),
                    )
                    .child(label)
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(r_pill())
                            .bg(if active {
                                tint(palette().accent, 0x24)
                            } else {
                                tint(palette().foreground, 0x10)
                            })
                            .font_family(palette().font.clone())
                            .text_size(fs(10.))
                            .text_color(rgb(if active {
                                palette().accent
                            } else {
                                palette().muted
                            }))
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.year = year;
                        this.selected_index = 0;
                        this.navigation += 1;
                        this.rebuild_visible_courses();
                        cx.notify();
                    })),
            );
        }

        let mut recent_section = None;
        if !self.state.recent_topics.is_empty() && self.query.is_empty() {
            let mut strip = div().flex().gap_3().mb_5();
            for (ix, item) in self.state.recent_topics.iter().take(4).enumerate() {
                let course_id = item.course_id;
                let topic_id = item.topic_id;
                let (ico, color) = kind_icon_and_color(&item.kind);
                strip = strip.child(
                    div()
                        .id(("recent", ix))
                        .flex_1()
                        .min_w_0()
                        .px_3()
                        .py_3()
                        .rounded(r_lg())
                        .bg(rgb(palette().raised))
                        .border_1()
                        .border_color(tint(palette().foreground, 0x10))
                        .cursor_pointer()
                        .hover(|s| {
                            s.border_color(tint(palette().accent, 0x99))
                                .bg(tint(palette().foreground, 0x10))
                        })
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .size(px(34.))
                                .flex_shrink_0()
                                .rounded(r_sm())
                                .bg(tint(color, 0x20))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(ico).size(px(16.)).text_color(rgb(color))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(fs(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(fs(10.))
                                        .text_color(rgb(palette().muted))
                                        .truncate()
                                        .child(item.course_title.clone()),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.jump_to_topic(course_id, topic_id, cx);
                        })),
                );
            }
            recent_section = Some(
                div()
                    .child(
                        div()
                            .mb_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                icon("clock")
                                    .size(px(13.))
                                    .text_color(rgb(palette().accent)),
                            )
                            .child(
                                div()
                                    .text_size(fs(12.))
                                    .text_color(rgb(palette().muted))
                                    .child("Continue where you left off"),
                            ),
                    )
                    .child(strip),
            );
        }

        let total = self.visible_courses_cache.len();
        let view_mode = self.state.course_view_mode;
        let sort_mode = self.state.course_sort;
        let dash_w = self.viewport_width.min(1680.0);
        let cols = (((dash_w - 64.0) + 20.0) / 350.0).floor().clamp(2.0, 5.0) as usize;
        let row_count = match view_mode {
            CourseViewMode::Grid => total.div_ceil(cols),
            CourseViewMode::List => total,
        };

        let course_list = uniform_list(
            match view_mode {
                CourseViewMode::Grid => "course-grid",
                CourseViewMode::List => "course-list",
            },
            row_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| match view_mode {
                CourseViewMode::Grid => range
                    .map(|row_ix| {
                        let start = row_ix * cols;
                        let mut row = div().w_full().pb_5().flex().gap_5();
                        for col in 0..cols {
                            let ix = start + col;
                            if let Some(course) = this.visible_courses_cache.get(ix) {
                                row = row.child(this.course_card(ix, course, cx));
                            } else {
                                row = row.child(div().flex_1().min_w_0());
                            }
                        }
                        row.into_any_element()
                    })
                    .collect::<Vec<_>>(),
                CourseViewMode::List => range
                    .filter_map(|ix| {
                        this.visible_courses_cache
                            .get(ix)
                            .map(|c| this.course_list_row(ix, c, cx))
                    })
                    .collect::<Vec<_>>(),
            }),
        )
        .flex_1()
        .min_h_0()
        .w_full()
        .track_scroll(self.dashboard_scroll.clone());

        let view_switcher = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .rounded(r_md())
            .bg(rgb(palette().raised))
            .child(
                div()
                    .id("courses-view-grid")
                    .px_2()
                    .py(px(5.))
                    .rounded(r_sm())
                    .cursor_pointer()
                    .bg(if view_mode == CourseViewMode::Grid {
                        tint(palette().accent, 0x24)
                    } else {
                        tint(palette().foreground, 0x00)
                    })
                    .tooltip(|_, cx| cx.new(|_| Hint("Grid view".into())).into())
                    .child(icon("grid").size(px(14.)).text_color(rgb(
                        if view_mode == CourseViewMode::Grid {
                            palette().accent
                        } else {
                            palette().muted
                        },
                    )))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.course_view_mode = CourseViewMode::Grid;
                        this.state.save();
                        this.dashboard_scroll.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("courses-view-list")
                    .px_2()
                    .py(px(5.))
                    .rounded(r_sm())
                    .cursor_pointer()
                    .bg(if view_mode == CourseViewMode::List {
                        tint(palette().accent, 0x24)
                    } else {
                        tint(palette().foreground, 0x00)
                    })
                    .tooltip(|_, cx| cx.new(|_| Hint("List view".into())).into())
                    .child(icon("list").size(px(14.)).text_color(rgb(
                        if view_mode == CourseViewMode::List {
                            palette().accent
                        } else {
                            palette().muted
                        },
                    )))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.course_view_mode = CourseViewMode::List;
                        this.state.save();
                        this.dashboard_scroll.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    })),
            );

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1680.))
            .mx_auto()
            .flex()
            .flex_col()
            .px_8()
            .pt_6()
            .child(tabs)
            .when_some(recent_section, |s, section| s.child(section))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                icon("cap")
                                    .size(px(17.))
                                    .text_color(rgb(palette().accent)),
                            )
                            .child(
                                div()
                                    .text_size(fs(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Courses"),
                            )
                            .child(caption(format!("({total})"))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("course-sort-btn")
                                    .px_3()
                                    .py(px(6.))
                                    .rounded(r_pill())
                                    .bg(rgb(palette().raised))
                                    .hover(|s| {
                                        s.bg(tint(palette().foreground, 0x16))
                                            .text_color(rgb(palette().foreground))
                                    })
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(fs(12.))
                                    .text_color(rgb(palette().muted))
                                    .tooltip(|_, cx| {
                                        cx.new(|_| Hint("Cycle course sort order".into())).into()
                                    })
                                    .child(
                                        icon("sort")
                                            .size(px(13.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child(sort_mode.label())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.course_sort = this.state.course_sort.next();
                                        this.state.save();
                                        this.rebuild_visible_courses();
                                        cx.notify();
                                    })),
                            )
                            .child(view_switcher),
                    ),
            )
            .when(total == 0 && self.loading, |s| {
                s.child(
                    div().flex_1().flex().flex_col().items_center().justify_center().gap_3()
                        .child(icon("cap").size(px(40.)).text_color(rgb(palette().accent)))
                        .child(caption("Loading your courses…"))
                        .with_animation(
                            "courses-loading",
                            Animation::new(Duration::from_millis(1200)).repeat()
                                .with_easing(bounce(ease_in_out)),
                            |panel, t| panel.opacity(0.45 + 0.55 * t),
                        ),
                )
            })
            .when(total == 0 && !self.loading, |s| {
                s.child(
                    div()
                        .p_8()
                        .rounded(r_lg())
                        .bg(rgb(palette().panel))
                        .border_1()
                        .border_color(rgb(palette().border))
                        .child("No courses match this view. Try another year or clear your search."),
                )
            })
            .when(total > 0, |s| {
                s.child(self.smooth_surface(scroll::Area::Courses, course_list, cx))
            })
            .into_any_element()
    }

}
