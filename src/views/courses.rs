use super::kind_icon_and_color;
use crate::{
    CourseTab, RustZone, View,
    api::{Course, format_iso_short},
    scroll,
    theme::palette,
    ui::{
        Hint, caption, divider_color, divider_subtle, fs, h_divider, icon, icon_button,
        icon_control, r_md, tint,
    },
};
use gpui::{div, img, prelude::*, px, rgb, *};

impl RustZone {
    fn course_card(&self, ix: usize, course: &Course, cx: &mut Context<Self>) -> AnyElement {
        let chosen = course.clone();
        let files_course = course.clone();
        let activity_course = course.clone();
        let id = course.id;
        let pinned = self.state.is_course_pinned(id);
        let selected = self.keyboard_nav && ix == self.selected_index && !self.searching;
        let image = self.images.get(&id);
        let progress = self
            .content_cache
            .get(&id)
            .map(|toc| toc.completion());
        let photo_size = 88.;
        let thumbnail = div()
            .size(px(photo_size))
            .flex_shrink_0()
            .rounded(r_md())
            .overflow_hidden()
            .bg(tint(palette().foreground, 0x08))
            .when_some(image, |thumbnail, path| {
                thumbnail.child(img(path.clone()).size_full().object_fit(ObjectFit::Cover))
            })
            .when(image.is_none(), |thumbnail| {
                thumbnail
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("cap").size(px(30.)).text_color(rgb(palette().accent)))
            });
        let actions = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1()
            .child(
                icon_button(("course-files", id), "folder_open", "All files")
                    .size(px(28.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_course(files_course.clone(), cx);
                        this.set_course_tab(CourseTab::Files, cx);
                    })),
            )
            .child(
                icon_button(("course-activity", id), "bell", "Activity feed")
                    .size(px(28.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_course(activity_course.clone(), cx);
                        this.set_course_tab(CourseTab::Activity, cx);
                    })),
            )
            .child(
                icon_control(
                    ("pin-course", id),
                    if pinned {
                        "Unpin course · P"
                    } else {
                        "Pin course · P"
                    },
                    icon(if pinned { "star_filled" } else { "star" })
                        .size(px(14.))
                        .text_color(rgb(if pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .size(px(28.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_course(id);
                    this.rebuild_visible_courses();
                    cx.notify();
                })),
            );
        div()
            .id(("course", id))
            .flex_1()
            .min_w_0()
            .h(px(92.) + fs(60.))
            .px_3()
            .py_4()
            .border_b_1()
            .border_color(divider_subtle())
            .cursor_pointer()
            .hover(|style| style.bg(tint(palette().foreground, 0x08)))
            .when(selected, |tile| tile.bg(tint(palette().accent, 0x12)))
            .flex()
            .items_center()
            .gap_4()
            .on_click(cx.listener(move |this, _, _, cx| this.open_course(chosen.clone(), cx)))
            .child(thumbnail)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(caption(
                        course
                            .label()
                            .split('_')
                            .next()
                            .unwrap_or_default()
                            .to_owned(),
                    ))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .text_size(fs(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(fs(22.))
                            .line_clamp(2)
                            .whitespace_normal()
                            .child(course.title().to_owned()),
                    )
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
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .when_some(progress, |summary, (complete, total)| {
                                        summary
                                            .child(caption(format!("{complete} / {total} complete")))
                                            .when(total > 0, |summary| {
                                                summary.child(
                                                    div()
                                                        .w_full()
                                                        .max_w(px(160.))
                                                        .h(px(3.))
                                                        .bg(tint(palette().foreground, 0x12))
                                                        .child(
                                                            div()
                                                                .h_full()
                                                                .w(relative(
                                                                    complete as f32 / total as f32,
                                                                ))
                                                                .bg(rgb(palette().accent)),
                                                        ),
                                                )
                                            })
                                    }),
                            )
                            .child(actions),
                    ),
            )
            .into_any_element()
    }

    pub fn dashboard(&self, cx: &mut Context<Self>) -> AnyElement {
        let total = self.visible_courses_cache.len();
        let wide = self.viewport_width >= 1100.;
        let show_side = self.query.is_empty();
        let mut years: Vec<_> = self.courses.iter().filter_map(Course::year).collect();
        years.sort_unstable_by(|a, b| b.cmp(a));
        years.dedup();
        let mut tabs = div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_4()
            .flex_wrap()
            .border_b_1()
            .border_color(divider_color())
            .mb_6();
        for year in years.into_iter().map(Some).chain([None]) {
            let active = self.year == year;
            let label = year
                .map(|year| format!("{year}/{}", (year + 1) % 100))
                .unwrap_or_else(|| "All years".into());
            tabs = tabs.child(
                div()
                    .id(("year", year.unwrap_or(0)))
                    .px_1()
                    .py_2()
                    .text_size(fs(12.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(if active {
                        palette().accent
                    } else {
                        palette().muted
                    }))
                    .border_b_2()
                    .border_color(if active {
                        rgb(palette().accent)
                    } else {
                        tint(palette().foreground, 0)
                    })
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(palette().foreground)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.year = year;
                        this.selected_index = 0;
                        this.navigation += 1;
                        this.rebuild_visible_courses();
                        cx.notify();
                    })),
            );
        }
        let sidebar_width = f32::from(fs(260.)).clamp(320., 440.);
        let available_width =
            self.viewport_width.min(1600.) - 64. - if wide && show_side { sidebar_width + 32. } else { 0. };
        let cols = ((available_width + 16.) / (f32::from(fs(400.)) + 16.))
            .floor()
            .clamp(1., 3.) as usize;
        let row_count = total.div_ceil(cols);
        let courses = uniform_list(
            "course-grid",
            row_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|row_ix| {
                        let mut row = div().w_full().flex().gap_4().pb_3();
                        for col in 0..cols {
                            let ix = row_ix * cols + col;
                            row = if let Some(course) = this.visible_courses_cache.get(ix) {
                                row.child(this.course_card(ix, course, cx))
                            } else {
                                row.child(div().flex_1().min_w_0())
                            };
                        }
                        row.into_any_element()
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .flex_1()
        .min_h_0()
        .w_full()
        .track_scroll(self.dashboard_scroll.clone());
        let heading = |name: &'static str, label: &'static str| {
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_2()
                .text_size(fs(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon(name).size(px(16.)).text_color(rgb(palette().accent)))
                .child(label)
        };
        let primary = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex_shrink_0()
                    .pb_3()
                    .border_b_1()
                    .border_color(divider_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(heading("cap", "Your courses").child(caption(total.to_string())))
                    .child(
                        crate::ui::button_icon(
                            "course-sort-btn",
                            "sort",
                            self.state.course_sort.label(),
                        )
                        .px_2()
                        .py(px(5.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.course_sort = this.state.course_sort.next();
                            this.state.save();
                            this.rebuild_visible_courses();
                            cx.notify();
                        })),
                    ),
            )
            .when(total == 0, |primary| {
                primary.child(div().py_6().child(caption(if self.loading {
                    "Loading your courses…"
                } else {
                    "No courses match. Try another year or search."
                })))
            })
            .child(self.smooth_surface(scroll::Area::Courses, courses, cx));

        let active_ids: std::collections::HashSet<_> = self
            .visible_courses_cache
            .iter()
            .map(|course| course.id)
            .collect();
        let now = crate::api::now_unix_secs();
        let mut upcoming: Vec<_> = self
            .deadlines_cache
            .iter()
            .filter(|(id, _)| active_ids.contains(id))
            .flat_map(|(id, deadlines)| {
                deadlines
                    .iter()
                    .filter(|deadline| {
                        deadline
                            .due_date
                            .as_deref()
                            .and_then(crate::api::parse_iso_unix)
                            .is_some_and(|due| due >= now)
                    })
                    .map(move |deadline| (*id, deadline.clone()))
            })
            .collect();
        upcoming.sort_by(|a, b| a.1.due_date.cmp(&b.1.due_date));
        let mut agenda = div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .pb_3()
                    .border_b_1()
                    .border_color(divider_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading("calendar", "Due next"))
                    .child(
                        icon_button("dashboard-deadlines", "arrow", "All deadlines · D").on_click(
                            cx.listener(|this, _, _, cx| this.set_view(View::Deadlines, cx)),
                        ),
                    ),
            );
        if upcoming.is_empty() {
            agenda = agenda.child(caption(if self.loading {
                "Syncing deadlines…"
            } else {
                "No upcoming deadlines."
            }));
        }
        for (ix, (course_id, deadline)) in upcoming.into_iter().take(4).enumerate() {
            let due = deadline
                .due_date
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_default();
            let course_title = self
                .courses
                .iter()
                .find(|course| course.id == course_id)
                .map(|course| course.title().to_owned())
                .unwrap_or_default();
            let due_color = if deadline.urgency(now) == crate::api::DeadlineUrgency::DueSoon {
                palette().yellow
            } else {
                palette().muted
            };
            agenda = agenda.child(
                div()
                    .id(("dashboard-due", ix))
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .flex()
                    .items_start()
                    .gap_3()
                    .py_3()
                    .border_b_1()
                    .border_color(divider_subtle())
                    .cursor_pointer()
                    .hover(|style| style.bg(tint(palette().foreground, 0x08)))
                    .child(
                        icon(if deadline.kind == crate::api::DeadlineKind::Assignment {
                            "clipboard-check"
                        } else {
                            "clock"
                        })
                        .size(px(18.))
                        .text_color(rgb(palette().accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(fs(13.))
                                    .line_height(fs(20.))
                                    .whitespace_normal()
                                    .child(deadline.title.clone()),
                            )
                            .child(caption(course_title).truncate())
                            .child(caption(due).text_color(rgb(due_color))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if deadline.kind == crate::api::DeadlineKind::Assignment {
                            if let Some(course) = this
                                .courses
                                .iter()
                                .find(|course| course.id == course_id)
                                .cloned()
                            {
                                this.open_course(course, cx);
                                this.open_assignment(course_id, deadline.id, None, cx);
                            }
                        } else {
                            this.open_url(&deadline.url, cx);
                        }
                    })),
            );
        }
        let mut recent = div()
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .pb_3()
                    .border_b_1()
                    .border_color(divider_subtle())
                    .child(heading("clock", "Recent")),
            );
        let mut shown = 0;
        for (ix, item) in self
            .state
            .recent_topics
            .iter()
            .filter(|item| active_ids.contains(&item.course_id))
            .take(4)
            .enumerate()
        {
            shown += 1;
            let (name, color) = kind_icon_and_color(&item.kind);
            let course_id = item.course_id;
            let topic_id = item.topic_id;
            let title = item
                .title
                .split_once('_')
                .filter(|(prefix, _)| {
                    prefix.chars().any(|c| c.is_ascii_digit())
                        && self
                            .courses
                            .iter()
                            .find(|course| course.id == course_id)
                            .is_some_and(|course| course.label().starts_with(prefix))
                })
                .map(|(_, title)| title)
                .unwrap_or(&item.title)
                .replace('_', " ");
            let attachment = self
                .activity_cache
                .get(&course_id)
                .into_iter()
                .flatten()
                .flat_map(|post| &post.attachments)
                .find(|attachment| {
                    use std::hash::{Hash, Hasher};
                    let mut hash = std::collections::hash_map::DefaultHasher::new();
                    attachment.url.hash(&mut hash);
                    hash.finish() == topic_id
                })
                .cloned();
            let recent_course = self
                .courses
                .iter()
                .find(|course| course.id == course_id)
                .cloned();
            let full_title = item.title.clone();
            recent = recent.child(
                div()
                    .id(("recent", ix))
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .flex()
                    .items_start()
                    .gap_3()
                    .py_3()
                    .border_b_1()
                    .border_color(divider_subtle())
                    .cursor_pointer()
                    .hover(|style| style.bg(tint(palette().foreground, 0x08)))
                    .tooltip(move |_, cx| cx.new(|_| Hint(full_title.clone().into())).into())
                    .child(icon(name).size(px(20.)).text_color(rgb(color)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(fs(12.))
                                    .line_height(fs(19.))
                                    .whitespace_normal()
                                    .line_clamp(2)
                                    .child(title),
                            )
                            .child(caption(item.course_title.clone()).truncate()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let (Some(attachment), Some(course)) = (&attachment, &recent_course) {
                            this.open_course(course.clone(), cx);
                            this.open_activity_attachment(attachment.clone(), cx);
                        } else {
                            this.jump_to_topic(course_id, topic_id, cx);
                        }
                    })),
            );
        }
        if shown == 0 {
            recent = recent.child(caption("Opened files and pages appear here."));
        }
        let sidebar = div()
            .id("dashboard-sidebar")
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_6()
            .pb_8()
            .child(agenda)
            .child(h_divider())
            .child(recent);
        let body = if wide && show_side {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_start()
                .gap_8()
                .child(primary.h_full())
                .child(
                    sidebar
                        .w(px(sidebar_width))
                        .h_full()
                        .flex_shrink_0()
                        .pl_8()
                        .border_l_1()
                        .border_color(divider_color()),
                )
        } else {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_5()
                .child(primary)
                .when(show_side, |body| {
                    body.child(h_divider()).child(sidebar.flex_1().w_full())
                })
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1600.))
            .mx_auto()
            .px_8()
            .pt_6()
            .pb_6()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_shrink_0()
                    .mb_3()
                    .text_size(fs(24.))
                    .font_weight(FontWeight::BOLD)
                    .child("Dashboard"),
            )
            .child(tabs)
            .child(body)
            .into_any_element()
    }
}
