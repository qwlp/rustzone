#[allow(unused_imports)]
use crate::{
    CourseTab, DeadlineFilter, PaletteItem, RustZone, View,
    api::{Course, DeadlineKind, DeadlineUrgency, Module, format_iso_short, now_unix_secs},
    cache::{CourseViewMode, ResourceViewMode},
    scroll,
    theme::palette,
    ui::{Hint, button, caption, fs, icon, icon_button, icon_control, pill, r_lg, r_md, r_pill, r_sm, tint},
};
#[allow(unused_imports)]
use super::{kind_icon_and_color, topic_icon_and_color};
use gpui::{div, prelude::*, px, rgb, *};
#[allow(unused_imports)]
use std::{sync::Arc, time::Duration};

impl RustZone {
    pub fn deadlines_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let now = now_unix_secs();
        let mut all: Vec<(String, crate::api::Deadline, DeadlineUrgency)> = Vec::new();
        for course in &self.courses {
            if let Some(items) = self.deadlines_cache.get(&course.id) {
                for item in items {
                    let kind_ok = match self.deadline_filter {
                        DeadlineFilter::All => true,
                        DeadlineFilter::Assignments => item.kind == DeadlineKind::Assignment,
                        DeadlineFilter::Quizzes => item.kind == DeadlineKind::Quiz,
                    };
                    if !kind_ok {
                        continue;
                    }
                    if query.is_empty()
                        || item.title.to_lowercase().contains(&query)
                        || course.name.to_lowercase().contains(&query)
                    {
                        let urgency = item.urgency(now);
                        all.push((course.title().to_owned(), item.clone(), urgency));
                    }
                }
            }
        }
        all.sort_by(|(_, a, ua), (_, b, ub)| {
            ua.cmp(ub).then_with(|| match (&a.due_date, &b.due_date) {
                (Some(da), Some(db)) => da.cmp(db),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.title.cmp(&b.title),
            })
        });

        let filter_pill = |id: &'static str, label: &'static str, target: DeadlineFilter| {
            let active = self.deadline_filter == target;
            div()
                .id(id)
                .px_3()
                .py(px(5.))
                .rounded(r_pill())
                .cursor_pointer()
                .text_size(fs(12.))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .bg(if active {
                    tint(palette().accent, 0x26)
                } else {
                    rgb(palette().raised)
                })
                .text_color(rgb(if active {
                    palette().accent
                } else {
                    palette().muted
                }))
                .hover(|s| s.text_color(rgb(palette().foreground)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.deadline_filter = target;
                    cx.notify();
                }))
        };

        let mut list = div()
            .id("deadlines-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1240.))
            .mx_auto()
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
                    .gap_4()
                    .mb_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(fs(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Deadlines & Assessments"),
                            )
                            .child(caption(format!("{} items", all.len()))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(filter_pill("dl-filter-all", "All", DeadlineFilter::All))
                            .child(filter_pill(
                                "dl-filter-assign",
                                "Assignments",
                                DeadlineFilter::Assignments,
                            ))
                            .child(filter_pill("dl-filter-quiz", "Quizzes", DeadlineFilter::Quizzes))
                            .child(
                                div()
                                    .id("export-deadlines-ics")
                                    .ml_2()
                                    .px_3()
                                    .py(px(5.))
                                    .rounded(r_md())
                                    .bg(tint(palette().accent, 0x22))
                                    .hover(|s| s.bg(tint(palette().accent, 0x34)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(fs(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(palette().accent))
                                    .child(
                                        icon("calendar")
                                            .size(px(13.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child("Export .ics")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_deadlines_ics(cx);
                                    })),
                            ),
                    ),
            );

        if all.is_empty() {
            list = list.child(div().p_6().rounded(r_md()).bg(rgb(palette().panel)).child(
                caption(if self.loading {
                    "Loading assignments and quizzes…"
                } else {
                    "No assignments or quizzes match this filter."
                }),
            ));
        }

        let mut last_group: Option<DeadlineUrgency> = None;
        for (ix, (course_title, item, urgency)) in all.into_iter().enumerate() {
            if last_group != Some(urgency) {
                last_group = Some(urgency);
                let group_color = match urgency {
                    DeadlineUrgency::Overdue => palette().red,
                    DeadlineUrgency::DueSoon => palette().yellow,
                    DeadlineUrgency::ThisWeek => palette().accent,
                    DeadlineUrgency::Later => palette().foreground,
                    DeadlineUrgency::NoDueDate => palette().muted,
                };
                list = list.child(
                    div()
                        .mt_3()
                        .mb_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(7.))
                                .h(px(7.))
                                .rounded(r_pill())
                                .bg(rgb(group_color)),
                        )
                        .child(
                            div()
                                .text_size(fs(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(group_color))
                                .child(urgency.label().to_uppercase()),
                        ),
                );
            }
            let url = item.url.clone();
            let course_id = item.course_id;
            let item_id = item.id;
            let is_assignment = item.kind == DeadlineKind::Assignment;
            let due_label = item
                .due_date
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_else(|| "No due date".into());
            let due_color = match urgency {
                DeadlineUrgency::Overdue => palette().red,
                DeadlineUrgency::DueSoon => palette().yellow,
                DeadlineUrgency::ThisWeek => palette().accent,
                DeadlineUrgency::Later => palette().foreground,
                DeadlineUrgency::NoDueDate => palette().muted,
            };
            list = list.child(
                div()
                    .id(("deadline", ix))
                    .flex_shrink_0()
                    .p_4()
                    .rounded(r_md())
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(if urgency == DeadlineUrgency::Overdue {
                        tint(palette().red, 0x44)
                    } else if urgency == DeadlineUrgency::DueSoon {
                        tint(palette().yellow, 0x44)
                    } else {
                        tint(palette().foreground, 0x10)
                    })
                    .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                    .flex()
                    .items_center()
                    .gap_4()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_assignment {
                            if let Some(course) =
                                this.courses.iter().find(|c| c.id == course_id).cloned()
                            {
                                this.open_course(course, cx);
                            }
                            this.open_assignment(course_id, item_id, None, cx);
                        } else {
                            this.open_url(&url, cx);
                        }
                    }))
                    .child(pill(
                        item.kind.label(),
                        match item.kind {
                            DeadlineKind::Assignment => palette().accent,
                            DeadlineKind::Quiz => palette().yellow,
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
                                    .text_size(fs(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(item.title),
                            )
                            .child(caption(course_title)),
                    )
                    .child(
                        div()
                            .text_size(fs(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(due_color))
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
        let unread_count = self.new_announcements.len();

        let mut list = div()
            .id("announcements-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1240.))
            .mx_auto()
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
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(fs(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Announcements"),
                            )
                            .child(caption(format!("{} posts", all.len()))),
                    )
                    .when(unread_count > 0, |s| {
                        s.child(
                            div()
                                .id("mark-all-news-read")
                                .px_3()
                                .py(px(5.))
                                .rounded(r_md())
                                .bg(tint(palette().accent, 0x22))
                                .hover(|s| s.bg(tint(palette().accent, 0x34)))
                                .cursor_pointer()
                                .text_size(fs(12.))
                                .text_color(rgb(palette().accent))
                                .child(crate::ui::label_icon("check", format!("Mark {unread_count} new as read")))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    for id in this.new_announcements.drain() {
                                        this.state.seen_announcements.insert(id);
                                    }
                                    this.state.save();
                                    cx.notify();
                                })),
                        )
                    }),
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
            let item_id = item.id;
            let is_new = self.new_announcements.contains(&item_id);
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
                    .rounded(r_md())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(if is_new {
                        rgb(palette().accent)
                    } else {
                        rgb(palette().border)
                    })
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
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(pill(course_title, palette().accent))
                                    .when(is_new, |s| s.child(pill("NEW", palette().green))),
                            )
                            .child(caption(date)),
                    )
                    .child(
                        div()
                            .text_size(fs(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.title),
                    )
                    .when(!preview.is_empty(), |s| {
                        s.child(
                            div()
                                .text_size(fs(12.))
                                .text_color(rgb(palette().muted))
                                .child(preview),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.new_announcements.remove(&item_id) {
                            this.state.seen_announcements.insert(item_id);
                            this.state.save();
                        }
                        this.read_announcement(title.clone(), html.clone(), url.clone(), cx);
                    })),
            );
        }

        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

    /// Cross-course Grades overview with overall average and per-course grade cards.
    pub fn all_grades_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let mut course_blocks: Vec<(Course, Vec<crate::api::GradeValue>, Option<f64>)> = Vec::new();
        let mut all_ratios = Vec::new();

        for course in &self.courses {
            if self.year.is_some() && course.year() != self.year {
                continue;
            }
            let Some(grades) = self.grades_cache.get(&course.id) else {
                continue;
            };
            let filtered: Vec<_> = grades
                .iter()
                .filter(|g| {
                    query.is_empty()
                        || g.grade_object_name.to_lowercase().contains(&query)
                        || course.name.to_lowercase().contains(&query)
                })
                .cloned()
                .collect();
            if filtered.is_empty() {
                continue;
            }
            let ratios: Vec<f64> = filtered.iter().filter_map(|g| g.ratio()).collect();
            let avg = if ratios.is_empty() {
                None
            } else {
                let sum: f64 = ratios.iter().sum();
                all_ratios.extend(ratios.iter().copied());
                Some(sum / ratios.len() as f64)
            };
            course_blocks.push((course.clone(), filtered, avg));
        }

        let overall_avg = if all_ratios.is_empty() {
            None
        } else {
            Some(all_ratios.iter().sum::<f64>() / all_ratios.len() as f64)
        };

        let mut list = div()
            .id("all-grades-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1240.))
            .mx_auto()
            .overflow_y_scroll()
            .p_8()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(fs(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("All Grades"),
                            )
                            .child(caption(format!(
                                "{} graded course{}",
                                course_blocks.len(),
                                if course_blocks.len() == 1 { "" } else { "s" }
                            ))),
                    )
                    .when_some(overall_avg, |s, avg| {
                        let pct = (avg * 100.0).round() as u32;
                        let col = if avg >= 0.7 {
                            palette().green
                        } else if avg >= 0.4 {
                            palette().yellow
                        } else {
                            palette().red
                        };
                        s.child(
                            div()
                                .px_4()
                                .py_2()
                                .rounded(r_md())
                                .bg(tint(col, 0x1e))
                                .border_1()
                                .border_color(tint(col, 0x44))
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(caption("Overall average"))
                                .child(
                                    div()
                                        .text_size(fs(15.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(col))
                                        .child(format!("{pct}%")),
                                ),
                        )
                    }),
            );

        if course_blocks.is_empty() {
            list = list.child(div().p_6().rounded(r_md()).bg(rgb(palette().panel)).child(
                caption(if self.loading {
                    "Loading grades across your courses…"
                } else {
                    "No published grades found yet."
                }),
            ));
        }

        for (c_ix, (course, grades, avg)) in course_blocks.into_iter().enumerate() {
            let open_course = course.clone();
            let avg_badge = avg.map(|a| {
                let pct = (a * 100.0).round() as u32;
                let col = if a >= 0.7 {
                    palette().green
                } else if a >= 0.4 {
                    palette().yellow
                } else {
                    palette().red
                };
                pill(format!("Avg {pct}%"), col)
            });
            let mut card = div()
                .id(("grades-course", c_ix))
                .p_5()
                .rounded(r_lg())
                .bg(rgb(palette().panel))
                .border_1()
                .border_color(rgb(palette().border))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .id(("grades-course-open", c_ix))
                                .flex_1()
                                .min_w_0()
                                .cursor_pointer()
                                .text_size(fs(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .hover(|s| s.text_color(rgb(palette().accent)))
                                .truncate()
                                .child(course.title().to_owned())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_course(open_course.clone(), cx);
                                    this.set_course_tab(CourseTab::Grades, cx);
                                })),
                        )
                        .when_some(avg_badge, |s, b| s.child(b)),
                );
            for (g_ix, g) in grades.iter().enumerate() {
                let ratio = g.ratio();
                let score_col = match ratio {
                    Some(r) if r >= 0.7 => palette().green,
                    Some(r) if r >= 0.4 => palette().yellow,
                    Some(_) => palette().red,
                    None => palette().foreground,
                };
                card = card.child(
                    div()
                        .id(("all-grade-item", c_ix * 1000 + g_ix))
                        .px_3()
                        .py_2()
                        .rounded(r_sm())
                        .bg(rgb(palette().raised))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(fs(13.))
                                .truncate()
                                .child(g.grade_object_name.clone()),
                        )
                        .child(
                            div()
                                .text_size(fs(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(score_col))
                                .child(g.display_score()),
                        ),
                );
            }
            list = list.child(card);
        }

        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }
}
