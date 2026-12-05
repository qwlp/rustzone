//! Global feeds: Deadlines, Announcements, and All Grades views.
use crate::{
    DeadlineFilter, RustZone,
    api::{Deadline, DeadlineKind, DeadlineUrgency, format_iso_short, now_unix_secs, strip_html_plain},
    motion,
    theme::palette,
    ui::{
        button_icon, caption, contrast_text, divider_subtle, font_ui, icon, pill, r_md, r_pill,
        r_sm, rgb, scroll_spec, tint,
    },
};
use rune::{Cursor, El, col, el, row, text};

impl RustZone {
    fn is_deadline_done(&self, course_id: u64, d: &Deadline) -> bool {
        if let Some(grades) = self.grades_cache.get(&course_id) {
            let needle = d.title.trim().to_lowercase();
            if grades.iter().any(|g| {
                let gname = g.grade_object_name.trim().to_lowercase();
                (gname == needle || gname.contains(&needle) || needle.contains(&gname))
                    && (g.points_numerator.is_some()
                        || g.displayed_grade
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty() && s.trim() != "-"))
            }) {
                return true;
            }
        }
        if d.kind == DeadlineKind::Assignment
            && let Some(toc) = self.content_cache.get(&course_id)
        {
            fn find_done(
                modules: &[crate::api::Module],
                folder_id: u64,
                completed: &std::collections::HashSet<u64>,
            ) -> bool {
                for m in modules {
                    for t in &m.topics {
                        if t.dropbox_folder_id() == Some(folder_id)
                            && (t.is_completed() || completed.contains(&t.topic_id))
                        {
                            return true;
                        }
                    }
                    if find_done(&m.modules, folder_id, completed) {
                        return true;
                    }
                }
                false
            }
            if find_done(&toc.modules, d.id, &self.state.completed_topics) {
                return true;
            }
        }
        false
    }

    fn deadline_row(
        &self,
        key_prefix: &str,
        ix: usize,
        cid: u64,
        cname: &str,
        d: &Deadline,
        now: i64,
    ) -> El {
        let p = palette();
        let done = self.is_deadline_done(cid, d);
        let urgency = d.urgency(now);
        let (badge_label, urg_color) = if done {
            ("Done", p.green)
        } else {
            match urgency {
                DeadlineUrgency::Overdue => ("Past", p.muted),
                DeadlineUrgency::DueSoon => ("Due within 48h", p.yellow),
                DeadlineUrgency::ThisWeek => ("This week", p.blue),
                DeadlineUrgency::Later => ("Upcoming", p.accent),
                DeadlineUrgency::NoDueDate => ("No due date", p.muted),
            }
        };
        let folder_id = (d.kind == DeadlineKind::Assignment).then_some(d.id);
        let quiz_id = (d.kind == DeadlineKind::Quiz).then_some(d.id);
        let url = d.url.clone();
        let due_str = d
            .due_date
            .as_deref()
            .map(format_iso_short)
            .unwrap_or_else(|| "No due date".into());

        motion::interactive(
            row()
                .key(format!("deadline/{key_prefix}/{cid}/{ix}"))
                .w_full()
                .px(16.0)
                .py(12.0)
                .items_center()
                .justify_between()
                .gap(14.0)
                .radius(r_md())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .hover_fill(rgb(p.raised))
                .hover_border(tint(urg_color, 0x66))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut RustZone| {
                    if let Some(fid) = folder_id {
                        s.open_assignment(cid, fid, None);
                    } else if let Some(qid) = quiz_id {
                        s.open_quiz(cid, qid);
                    } else if !url.is_empty() {
                        s.open_url(&url);
                    }
                })
                .child(
                    row()
                        .items_center()
                        .gap(12.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            el().size(32.0, 32.0)
                                .radius(r_sm())
                                .continuous_corners()
                                .fill(tint(urg_color, 0x22))
                                .center()
                                .child(icon(
                                    if done { "check" } else { "clipboard-check" },
                                    15.0,
                                    rgb(urg_color),
                                )),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(d.title.as_str())
                                        .font(font_ui(13.5, 600.0))
                                        .color(rgb(p.foreground))
                                        .truncate(),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(12.0)
                                        .child(
                                            row()
                                                .items_center()
                                                .gap(5.0)
                                                .child(icon("book", 12.0, rgb(p.muted)))
                                                .child(caption(cname.to_owned())),
                                        )
                                        .child(
                                            row()
                                                .items_center()
                                                .gap(5.0)
                                                .child(icon("clock", 12.0, rgb(p.muted)))
                                                .child(caption(due_str)),
                                        ),
                                ),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(pill(d.kind.label(), p.accent))
                        .child(pill(badge_label, urg_color)),
                ),
        )
    }

    pub fn deadlines_view(&self) -> El {
        let p = palette();
        let now = now_unix_secs();
        let q = self.query().trim().to_lowercase();

        let mut upcoming: Vec<(u64, String, Deadline)> = Vec::new();
        let mut past: Vec<(u64, String, Deadline)> = Vec::new();
        let mut other: Vec<(u64, String, Deadline)> = Vec::new();

        for (cid, list) in &self.deadlines_cache {
            let course = self.courses.iter().find(|c| c.id == *cid);
            let cname = course
                .map(|c| c.title().to_owned())
                .unwrap_or_else(|| format!("Course {cid}"));
            let is_academic_module = course.is_some_and(|c| c.year().is_some());

            for d in list {
                let kind_ok = match self.deadline_filter {
                    DeadlineFilter::All => true,
                    DeadlineFilter::Assignments => d.kind == DeadlineKind::Assignment,
                    DeadlineFilter::Quizzes => d.kind == DeadlineKind::Quiz,
                };
                if !kind_ok {
                    continue;
                }
                if !q.is_empty()
                    && !d.title.to_lowercase().contains(&q)
                    && !cname.to_lowercase().contains(&q)
                {
                    continue;
                }
                let urgency = d.urgency(now);
                if !is_academic_module || urgency == DeadlineUrgency::NoDueDate {
                    other.push((*cid, cname.clone(), d.clone()));
                } else if urgency == DeadlineUrgency::Overdue {
                    past.push((*cid, cname.clone(), d.clone()));
                } else {
                    upcoming.push((*cid, cname.clone(), d.clone()));
                }
            }
        }

        // Soonest due first for upcoming; most recently passed first for past; alphabetical for other.
        upcoming.sort_by(|a, b| a.2.due_date.cmp(&b.2.due_date));
        past.sort_by(|a, b| b.2.due_date.cmp(&a.2.due_date));
        other.sort_by(|a, b| {
            a.1.cmp(&b.1).then_with(|| a.2.title.cmp(&b.2.title))
        });

        let filter_pill = |key: &str, label: &str, target: DeadlineFilter| {
            let active = self.deadline_filter == target;
            motion::interactive(
                el().key(key)
                    .px(11.0)
                    .py(5.0)
                    .radius(r_pill())
                    .continuous_corners()
                    .fill(if active { rgb(p.accent) } else { rgb(p.panel) })
                    .border(
                        1.0,
                        if active {
                            rgb(p.accent)
                        } else {
                            tint(p.foreground, 0x16)
                        },
                    )
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.deadline_filter = target)
                    .child(
                        text(label)
                            .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                            .color(if active {
                                contrast_text(p.accent)
                            } else {
                                rgb(p.muted)
                            }),
                    ),
            )
        };

        let header = row()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                col()
                    .gap(3.0)
                    .child(
                        text("Deadlines")
                            .font(font_ui(22.0, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(
                        row()
                            .items_center()
                            .gap(14.0)
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("calendar", 12.5, rgb(p.accent)))
                                    .child(caption(format!("{}", upcoming.len()))),
                            )
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("clock", 12.5, rgb(p.muted)))
                                    .child(caption(format!("{}", past.len()))),
                            )
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("layers", 12.5, rgb(p.muted)))
                                    .child(caption(format!("{}", other.len()))),
                            ),
                    ),
            )
            .child(
                row()
                    .items_center()
                    .gap(8.0)
                    .child(filter_pill("dl/all", "All", DeadlineFilter::All))
                    .child(filter_pill(
                        "dl/assign",
                        "Assignments",
                        DeadlineFilter::Assignments,
                    ))
                    .child(filter_pill("dl/quiz", "Quizzes", DeadlineFilter::Quizzes))
                    .child(
                        button_icon("dl/export", "download", "Export .ics")
                            .on_press(|s: &mut RustZone| s.export_deadlines_ics()),
                    ),
            );

        let mut sections = col().w_full().gap(20.0);

        // 1. Upcoming deadlines
        let mut up_col = col().w_full().gap(8.0);
        if upcoming.is_empty() {
            up_col = up_col.child(
                row()
                    .w_full()
                    .px(16.0)
                    .py(18.0)
                    .items_center()
                    .gap(10.0)
                    .radius(r_md())
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .child(icon("check", 16.0, rgb(p.green)))
                    .child(caption("No upcoming deadlines for your active modules.")),
            );
        } else {
            for (ix, (cid, cname, d)) in upcoming.iter().enumerate() {
                up_col = up_col.child(self.deadline_row("up", ix, *cid, cname, d, now));
            }
        }
        sections = sections.child(up_col);

        // 2. Past deadlines (collapsible)
        if !past.is_empty() {
            let open = self.show_past_deadlines;
            let mut past_sec = col().w_full().gap(8.0).child(motion::interactive(
                row()
                    .key("dl/toggle-past")
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .items_center()
                    .justify_between()
                    .radius(r_sm())
                    .hover_fill(tint(p.foreground, 0x0e))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut RustZone| s.show_past_deadlines = !s.show_past_deadlines)
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .child(icon("clock", 14.0, rgb(p.muted)))
                            .child(
                                text(format!("Past deadlines ({})", past.len()))
                                    .font(font_ui(13.0, 600.0))
                                    .color(rgb(p.muted)),
                            ),
                    )
                    .child(caption(if open { "Hide" } else { "Show" })),
            ));
            if open {
                for (ix, (cid, cname, d)) in past.iter().enumerate() {
                    past_sec = past_sec.child(self.deadline_row("past", ix, *cid, cname, d, now));
                }
            }
            sections = sections.child(past_sec);
        }

        // 3. Other / Non-module & No Due Date (collapsible, collapsed by default)
        if !other.is_empty() {
            let open = self.show_other_deadlines;
            let mut other_sec = col().w_full().gap(8.0).child(motion::interactive(
                row()
                    .key("dl/toggle-other")
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .items_center()
                    .justify_between()
                    .radius(r_sm())
                    .hover_fill(tint(p.foreground, 0x0e))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut RustZone| s.show_other_deadlines = !s.show_other_deadlines)
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .child(icon("layers", 14.0, rgb(p.muted)))
                            .child(
                                text(format!("Other courses & no due date ({})", other.len()))
                                    .font(font_ui(13.0, 600.0))
                                    .color(rgb(p.muted)),
                            ),
                    )
                    .child(caption(if open { "Hide" } else { "Show" })),
            ));
            if open {
                for (ix, (cid, cname, d)) in other.iter().enumerate() {
                    other_sec =
                        other_sec.child(self.deadline_row("other", ix, *cid, cname, d, now));
                }
            }
            sections = sections.child(other_sec);
        }

        col()
            .key("scroll/deadlines")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(scroll_spec())
            .child(
                col()
                    .w_full()
                    .px(28.0)
                    .py(24.0)
                    .gap(20.0)
                    .child(header)
                    .child(sections),
            )
    }

    pub fn announcements_view(&self) -> El {
        let p = palette();
        let q = self.query().trim().to_lowercase();

        let mut items = Vec::new();
        for (cid, news) in &self.news_cache {
            let cname = self
                .courses
                .iter()
                .find(|c| c.id == *cid)
                .map(|c| c.title().to_owned())
                .unwrap_or_else(|| format!("Course {cid}"));
            for n in news {
                if n.is_hidden {
                    continue;
                }
                if !q.is_empty()
                    && !n.title.to_lowercase().contains(&q)
                    && !cname.to_lowercase().contains(&q)
                {
                    continue;
                }
                items.push((*cid, cname.clone(), n.clone()));
            }
        }
        items.sort_by(|a, b| b.2.start_date.cmp(&a.2.start_date));

        let mut list = col().w_full().gap(10.0);
        if items.is_empty() {
            list = list.child(
                col()
                    .w_full()
                    .py(56.0)
                    .center()
                    .gap(8.0)
                    .child(icon("bell", 28.0, rgb(p.muted)))
                    .child(caption("No announcements yet.")),
            );
        } else {
            for (cid, cname, item) in items {
                let unread = self.new_announcements.contains(&item.id);
                let excerpt = strip_html_plain(&item.body.html);
                let snippet: String = excerpt.chars().take(180).collect();
                let date = item
                    .start_date
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_default();
                let title = item.title.clone();
                let html = item.body.html.clone();
                let id = item.id;

                list = list.child(motion::interactive(
                    col()
                        .key(format!("news/{cid}/{id}"))
                        .w_full()
                        .px(16.0)
                        .py(14.0)
                        .gap(6.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(
                            1.0,
                            if unread {
                                tint(p.accent, 0x55)
                            } else {
                                divider_subtle()
                            },
                        )
                        .hover_fill(rgb(p.raised))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| {
                            s.state.seen_announcements.insert(id);
                            s.state.save();
                            s.new_announcements.remove(&id);
                            s.read_announcement(title.clone(), html.clone(), format!("/d2l/home/{cid}"));
                        })
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(10.0)
                                .child(
                                    row()
                                        .items_center()
                                        .gap(8.0)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(if unread {
                                            el().size(7.0, 7.0).radius(4.0).fill(rgb(p.accent))
                                        } else {
                                            el()
                                        })
                                        .child(
                                            text(item.title.as_str())
                                                .font(font_ui(14.0, 600.0))
                                                .color(rgb(p.foreground))
                                                .truncate(),
                                        ),
                                )
                                .child(caption(date)),
                        )
                        .child(caption(cname))
                        .child(
                            text(snippet)
                                .font(font_ui(12.5, 400.0))
                                .color(rgb(p.muted))
                                .max_lines(2),
                        ),
                ));
            }
        }

        col()
            .key("scroll/announcements")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(scroll_spec())
            .child(
                col()
                    .w_full()
                    .px(28.0)
                    .py(24.0)
                    .gap(20.0)
                    .child(
                        col()
                            .gap(3.0)
                            .child(
                                text("Announcements")
                                    .font(font_ui(22.0, 700.0))
                                    .color(rgb(p.foreground)),
                            )
                            .child(caption("Latest updates from your modules")),
                    )
                    .child(list),
            )
    }

    pub fn all_grades_view(&self) -> El {
        let p = palette();
        let mut sections = col().w_full().gap(18.0);
        let mut any = false;

        for course in &self.courses {
            let Some(grades) = self.grades_cache.get(&course.id) else {
                continue;
            };
            if grades.is_empty() {
                continue;
            }
            any = true;
            let mut rows = col().w_full().gap(6.0);
            for (ix, g) in grades.iter().enumerate() {
                let score = g.display_score();
                let color = match g.ratio() {
                    Some(r) if r >= 0.7 => p.green,
                    Some(r) if r >= 0.4 => p.yellow,
                    Some(_) => p.red,
                    None => p.muted,
                };
                rows = rows.child(
                    row()
                        .key(format!("grade/{}/{ix}", course.id))
                        .w_full()
                        .px(14.0)
                        .py(10.0)
                        .items_center()
                        .justify_between()
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(
                            text(g.grade_object_name.as_str())
                                .font(font_ui(13.0, 500.0))
                                .color(rgb(p.foreground))
                                .truncate(),
                        )
                        .child(pill(score, color)),
                );
            }
            sections = sections.child(
                col()
                    .w_full()
                    .gap(8.0)
                    .child(
                        text(course.title())
                            .font(font_ui(15.0, 600.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(rows),
            );
        }

        if !any {
            sections = sections.child(
                col()
                    .w_full()
                    .py(56.0)
                    .center()
                    .gap(8.0)
                    .child(icon("award", 28.0, rgb(p.muted)))
                    .child(caption("No grades loaded yet.")),
            );
        }

        col()
            .key("scroll/grades")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(scroll_spec())
            .child(
                col()
                    .w_full()
                    .px(28.0)
                    .py(24.0)
                    .gap(20.0)
                    .child(
                        col()
                            .gap(3.0)
                            .child(
                                text("Grades")
                                    .font(font_ui(22.0, 700.0))
                                    .color(rgb(p.foreground)),
                            )
                            .child(caption("Marks and feedback across all enrolled courses")),
                    )
                    .child(sections),
            )
    }
}
