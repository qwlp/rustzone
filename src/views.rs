use crate::{
    CourseTab, PaletteItem, RustZone, View,
    api::{Course, Module, format_iso_short},
    cache::{CourseViewMode, ResourceViewMode},
    scroll,
    theme::palette,
    ui::{Hint, button, caption, icon, icon_button, icon_control, pill},
};
use gpui::{div, img, prelude::*, px, rgb, *};
use std::{sync::Arc, time::Duration};

fn topic_icon_and_color(topic: &crate::api::Topic, kind: &str) -> (&'static str, u32) {
    let p = palette();
    if topic.is_locked {
        return ("lock", p.muted);
    }
    let title_lower = topic.title.to_lowercase();
    if matches!(kind, "MP4" | "MOV" | "WEBM" | "MKV")
        || title_lower.contains("panopto")
        || title_lower.contains("recording")
        || title_lower.contains("video")
    {
        return ("video", p.purple);
    }
    if !topic.file() {
        return ("link", p.blue);
    }
    match kind {
        "PDF" => ("file_text", p.red),
        "PPTX" | "PPT" | "KEY" => ("slides", p.yellow),
        "HTML" | "HTM" => ("book", p.accent),
        "ZIP" | "TAR" | "GZ" | "7Z" | "RAR" => ("archive", p.purple),
        "DOCX" | "DOC" | "TXT" | "MD" | "CSV" | "RTF" => ("file_text", p.blue),
        _ => ("file", p.accent),
    }
}

fn kind_icon_and_color(kind: &str) -> (&'static str, u32) {
    let p = palette();
    match kind {
        "PDF" => ("file_text", p.red),
        "PPTX" | "PPT" | "KEY" => ("slides", p.yellow),
        "HTML" | "HTM" => ("book", p.accent),
        "ZIP" | "TAR" | "GZ" | "7Z" | "RAR" => ("archive", p.purple),
        "DOCX" | "DOC" | "TXT" | "MD" | "CSV" => ("file_text", p.blue),
        "LINK" => ("link", p.blue),
        _ => ("file", p.accent),
    }
}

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
            .h(px(126.))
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
                    .top_2()
                    .right_2()
                    .size(px(28.))
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(if pinned {
                        palette().accent
                    } else {
                        palette().border
                    }))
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

        div()
            .id(("course", course.id))
            .flex_1()
            .min_w_0()
            .h(px(266.))
            .bg(rgb(palette().panel))
            .border_1()
            .border_color(rgb(if focused {
                palette().accent
            } else {
                palette().border
            }))
            .rounded(px(palette().radius.max(6.)))
            .overflow_hidden()
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(palette().accent)))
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
                                    .text_size(px(11.))
                                    .text_color(rgb(palette().muted))
                                    .truncate()
                                    .child(course.label().to_owned()),
                            )
                            .when(pinned, |s| s.child(pill("PINNED", palette().accent))),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(22.))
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

        div()
            .id(("course-row", course.id))
            .w_full()
            .h(px(72.))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .border_b_1()
            .border_color(rgb(palette().border))
            .when(focused, |s| s.bg(rgb(palette().raised)))
            .hover(|s| s.bg(rgb(palette().raised)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open_course(chosen.clone(), cx)))
            .child(
                div()
                    .w(px(76.))
                    .h(px(48.))
                    .flex_shrink_0()
                    .rounded(px(palette().radius.max(5.)))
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
                                    .text_size(px(14.))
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
                    .rounded(px(palette().radius.min(6.)))
                    .border_1()
                    .border_color(rgb(if active {
                        palette().accent
                    } else {
                        palette().border
                    }))
                    .bg(rgb(if active {
                        palette().accent
                    } else {
                        palette().panel
                    }))
                    .text_color(rgb(if active {
                        palette().background
                    } else {
                        palette().foreground
                    }))
                    .text_size(px(12.))
                    .cursor_pointer()
                    .hover(|s| {
                        if active {
                            s
                        } else {
                            s.bg(rgb(palette().raised))
                        }
                    })
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        icon(if year.is_some() { "calendar" } else { "grid" })
                            .size(px(13.))
                            .text_color(rgb(if active {
                                palette().background
                            } else {
                                palette().muted
                            })),
                    )
                    .child(label)
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(if active {
                                palette().background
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
                        .rounded(px(palette().radius.max(6.)))
                        .bg(rgb(palette().panel))
                        .border_1()
                        .border_color(rgb(palette().border))
                        .cursor_pointer()
                        .hover(|s| {
                            s.border_color(rgb(palette().accent))
                                .bg(rgb(palette().raised))
                        })
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .size(px(32.))
                                .flex_shrink_0()
                                .rounded(px(palette().radius.min(6.)))
                                .bg(rgb(palette().raised))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(ico).size(px(15.)).text_color(rgb(color))),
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
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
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
                                    .text_size(px(12.))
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
        let cols = 3usize;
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
            .rounded(px(palette().radius.min(6.)))
            .border_1()
            .border_color(rgb(palette().border))
            .bg(rgb(palette().panel))
            .overflow_hidden()
            .child(
                div()
                    .id("courses-view-grid")
                    .px_2()
                    .py(px(5.))
                    .cursor_pointer()
                    .bg(rgb(if view_mode == CourseViewMode::Grid {
                        palette().raised
                    } else {
                        palette().panel
                    }))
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
                    .cursor_pointer()
                    .bg(rgb(if view_mode == CourseViewMode::List {
                        palette().raised
                    } else {
                        palette().panel
                    }))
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
                                    .text_size(px(17.))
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
                                    .py(px(5.))
                                    .rounded(px(palette().radius.min(6.)))
                                    .border_1()
                                    .border_color(rgb(palette().border))
                                    .bg(rgb(palette().panel))
                                    .hover(|s| s.bg(rgb(palette().raised)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(11.))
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
            .when(total == 0 && !self.loading, |s| {
                s.child(
                    div()
                        .p_8()
                        .rounded(px(palette().radius.max(6.)))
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

    pub fn module_rows(
        &self,
        module: &Module,
        depth: usize,
        rows: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        let id = module.module_id;
        let expanded = self.expanded.contains(&id);
        let active = self.module == Some(id) && self.course_tab == CourseTab::Resources;
        let title: SharedString = module.title.clone().into();
        let mut row = div()
            .id(("module", id))
            .h(px(34.))
            .pl(px(8. + depth as f32 * 12.))
            .pr_2()
            .mb(px(2.))
            .rounded(px(palette().radius.min(5.)))
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(12.))
            .cursor_pointer()
            .when(active, |s| {
                s.bg(rgb(palette().raised))
                    .text_color(rgb(palette().accent))
            })
            .hover(|s| s.bg(rgb(palette().raised)))
            .on_click(cx.listener(move |this, _, _, cx| this.select_module(Some(id), cx)));
        if module.modules.is_empty() {
            row = row.child(
                icon(if module.is_locked {
                    "lock"
                } else if active {
                    "folder_open"
                } else {
                    "folder"
                })
                .size(px(14.))
                .text_color(rgb(if active {
                    palette().accent
                } else {
                    palette().muted
                })),
            );
        } else {
            row = row.child(
                icon_control(
                    ("expand", id),
                    "Expand or collapse",
                    icon("chevron")
                        .size(px(11.))
                        .text_color(rgb(palette().muted))
                        .with_transformation(Transformation::rotate(percentage(if expanded {
                            0.25
                        } else {
                            0.
                        }))),
                )
                .size(px(18.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.expanded.remove(&id) {
                        this.expanded.insert(id);
                    }
                    cx.notify();
                })),
            );
            row = row.child(
                icon(if expanded || active {
                    "folder_open"
                } else {
                    "folder"
                })
                .size(px(14.))
                .text_color(rgb(if active {
                    palette().accent
                } else {
                    palette().muted
                })),
            );
        }
        rows.push(
            row.child(div().flex_1().min_w_0().truncate().child(title))
                .child(caption(module.count().to_string()))
                .into_any_element(),
        );
        if expanded {
            for child in &module.modules {
                self.module_rows(child, depth + 1, rows, cx);
            }
        }
    }

    pub fn resource_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let file = topic.file();
        let is_downloading = self.downloading.contains(&id);
        let is_cached = row.is_cached;
        let is_pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let full_title = row.title.clone();
        let (icon_name, icon_color) = topic_icon_and_color(topic, &row.kind);
        let modified = topic
            .last_modified_date
            .as_deref()
            .map(format_iso_short)
            .filter(|s| !s.is_empty());

        div()
            .id(("resource", id))
            .w_full()
            .h(px(62.))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(rgb(palette().border))
            .when(selected, |s| s.bg(rgb(palette().raised)))
            .when(!topic.is_locked, |s| s.cursor_pointer())
            .hover(|s| s.bg(rgb(palette().raised)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(
                div()
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded(px(palette().radius.max(6.)))
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(icon_name).size(px(16.)).text_color(rgb(icon_color))),
            )
            .child(
                div()
                    .id(("resource-title", id))
                    .tooltip(move |_, cx| cx.new(|_| Hint(full_title.clone())).into())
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
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(row.title.clone()),
                            )
                            .when(is_downloading, |s| {
                                s.child(pill("SAVING…", palette().accent))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(pill(row.kind.clone(), icon_color))
                            .child(
                                icon("folder")
                                    .size(px(11.))
                                    .text_color(rgb(palette().muted)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.))
                                    .text_color(rgb(palette().muted))
                                    .truncate()
                                    .child(row.folder.clone()),
                            )
                            .when_some(modified, |s, date| s.child(caption(date))),
                    ),
            )
            .child(
                icon_control(
                    ("pin-topic", id),
                    if is_pinned { "Unpin · P" } else { "Pin resource · P" },
                    icon(if is_pinned { "star_filled" } else { "star" })
                        .size(px(15.))
                        .text_color(rgb(if is_pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_topic(course_id, id);
                    this.rebuild_rows();
                    cx.notify();
                })),
            )
            .when(file, |s| {
                s.child(
                    icon_control(
                        ("save", id),
                        if is_cached {
                            "Saved offline · Click to re-download"
                        } else {
                            "Save offline · D"
                        },
                        icon(if is_cached { "check" } else { "download" })
                            .size(px(16.))
                            .text_color(rgb(if is_cached {
                                palette().green
                            } else {
                                palette().muted
                            })),
                    )
                    .when(topic.is_locked || is_downloading, |s| s.opacity(0.4))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.resource(download.clone(), false, cx);
                    })),
                )
            })
            .when(!file, |s| {
                s.child(
                    div()
                        .size(px(36.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icon(if topic.is_locked { "lock" } else { "external" })
                                .size(px(15.))
                                .text_color(rgb(palette().muted)),
                        ),
                )
            })
            .into_any_element()
    }

    pub fn resource_compact_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let file = topic.file();
        let is_downloading = self.downloading.contains(&id);
        let is_cached = row.is_cached;
        let is_pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let (icon_name, icon_color) = topic_icon_and_color(topic, &row.kind);

        div()
            .id(("resource-compact", id))
            .w_full()
            .h(px(40.))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(rgb(palette().border))
            .when(selected, |s| s.bg(rgb(palette().raised)))
            .when(!topic.is_locked, |s| s.cursor_pointer())
            .hover(|s| s.bg(rgb(palette().raised)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(icon(icon_name).size(px(15.)).text_color(rgb(icon_color)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .truncate()
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .w(px(160.))
                    .text_size(px(11.))
                    .text_color(rgb(palette().muted))
                    .truncate()
                    .child(row.folder.clone()),
            )
            .child(pill(row.kind.clone(), icon_color))
            .child(
                icon_control(
                    ("pin-compact", id),
                    if is_pinned { "Unpin · P" } else { "Pin · P" },
                    icon(if is_pinned { "star_filled" } else { "star" })
                        .size(px(13.))
                        .text_color(rgb(if is_pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .size(px(28.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_topic(course_id, id);
                    this.rebuild_rows();
                    cx.notify();
                })),
            )
            .when(file, |s| {
                s.child(
                    icon_control(
                        ("save-compact", id),
                        if is_cached {
                            "Saved offline · Click to re-download"
                        } else {
                            "Save offline · D"
                        },
                        icon(if is_cached { "check" } else { "download" })
                            .size(px(14.))
                            .text_color(rgb(if is_cached {
                                palette().green
                            } else {
                                palette().muted
                            })),
                    )
                    .size(px(28.))
                    .when(topic.is_locked || is_downloading, |s| s.opacity(0.4))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.resource(download.clone(), false, cx);
                    })),
                )
            })
            .when(!file, |s| {
                s.child(
                    div()
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icon("external")
                                .size(px(13.))
                                .text_color(rgb(palette().muted)),
                        ),
                )
            })
            .into_any_element()
    }

    pub fn resource_card(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let file = topic.file();
        let is_downloading = self.downloading.contains(&id);
        let is_cached = row.is_cached;
        let is_pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let (icon_name, icon_color) = topic_icon_and_color(topic, &row.kind);

        div()
            .id(("resource-card", id))
            .flex_1()
            .min_w_0()
            .h(px(136.))
            .p_4()
            .rounded(px(palette().radius.max(6.)))
            .bg(rgb(palette().panel))
            .border_1()
            .border_color(rgb(if selected {
                palette().accent
            } else {
                palette().border
            }))
            .hover(|s| {
                s.border_color(rgb(palette().accent))
                    .bg(rgb(palette().raised))
            })
            .when(!topic.is_locked, |s| s.cursor_pointer())
            .flex()
            .flex_col()
            .gap_2()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(32.))
                                    .rounded(px(palette().radius.max(6.)))
                                    .bg(rgb(palette().raised))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(icon_name).size(px(16.)).text_color(rgb(icon_color))),
                            )
                            .child(pill(row.kind.clone(), icon_color)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                icon_control(
                                    ("pin-card", id),
                                    if is_pinned { "Unpin" } else { "Pin" },
                                    icon(if is_pinned { "star_filled" } else { "star" })
                                        .size(px(14.))
                                        .text_color(rgb(if is_pinned {
                                            palette().accent
                                        } else {
                                            palette().muted
                                        })),
                                )
                                .size(px(28.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.state.toggle_pin_topic(course_id, id);
                                    this.rebuild_rows();
                                    cx.notify();
                                })),
                            )
                            .when(file, |s| {
                                s.child(
                                    icon_control(
                                        ("save-card", id),
                                        if is_cached {
                                            "Saved offline · Click to re-download"
                                        } else {
                                            "Save offline"
                                        },
                                        icon(if is_cached { "check" } else { "download" })
                                            .size(px(14.))
                                            .text_color(rgb(if is_cached {
                                                palette().green
                                            } else {
                                                palette().muted
                                            })),
                                    )
                                    .size(px(28.))
                                    .when(topic.is_locked || is_downloading, |s| s.opacity(0.4))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.resource(download.clone(), false, cx);
                                    })),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(19.))
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        icon("folder")
                            .size(px(11.))
                            .text_color(rgb(palette().muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.))
                            .text_color(rgb(palette().muted))
                            .truncate()
                            .child(row.folder.clone()),
                    ),
            )
            .into_any_element()
    }

    pub fn course_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let course = self.course.as_ref().unwrap();
        let course_id = course.id;
        let mut tree = div()
            .w(px(260.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(palette().sidebar))
            .border_r_1()
            .border_color(rgb(palette().border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(palette().border))
                    .child(
                        icon_button("back", "back", "Back to courses · H")
                            .on_click(cx.listener(|this, _, _, cx| this.home(cx))),
                    )
                    .child(caption("All Courses")),
            )
            .child(
                div()
                    .id("all-resources")
                    .mx_3()
                    .mt_3()
                    .px_3()
                    .h(px(36.))
                    .rounded(px(palette().radius.min(5.)))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(12.))
                    .cursor_pointer()
                    .when(
                        self.module.is_none() && self.course_tab == CourseTab::Resources,
                        |s| {
                            s.bg(rgb(palette().raised))
                                .text_color(rgb(palette().accent))
                        },
                    )
                    .hover(|s| s.bg(rgb(palette().raised)))
                    .child(
                        icon("layers")
                            .size(px(14.))
                            .text_color(rgb(palette().accent)),
                    )
                    .child("All resources")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.course_tab = CourseTab::Resources;
                        this.select_module(None, cx);
                    })),
            );
        let mut title = "All resources".to_owned();
        let mut nodes = vec![];
        if let Some(toc) = &self.toc {
            for module in &toc.modules {
                self.module_rows(module, 0, &mut nodes, cx);
            }
            if let Some(id) = self.module
                && let Some(module) = toc.modules.iter().find_map(|m| m.find(id))
            {
                title = module.title.clone();
            }
        }
        tree = tree.child(
            self.smooth_surface(
                scroll::Area::Modules,
                div()
                    .id("module-tree")
                    .track_scroll(&self.module_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .children(nodes),
                cx,
            ),
        );
        if self.reader.is_some() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(tree)
                .child(self.reader_view(cx))
                .into_any_element();
        }
        let online = format!("/d2l/le/content/{}/Home", course.id);
        let news_count = self.news_cache.get(&course_id).map(|v| v.len());
        let grades_count = self.grades_cache.get(&course_id).map(|v| v.len());
        let total_resources = self
            .toc
            .as_ref()
            .map(|t| t.modules.iter().map(Module::count).sum::<usize>());

        let tab_btn = |id: &'static str,
                       ico: &'static str,
                       label: &'static str,
                       count: Option<usize>,
                       active: bool| {
            div()
                .id(id)
                .px_3()
                .py(px(7.))
                .rounded(px(palette().radius.min(6.)))
                .border_1()
                .border_color(rgb(if active {
                    palette().accent
                } else {
                    palette().border
                }))
                .bg(rgb(if active {
                    palette().accent
                } else {
                    palette().panel
                }))
                .text_color(rgb(if active {
                    palette().background
                } else {
                    palette().foreground
                }))
                .text_size(px(12.))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(rgb(palette().raised))
                    }
                })
                .flex()
                .items_center()
                .gap_2()
                .child(icon(ico).size(px(14.)).text_color(rgb(if active {
                    palette().background
                } else {
                    palette().muted
                })))
                .child(label)
                .when_some(count, |s, n| {
                    s.child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(if active {
                                palette().background
                            } else {
                                palette().muted
                            }))
                            .child(n.to_string()),
                    )
                })
        };

        let tab_bar = div()
            .flex()
            .items_center()
            .gap_2()
            .mb_4()
            .child(
                tab_btn(
                    "tab-resources",
                    "layers",
                    "Resources",
                    total_resources,
                    self.course_tab == CourseTab::Resources,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Resources, cx);
                })),
            )
            .child(
                tab_btn(
                    "tab-announcements",
                    "bell",
                    "Announcements",
                    news_count,
                    self.course_tab == CourseTab::Announcements,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Announcements, cx);
                })),
            )
            .child(
                tab_btn(
                    "tab-grades",
                    "award",
                    "Grades",
                    grades_count,
                    self.course_tab == CourseTab::Grades,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Grades, cx);
                })),
            );

        let body_content: AnyElement = match self.course_tab {
            CourseTab::Resources => {
                let downloadable_count = self
                    .rows
                    .iter()
                    .filter(|r| !r.topic.is_locked && r.topic.file())
                    .count();
                let view_mode = self.state.resource_view_mode;
                let sort_mode = self.state.resource_sort;
                let cols = 3usize;
                let item_count = match view_mode {
                    ResourceViewMode::Grid => self.rows.len().div_ceil(cols),
                    ResourceViewMode::List | ResourceViewMode::Compact => self.rows.len(),
                };
                let list = uniform_list(
                    match view_mode {
                        ResourceViewMode::List => "resources-list",
                        ResourceViewMode::Compact => "resources-compact",
                        ResourceViewMode::Grid => "resources-grid",
                    },
                    item_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        this.visible_rows = range.len();
                        match view_mode {
                            ResourceViewMode::List => range
                                .filter_map(|ix| {
                                    this.rows.get(ix).map(|row| this.resource_row(ix, row, cx))
                                })
                                .collect::<Vec<_>>(),
                            ResourceViewMode::Compact => range
                                .filter_map(|ix| {
                                    this.rows
                                        .get(ix)
                                        .map(|row| this.resource_compact_row(ix, row, cx))
                                })
                                .collect::<Vec<_>>(),
                            ResourceViewMode::Grid => range
                                .map(|row_ix| {
                                    let start = row_ix * cols;
                                    let mut grid_row = div().w_full().pt_3().flex().gap_3();
                                    for col in 0..cols {
                                        let ix = start + col;
                                        if let Some(r) = this.rows.get(ix) {
                                            grid_row = grid_row.child(this.resource_card(ix, r, cx));
                                        } else {
                                            grid_row = grid_row.child(div().flex_1().min_w_0());
                                        }
                                    }
                                    grid_row.into_any_element()
                                })
                                .collect::<Vec<_>>(),
                        }
                    }),
                )
                .flex_1()
                .min_h_0()
                .w_full()
                .track_scroll(self.resource_scroll.clone());

                let res_view_switcher = div()
                    .flex()
                    .items_center()
                    .rounded(px(palette().radius.min(6.)))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .bg(rgb(palette().panel))
                    .overflow_hidden()
                    .child(
                        div()
                            .id("res-view-list")
                            .px_2()
                            .py(px(5.))
                            .cursor_pointer()
                            .bg(rgb(if view_mode == ResourceViewMode::List {
                                palette().raised
                            } else {
                                palette().panel
                            }))
                            .tooltip(|_, cx| cx.new(|_| Hint("List view".into())).into())
                            .child(icon("list").size(px(13.)).text_color(rgb(
                                if view_mode == ResourceViewMode::List {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.resource_view_mode = ResourceViewMode::List;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("res-view-compact")
                            .px_2()
                            .py(px(5.))
                            .cursor_pointer()
                            .bg(rgb(if view_mode == ResourceViewMode::Compact {
                                palette().raised
                            } else {
                                palette().panel
                            }))
                            .tooltip(|_, cx| cx.new(|_| Hint("Compact view".into())).into())
                            .child(icon("compact").size(px(13.)).text_color(rgb(
                                if view_mode == ResourceViewMode::Compact {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.resource_view_mode = ResourceViewMode::Compact;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("res-view-grid")
                            .px_2()
                            .py(px(5.))
                            .cursor_pointer()
                            .bg(rgb(if view_mode == ResourceViewMode::Grid {
                                palette().raised
                            } else {
                                palette().panel
                            }))
                            .tooltip(|_, cx| cx.new(|_| Hint("Grid view".into())).into())
                            .child(icon("grid").size(px(13.)).text_color(rgb(
                                if view_mode == ResourceViewMode::Grid {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.resource_view_mode = ResourceViewMode::Grid;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    );

                let filter_bar = if self.available_kinds.len() > 1 {
                    let mut bar = div().flex().items_center().gap_2().py_2().flex_wrap();
                    let all_active = self.resource_filter.is_none();
                    bar = bar.child(
                        div()
                            .id("filter-all")
                            .px_2()
                            .py(px(3.))
                            .rounded(px(palette().radius.min(5.)))
                            .border_1()
                            .border_color(rgb(if all_active {
                                palette().accent
                            } else {
                                palette().border
                            }))
                            .bg(rgb(if all_active {
                                palette().raised
                            } else {
                                palette().panel
                            }))
                            .text_size(px(10.))
                            .text_color(rgb(if all_active {
                                palette().accent
                            } else {
                                palette().muted
                            }))
                            .cursor_pointer()
                            .child("All")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.resource_filter = None;
                                this.rebuild_rows();
                                cx.notify();
                            })),
                    );
                    for (ix, kind) in self.available_kinds.iter().enumerate() {
                        let k = kind.clone();
                        let active = self.resource_filter.as_deref() == Some(k.as_str());
                        let (ico, col) = if k == "OFFLINE" {
                            ("check", palette().green)
                        } else {
                            kind_icon_and_color(&k)
                        };
                        bar = bar.child(
                            div()
                                .id(("filter-kind", ix))
                                .px_2()
                                .py(px(3.))
                                .rounded(px(palette().radius.min(5.)))
                                .border_1()
                                .border_color(rgb(if active { col } else { palette().border }))
                                .bg(rgb(if active {
                                    palette().raised
                                } else {
                                    palette().panel
                                }))
                                .text_size(px(10.))
                                .text_color(rgb(if active { col } else { palette().muted }))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(icon(ico).size(px(11.)).text_color(rgb(col)))
                                .child(k.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.resource_filter.as_deref() == Some(k.as_str()) {
                                        this.resource_filter = None;
                                    } else {
                                        this.resource_filter = Some(k.clone());
                                    }
                                    this.rebuild_rows();
                                    cx.notify();
                                })),
                        );
                    }
                    Some(bar)
                } else {
                    None
                };

                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .pb_3()
                            .border_b_1()
                            .border_color(rgb(palette().border))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        icon("folder_open")
                                            .size(px(15.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(title),
                                    )
                                    .child(caption(format!("({})", self.rows.len()))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("res-sort-btn")
                                            .px_3()
                                            .py(px(5.))
                                            .rounded(px(palette().radius.min(6.)))
                                            .border_1()
                                            .border_color(rgb(palette().border))
                                            .bg(rgb(palette().panel))
                                            .hover(|s| s.bg(rgb(palette().raised)))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_size(px(11.))
                                            .text_color(rgb(palette().muted))
                                            .tooltip(|_, cx| {
                                                cx.new(|_| Hint("Cycle resource sort order".into()))
                                                    .into()
                                            })
                                            .child(
                                                icon("sort")
                                                    .size(px(13.))
                                                    .text_color(rgb(palette().accent)),
                                            )
                                            .child(sort_mode.label())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.resource_sort =
                                                    this.state.resource_sort.next();
                                                this.state.save();
                                                this.rebuild_rows();
                                                cx.notify();
                                            })),
                                    )
                                    .child(res_view_switcher)
                                    .when(downloadable_count > 0 && self.client.is_some(), |s| {
                                        s.child(
                                            div()
                                                .id("download-module")
                                                .px_3()
                                                .py(px(5.))
                                                .rounded(px(palette().radius.min(6.)))
                                                .border_1()
                                                .border_color(rgb(palette().border))
                                                .bg(rgb(palette().panel))
                                                .hover(|s| {
                                                    s.bg(rgb(palette().raised))
                                                        .border_color(rgb(palette().accent))
                                                })
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .text_size(px(11.))
                                                .child(
                                                    icon("download")
                                                        .size(px(13.))
                                                        .text_color(rgb(palette().accent)),
                                                )
                                                .child(format!("Save all ({downloadable_count})"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.download_visible_resources(cx);
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .when_some(filter_bar, |s, bar| s.child(bar))
                    .when(
                        self.rows.is_empty() && !self.loading && self.error.is_none(),
                        |s| s.child(div().py_8().child(caption("No resources found"))),
                    )
                    .child(self.smooth_surface(scroll::Area::Resources, list, cx))
                    .into_any_element()
            }
            CourseTab::Announcements => self.course_announcements_list(course_id, cx),
            CourseTab::Grades => self.course_grades_list(course_id, cx),
        };

        let panel = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .px_6()
            .pt_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .mb_2()
                    .child(pill(course.label().to_owned(), palette().muted))
                    .child(
                        div()
                            .id("course-online")
                            .px_3()
                            .py(px(5.))
                            .rounded(px(palette().radius.min(6.)))
                            .border_1()
                            .border_color(rgb(palette().border))
                            .bg(rgb(palette().panel))
                            .hover(|s| {
                                s.bg(rgb(palette().raised))
                                    .border_color(rgb(palette().accent))
                            })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(11.))
                            .text_color(rgb(palette().muted))
                            .child(icon("external").size(px(13.)).text_color(rgb(palette().accent)))
                            .child("Open in LearningZone")
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.open_url(&online, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb_4()
                    .child(course.title().to_owned()),
            )
            .child(tab_bar)
            .child(body_content)
            .with_animation(
                ("content-enter", self.navigation),
                Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
                |panel, t| {
                    panel
                        .opacity(0.6 + t * 0.4)
                        .relative()
                        .top(px((1. - t) * 5.))
                },
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(tree)
            .child(panel)
            .into_any_element()
    }

    fn course_announcements_list(&self, course_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let items = self.news_cache.get(&course_id).cloned().unwrap_or_default();
        let filtered: Vec<_> = items
            .into_iter()
            .filter(|n| {
                query.is_empty()
                    || n.title.to_lowercase().contains(&query)
                    || n.body.text.to_lowercase().contains(&query)
            })
            .collect();
        let mut list = div()
            .id("course-news-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .pb_6();
        if filtered.is_empty() {
            list = list.child(div().py_8().child(caption(if self.loading {
                "Loading announcements…"
            } else {
                "No announcements for this course."
            })));
        }
        for item in filtered {
            let title = item.title.clone();
            let html = if !item.body.html.is_empty() {
                item.body.html.clone()
            } else {
                format!("<p>{}</p>", item.body.text)
            };
            let url = format!("/d2l/lms/news/main.d2l?ou={course_id}");
            let preview: String = item.body.text.chars().take(180).collect();
            let date = item
                .start_date
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_default();
            list = list.child(
                div()
                    .id(("course-news", item.id))
                    .p_4()
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(palette().accent)))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(item.title.clone()),
                            )
                            .child(caption(date)),
                    )
                    .when(!preview.is_empty(), |s| {
                        s.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(palette().muted))
                                .child(preview),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.read_announcement(title.clone(), html.clone(), url.clone(), cx);
                    })),
            );
        }
        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

    fn course_grades_list(&self, course_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let grades = self.grades_cache.get(&course_id).cloned().unwrap_or_default();
        let filtered: Vec<_> = grades
            .into_iter()
            .filter(|g| {
                query.is_empty() || g.grade_object_name.to_lowercase().contains(&query)
            })
            .collect();
        let mut list = div()
            .id("course-grades-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .pb_6();
        if filtered.is_empty() {
            list = list.child(div().py_8().child(caption(if self.loading {
                "Loading grades…"
            } else {
                "No grades published for this course yet."
            })));
        }
        for (ix, grade) in filtered.iter().enumerate() {
            let score = grade.display_score();
            let ratio = grade.ratio();
            let score_color = match ratio {
                Some(r) if r >= 0.7 => palette().green,
                Some(r) if r >= 0.4 => palette().yellow,
                Some(_) => palette().red,
                None => palette().foreground,
            };
            let comment = grade
                .comments
                .as_ref()
                .map(|c| c.text.trim())
                .filter(|t| !t.is_empty())
                .map(str::to_owned);
            list = list.child(
                div()
                    .id(("grade-row", ix))
                    .p_4()
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(grade.grade_object_name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(score_color))
                                    .child(score),
                            ),
                    )
                    .when_some(comment, |s, text| {
                        s.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(palette().muted))
                                .child(text),
                        )
                    }),
            );
        }
        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

    pub fn deadlines_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let mut all: Vec<(String, crate::api::Deadline)> = Vec::new();
        for course in &self.courses {
            if let Some(items) = self.deadlines_cache.get(&course.id) {
                for item in items {
                    if query.is_empty()
                        || item.title.to_lowercase().contains(&query)
                        || course.name.to_lowercase().contains(&query)
                    {
                        all.push((course.title().to_owned(), item.clone()));
                    }
                }
            }
        }
        all.sort_by(|(_, a), (_, b)| match (&a.due_date, &b.due_date) {
            (Some(da), Some(db)) => da.cmp(db),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.title.cmp(&b.title),
        });

        let mut list = div()
            .id("deadlines-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_8()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_3()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Deadlines & Assessments"),
                    )
                    .child(caption(format!("{} items", all.len()))),
            );

        if all.is_empty() {
            list = list.child(div().p_6().bg(rgb(palette().panel)).child(caption(
                if self.loading {
                    "Loading assignments and quizzes…"
                } else {
                    "No assignments or quizzes found for your active courses."
                },
            )));
        }

        for (ix, (course_title, item)) in all.into_iter().enumerate() {
            let url = item.url.clone();
            let course_id = item.course_id;
            let due_label = item
                .due_date
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_else(|| "No due date".into());
            list = list.child(
                div()
                    .id(("deadline", ix))
                    .p_4()
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .hover(|s| s.border_color(rgb(palette().accent)))
                    .flex()
                    .items_center()
                    .gap_4()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_url(&url, cx);
                    }))
                    .child(pill(
                        item.kind.label(),
                        match item.kind {
                            crate::api::DeadlineKind::Assignment => palette().accent,
                            crate::api::DeadlineKind::Quiz => palette().yellow,
                        },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(item.title),
                            )
                            .child(caption(course_title)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(if item.due_date.is_some() {
                                palette().foreground
                            } else {
                                palette().muted
                            }))
                            .child(due_label),
                    )
                    .child(
                        icon_button(("deadline-course", ix), "folder", "Open course").on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(course) =
                                    this.courses.iter().find(|c| c.id == course_id).cloned()
                                {
                                    this.open_course(course, cx);
                                }
                            }),
                        ),
                    ),
            );
        }

        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

    pub fn announcements_view(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.reader.is_some() {
            return self.reader_view(cx);
        }
        let query = self.query.to_lowercase();
        let mut all: Vec<(u64, String, crate::api::NewsItem)> = Vec::new();
        for course in &self.courses {
            if let Some(items) = self.news_cache.get(&course.id) {
                for item in items {
                    if query.is_empty()
                        || item.title.to_lowercase().contains(&query)
                        || item.body.text.to_lowercase().contains(&query)
                        || course.name.to_lowercase().contains(&query)
                    {
                        all.push((course.id, course.title().to_owned(), item.clone()));
                    }
                }
            }
        }
        all.sort_by(|(_, _, a), (_, _, b)| b.start_date.cmp(&a.start_date));

        let mut list = div()
            .id("announcements-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_8()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_3()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Announcements"),
                    )
                    .child(caption(format!("{} posts", all.len()))),
            );

        if all.is_empty() {
            list = list.child(div().p_6().bg(rgb(palette().panel)).child(caption(
                if self.loading {
                    "Loading announcements…"
                } else {
                    "No announcements found for your active courses."
                },
            )));
        }

        for (ix, (course_id, course_title, item)) in all.into_iter().enumerate() {
            let title = item.title.clone();
            let html = if !item.body.html.is_empty() {
                item.body.html.clone()
            } else {
                format!("<p>{}</p>", item.body.text)
            };
            let url = format!("/d2l/lms/news/main.d2l?ou={course_id}");
            let preview: String = item.body.text.chars().take(200).collect();
            let date = item
                .start_date
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_default();
            list = list.child(
                div()
                    .id(("global-news", ix))
                    .p_4()
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(palette().accent)))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(pill(course_title, palette().accent))
                            .child(caption(date)),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.title),
                    )
                    .when(!preview.is_empty(), |s| {
                        s.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(palette().muted))
                                .child(preview),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.read_announcement(title.clone(), html.clone(), url.clone(), cx);
                    })),
            );
        }

        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

    pub fn cookie_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let has_profile = crate::auth::has_saved_profile();
        div()
            .id("cookie-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0., 0., 0., 0.65))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.cookie_modal = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("cookie-dialog")
                    .w(px(560.))
                    .p_6()
                    .rounded(px(palette().radius.max(6.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().accent))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Sign in to DMU LearningZone"),
                            )
                            .child(
                                icon_button("close-cookie-modal", "close", "Close · Esc").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.cookie_modal = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(21.))
                            .text_color(rgb(palette().muted))
                            .child("Sign in through DMU NetIQ & Microsoft MFA in a dedicated popup window. RustZone captures the LearningZone session automatically and closes the window once signed in.\n\nChecking \"Stay signed in\" lets RustZone renew expired sessions silently in the background."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                button(
                                    "browser-sso-btn",
                                    if self.auth_in_progress {
                                        "Waiting for DMU sign-in…"
                                    } else {
                                        "Sign in with DMU"
                                    },
                                )
                                .bg(rgb(palette().accent))
                                .text_color(rgb(palette().background))
                                .border_color(rgb(palette().accent))
                                .when(self.auth_in_progress, |s| s.opacity(0.6))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_browser_login(false, cx);
                                })),
                            )
                            .child(
                                button("paste-cookie-btn", "Paste Cookie from Clipboard").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.paste_cookie_from_clipboard(cx);
                                    }),
                                ),
                            )
                            .when(has_profile && !self.auth_in_progress, |s| {
                                s.child(
                                    button("clear-auth-profile", "Clear Saved Session")
                                        .text_color(rgb(palette().muted))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            match crate::auth::clear_saved_profile() {
                                                Ok(()) => {
                                                    this.status =
                                                        "Cleared saved browser sign-in profile"
                                                            .into();
                                                    this.cookie_modal_error = None;
                                                }
                                                Err(e) => {
                                                    this.cookie_modal_error = Some(e.to_string());
                                                }
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(caption(format!(
                        "Session file: {}",
                        self.cookie_file.display()
                    )))
                    .when_some(self.cookie_modal_error.clone(), |s, err| {
                        s.child(
                            div()
                                .p_3()
                                .bg(rgb(palette().raised))
                                .text_size(px(12.))
                                .text_color(rgb(palette().red))
                                .child(err),
                        )
                    }),
            )
            .into_any_element()
    }

    pub fn palette_results(&self) -> Vec<PaletteItem> {
        let q = self.palette_query.trim().to_lowercase();
        let mut out = Vec::new();

        // Quick actions
        let actions = [
            ("Go to Courses", "Navigation", crate::PaletteAction::View(View::Courses)),
            (
                "Go to Deadlines & Assessments",
                "Navigation",
                crate::PaletteAction::View(View::Deadlines),
            ),
            (
                "Go to Announcements",
                "Navigation",
                crate::PaletteAction::View(View::Announcements),
            ),
            (
                "Refresh Session & Live Data",
                "Action",
                crate::PaletteAction::Refresh,
            ),
            (
                "Sign in with DMU (Browser SSO)",
                "Action",
                crate::PaletteAction::BrowserLogin,
            ),
            (
                "Update Session Cookie",
                "Action",
                crate::PaletteAction::CookieModal,
            ),
            (
                "Toggle Reader Prose / Monospace Font",
                "Action",
                crate::PaletteAction::ToggleProseFont,
            ),
        ];
        for (title, subtitle, action) in actions {
            if q.is_empty() || title.to_lowercase().contains(&q) {
                out.push(PaletteItem {
                    title: title.into(),
                    subtitle: subtitle.into(),
                    badge: "CMD".into(),
                    action,
                });
            }
        }

        // Courses
        for course in &self.courses {
            if q.is_empty()
                || course.name.to_lowercase().contains(&q)
                || course.code.to_lowercase().contains(&q)
            {
                out.push(PaletteItem {
                    title: course.title().to_owned(),
                    subtitle: course.label().to_owned(),
                    badge: "COURSE".into(),
                    action: crate::PaletteAction::Course(course.id),
                });
            }
        }

        // Cached topics across all courses (only when query is non-empty so list stays fast & relevant)
        if !q.is_empty() {
            fn collect_topics(
                course_id: u64,
                course_title: &str,
                module: &Module,
                q: &str,
                out: &mut Vec<PaletteItem>,
            ) {
                if out.len() >= 60 {
                    return;
                }
                for topic in &module.topics {
                    if topic.title.to_lowercase().contains(q)
                        || module.title.to_lowercase().contains(q)
                    {
                        out.push(PaletteItem {
                            title: topic.title.clone(),
                            subtitle: format!("{course_title} · {}", module.title),
                            badge: topic.kind(),
                            action: crate::PaletteAction::Topic(course_id, topic.topic_id),
                        });
                        if out.len() >= 60 {
                            return;
                        }
                    }
                }
                for child in &module.modules {
                    collect_topics(course_id, course_title, child, q, out);
                }
            }
            for course in &self.courses {
                if let Some(toc) = self.content_cache.get(&course.id) {
                    for module in &toc.modules {
                        collect_topics(course.id, course.title(), module, &q, &mut out);
                    }
                }
            }
        }

        out.truncate(24);
        out
    }

    pub fn palette_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let items = self.palette_results();
        let count = items.len();
        let selected = self.palette_selected.min(count.saturating_sub(1));
        let list_height = if count == 0 {
            64.
        } else {
            (count.min(8) as f32) * 56.
        };
        let list_el: AnyElement = if count == 0 {
            div()
                .h(px(64.))
                .px_4()
                .flex()
                .items_center()
                .child(caption("No matching courses, resources or commands."))
                .into_any_element()
        } else {
            let items = Arc::new(items);
            let ul = uniform_list(
                "palette-list",
                count,
                cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|ix| {
                            let item = items.get(ix)?;
                            let action = item.action.clone();
                            let active = ix == selected;
                            let (ico, color) = match &item.action {
                                crate::PaletteAction::Course(_) => ("cap", palette().accent),
                                crate::PaletteAction::Topic(_, _) => {
                                    kind_icon_and_color(&item.badge)
                                }
                                crate::PaletteAction::View(View::Deadlines) => {
                                    ("calendar", palette().accent)
                                }
                                crate::PaletteAction::View(View::Announcements) => {
                                    ("bell", palette().accent)
                                }
                                crate::PaletteAction::View(_) => ("grid", palette().accent),
                                crate::PaletteAction::Refresh => ("refresh", palette().accent),
                                crate::PaletteAction::BrowserLogin
                                | crate::PaletteAction::CookieModal => ("key", palette().accent),
                                crate::PaletteAction::ToggleProseFont => ("book", palette().accent),
                            };
                            Some(
                                div()
                                    .id(("palette-item", ix))
                                    .w_full()
                                    .h(px(56.))
                                    .px_4()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .cursor_pointer()
                                    .bg(rgb(if active {
                                        palette().raised
                                    } else {
                                        palette().panel
                                    }))
                                    .hover(|s| s.bg(rgb(palette().raised)))
                                    .child(icon(ico).size(px(15.)).text_color(rgb(if active {
                                        palette().accent
                                    } else {
                                        color
                                    })))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .text_color(rgb(if active {
                                                        palette().accent
                                                    } else {
                                                        palette().foreground
                                                    }))
                                                    .truncate()
                                                    .child(item.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(rgb(palette().muted))
                                                    .truncate()
                                                    .child(item.subtitle.clone()),
                                            ),
                                    )
                                    .child(pill(item.badge.clone(), color))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.run_palette_action(action.clone(), cx);
                                    }))
                                    .into_any_element(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .w_full()
            .h_full()
            .track_scroll(self.palette_scroll.clone());

            div()
                .w_full()
                .h(px(list_height))
                .flex()
                .flex_col()
                .child(self.smooth_surface(scroll::Area::Palette, ul, cx))
                .into_any_element()
        };

        div()
            .id("palette-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0., 0., 0., 0.6))
            .flex()
            .items_start()
            .justify_center()
            .pt(px(90.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.palette_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette-dialog")
                    .w(px(620.))
                    .rounded(px(palette().radius.max(8.)))
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(rgb(palette().border))
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon("search").size(px(16.)).text_color(rgb(palette().accent)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(14.))
                                    .text_color(rgb(if self.palette_query.is_empty() {
                                        palette().muted
                                    } else {
                                        palette().foreground
                                    }))
                                    .child(if self.palette_query.is_empty() {
                                        "Jump to course, resource, or command…".into()
                                    } else {
                                        format!("{}│", self.palette_query)
                                    }),
                            )
                            .child(caption("Esc")),
                    )
                    .child(list_el),
            )
            .into_any_element()
    }

    pub fn image_lightbox(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (path, alt) = self.lightbox_image.as_ref()?;
        Some(
            div()
                .id("lightbox-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(hsla(0., 0., 0., 0.85))
                .p_8()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.lightbox_image = None;
                    cx.notify();
                }))
                .child(
                    img(Arc::<std::path::Path>::from(path.as_path()))
                        .max_w_full()
                        .max_h(px(720.))
                        .object_fit(ObjectFit::Contain),
                )
                .when(!alt.is_empty(), |s| s.child(caption(alt.clone())))
                .child(caption("Click anywhere or press Esc to close"))
                .into_any_element(),
        )
    }
}
