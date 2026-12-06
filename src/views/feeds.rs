//! Global feeds: Deadlines, Announcements, and All Grades views.
use crate::{
    DeadlineFilter, RustZone,
    api::{
        Deadline, DeadlineKind, DeadlineUrgency, format_iso_short, now_unix_secs, parse_iso_unix,
        strip_html_plain,
    },
    motion,
    theme::palette,
    ui::{
        caption, contrast_text, divider_subtle, font_ui, icon, icon_button, pill, r_md, r_pill,
        r_sm, rgb, scroll_spec, tint,
    },
};
use rune::{Cursor, El, col, el, row, text};

pub(crate) fn format_compact_due(iso: &str) -> String {
    let short = format_iso_short(iso);
    let b = short.as_bytes();
    if b.len() >= 10 && b[4] == b'-' && b[7] == b'-' {
        let month = match &short[5..7] {
            "01" => "Jan",
            "02" => "Feb",
            "03" => "Mar",
            "04" => "Apr",
            "05" => "May",
            "06" => "Jun",
            "07" => "Jul",
            "08" => "Aug",
            "09" => "Sep",
            "10" => "Oct",
            "11" => "Nov",
            "12" => "Dec",
            _ => return short,
        };
        let day = short[8..10].trim_start_matches('0');
        if short.len() >= 16 {
            return format!("{month} {day}, {}", &short[11..16]);
        }
        return format!("{month} {day}");
    }
    short
}

pub(crate) fn format_relative_countdown(due_iso: &str, now: i64) -> Option<String> {
    let due = parse_iso_unix(due_iso)?;
    let diff = due - now;
    if diff <= 0 {
        return None;
    }
    let hours = diff / 3600;
    if hours < 1 {
        let mins = (diff / 60).max(1);
        Some(format!("{mins}m"))
    } else if hours < 48 {
        Some(format!("{hours}h"))
    } else {
        let days = (hours + 12) / 24;
        Some(format!("{days}d"))
    }
}

impl RustZone {
    /// Returns `(submitted, score_label)` using real Brightspace submission status and grades.
    fn deadline_status(&self, course_id: u64, d: &Deadline) -> (Option<bool>, Option<String>) {
        let mut submitted = d.submitted;
        let mut score = d.score.clone();

        if score.is_none()
            && let Some(grades) = self.grades_cache.get(&course_id)
        {
            let needle = d.title.trim().to_lowercase();
            if let Some(g) = grades.iter().find(|g| {
                let gname = g.grade_object_name.trim().to_lowercase();
                (gname == needle || gname.contains(&needle) || needle.contains(&gname))
                    && (g.points_numerator.is_some()
                        || g.displayed_grade
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty() && s.trim() != "-"))
            }) {
                score = Some(g.display_score());
                if submitted.is_none() {
                    submitted = Some(true);
                }
            }
        }
        (submitted, score)
    }

    #[allow(clippy::too_many_arguments)]
    fn deadline_row(
        &self,
        key_prefix: &str,
        ix: usize,
        cid: u64,
        cname: &str,
        d: &Deadline,
        now: i64,
        is_mobile: bool,
    ) -> El {
        let p = palette();
        let (submitted, score) = self.deadline_status(cid, d);
        let is_submitted = submitted == Some(true) || score.is_some();
        let urgency = d.urgency(now);
        let countdown = d
            .due_date
            .as_deref()
            .and_then(|iso| format_relative_countdown(iso, now));

        let status_color = if is_submitted {
            p.green
        } else {
            match urgency {
                DeadlineUrgency::Overdue => {
                    if submitted == Some(false) {
                        p.red
                    } else {
                        p.muted
                    }
                }
                DeadlineUrgency::DueSoon => p.yellow,
                DeadlineUrgency::ThisWeek => p.blue,
                DeadlineUrgency::Later => p.accent,
                DeadlineUrgency::NoDueDate => p.muted,
            }
        };

        let status_el = if let Some(sc) = score {
            let short_sc = sc.split(" (").next().unwrap_or(&sc).to_owned();
            row()
                .px(8.0)
                .py(3.0)
                .items_center()
                .gap(5.0)
                .radius(r_pill())
                .continuous_corners()
                .fill(tint(p.green, 0x24))
                .border(1.0, tint(p.green, 0x48))
                .help(sc)
                .child(icon("award", 12.0, rgb(p.green)))
                .child(
                    text(short_sc)
                        .font(font_ui(11.5, 600.0))
                        .color(rgb(p.green)),
                )
        } else if is_submitted {
            el().size(24.0, 24.0)
                .center()
                .radius(r_pill())
                .fill(tint(p.green, 0x20))
                .help("Submitted")
                .child(icon("upload", 12.5, rgb(p.green)))
        } else {
            match urgency {
                DeadlineUrgency::Overdue => {
                    if submitted == Some(false) {
                        el().size(24.0, 24.0)
                            .center()
                            .radius(r_pill())
                            .fill(tint(p.red, 0x20))
                            .help("Not submitted")
                            .child(icon("close", 12.5, rgb(p.red)))
                    } else {
                        el().size(24.0, 24.0)
                            .center()
                            .help("Past")
                            .child(icon("clock", 13.0, rgb(p.muted)))
                    }
                }
                DeadlineUrgency::DueSoon | DeadlineUrgency::ThisWeek | DeadlineUrgency::Later => {
                    pill(countdown.unwrap_or_else(|| "Soon".into()), status_color)
                }
                DeadlineUrgency::NoDueDate => el(),
            }
        };

        let folder_id = (d.kind == DeadlineKind::Assignment).then_some(d.id);
        let quiz_id = (d.kind == DeadlineKind::Quiz).then_some(d.id);
        let url = d.url.clone();
        let due_str = d.due_date.as_deref().map(format_compact_due);
        let (kind_icon, kind_hint) = match d.kind {
            DeadlineKind::Assignment => ("file_text", "Assignment"),
            DeadlineKind::Quiz => ("clipboard-check", "Quiz"),
        };
        let is_past_done = urgency == DeadlineUrgency::Overdue && is_submitted;

        let row_body = if is_mobile {
            col()
                .key(format!("deadline/{key_prefix}/{cid}/{ix}"))
                .w_full()
                .px(12.0)
                .py(11.0)
                .gap(6.0)
                .radius(r_md())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .hover_fill(rgb(p.raised))
                .hover_border(tint(status_color, 0x66))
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
                        .w_full()
                        .items_start()
                        .justify_between()
                        .gap(10.0)
                        .child(
                            row()
                                .items_start()
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    el().pt(2.0)
                                        .help(kind_hint)
                                        .child(icon(kind_icon, 14.5, rgb(p.muted))),
                                )
                                .child(
                                    text(d.title.as_str())
                                        .font(font_ui(13.5, 600.0))
                                        .color(if is_past_done {
                                            tint(p.foreground, 0xc8)
                                        } else {
                                            rgb(p.foreground)
                                        })
                                        .w_full()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .wrap()
                                        .max_lines(2),
                                ),
                        )
                        .child(status_el),
                )
                .child(
                    row()
                        .w_full()
                        .pl(24.0)
                        .items_center()
                        .justify_between()
                        .gap(8.0)
                        .child(
                            text(cname.to_owned())
                                .font(font_ui(12.0, 400.0))
                                .color(rgb(p.muted))
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .child(if let Some(due) = due_str {
                            row()
                                .items_center()
                                .gap(4.0)
                                .child(icon("clock", 11.5, rgb(p.muted)))
                                .child(caption(due))
                        } else {
                            el()
                        }),
                )
        } else {
            row()
                .key(format!("deadline/{key_prefix}/{cid}/{ix}"))
                .w_full()
                .px(14.0)
                .py(10.0)
                .items_center()
                .justify_between()
                .gap(16.0)
                .radius(r_md())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .hover_fill(rgb(p.raised))
                .hover_border(tint(status_color, 0x66))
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
                            el().help(kind_hint)
                                .child(icon(kind_icon, 14.5, rgb(p.muted))),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(d.title.as_str())
                                        .font(font_ui(13.5, 600.0))
                                        .color(if is_past_done {
                                            tint(p.foreground, 0xc8)
                                        } else {
                                            rgb(p.foreground)
                                        })
                                        .truncate(),
                                )
                                .child(
                                    text(cname.to_owned())
                                        .font(font_ui(12.0, 400.0))
                                        .color(rgb(p.muted))
                                        .truncate(),
                                ),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap(12.0)
                        .child(
                            row()
                                .w(118.0)
                                .items_center()
                                .justify_end()
                                .gap(5.0)
                                .child(if let Some(due) = due_str {
                                    row()
                                        .items_center()
                                        .gap(5.0)
                                        .child(icon("clock", 12.0, rgb(p.muted)))
                                        .child(caption(due))
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            row()
                                .w(76.0)
                                .items_center()
                                .justify_end()
                                .child(status_el),
                        ),
                )
        };

        motion::interactive(row_body)
    }

    pub fn deadlines_view(&self, is_mobile: bool) -> El {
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
        other.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.title.cmp(&b.2.title)));

        let filter_pill = |key: &str, ic: &str, label: &str, target: DeadlineFilter| {
            let active = self.deadline_filter == target;
            let fg = if active {
                contrast_text(p.accent)
            } else {
                rgb(p.muted)
            };
            motion::interactive(
                row()
                    .key(key)
                    .px(10.0)
                    .py(5.0)
                    .items_center()
                    .gap(6.0)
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
                    .child(icon(ic, 12.5, fg))
                    .child(
                        text(label)
                            .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                            .color(fg),
                    ),
            )
        };

        let stats_row = row()
            .items_center()
            .gap(14.0)
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Upcoming")
                    .child(icon("calendar", 12.5, rgb(p.accent)))
                    .child(caption(format!("{}", upcoming.len()))),
            )
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Past")
                    .child(icon("clock", 12.5, rgb(p.muted)))
                    .child(caption(format!("{}", past.len()))),
            )
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Undated / other")
                    .child(icon("layers", 12.5, rgb(p.muted)))
                    .child(caption(format!("{}", other.len()))),
            );

        let title_block = if is_mobile {
            stats_row
        } else {
            col()
                .gap(4.0)
                .child(
                    text("Deadlines")
                        .font(font_ui(22.0, 700.0))
                        .color(rgb(p.foreground)),
                )
                .child(stats_row)
        };

        let filters_row = row()
            .items_center()
            .gap(6.0)
            .child(filter_pill("dl/all", "grid", "All", DeadlineFilter::All))
            .child(filter_pill(
                "dl/assign",
                "file_text",
                if is_mobile { "Tasks" } else { "Assignments" },
                DeadlineFilter::Assignments,
            ))
            .child(filter_pill(
                "dl/quiz",
                "clipboard-check",
                "Quizzes",
                DeadlineFilter::Quizzes,
            ))
            .child(
                icon_button("dl/export", "download", "Export .ics")
                    .on_press(|s: &mut RustZone| s.export_deadlines_ics()),
            );

        let header = if is_mobile {
            col()
                .w_full()
                .gap(10.0)
                .child(title_block)
                .child(filters_row)
        } else {
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(title_block)
                .child(filters_row)
        };

        let mut sections = col().w_full().gap(18.0);

        // 1. Upcoming deadlines
        let mut up_col = col().w_full().gap(6.0);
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
                    .child(icon("calendar", 15.0, rgb(p.muted)))
                    .child(caption("No upcoming deadlines.")),
            );
        } else {
            for (ix, (cid, cname, d)) in upcoming.iter().enumerate() {
                up_col = up_col.child(self.deadline_row("up", ix, *cid, cname, d, now, is_mobile));
            }
        }
        sections = sections.child(up_col);

        // 2. Past deadlines (collapsible)
        if !past.is_empty() {
            let open = self.show_past_deadlines;
            let mut past_sec = col().w_full().gap(6.0).child(motion::interactive(
                row()
                    .key("dl/toggle-past")
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .items_center()
                    .gap(8.0)
                    .radius(r_sm())
                    .hover_fill(tint(p.foreground, 0x0e))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut RustZone| s.show_past_deadlines = !s.show_past_deadlines)
                    .child(
                        icon("chevron", 13.0, rgb(p.muted))
                            .icon_rotation(if open { std::f32::consts::FRAC_PI_2 } else { 0.0 })
                            .motion(motion::SNAPPY),
                    )
                    .child(icon("clock", 13.5, rgb(p.muted)))
                    .child(
                        text(format!("Past ({})", past.len()))
                            .font(font_ui(12.5, 600.0))
                            .color(rgb(p.muted)),
                    ),
            ));
            if open {
                for (ix, (cid, cname, d)) in past.iter().enumerate() {
                    past_sec = past_sec
                        .child(self.deadline_row("past", ix, *cid, cname, d, now, is_mobile));
                }
            }
            sections = sections.child(past_sec);
        }

        // 3. Other / Non-module & No Due Date (collapsible, collapsed by default)
        if !other.is_empty() {
            let open = self.show_other_deadlines;
            let mut other_sec = col().w_full().gap(6.0).child(motion::interactive(
                row()
                    .key("dl/toggle-other")
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .items_center()
                    .gap(8.0)
                    .radius(r_sm())
                    .hover_fill(tint(p.foreground, 0x0e))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut RustZone| s.show_other_deadlines = !s.show_other_deadlines)
                    .child(
                        icon("chevron", 13.0, rgb(p.muted))
                            .icon_rotation(if open { std::f32::consts::FRAC_PI_2 } else { 0.0 })
                            .motion(motion::SNAPPY),
                    )
                    .child(icon("layers", 13.5, rgb(p.muted)))
                    .child(
                        text(format!("Other ({})", other.len()))
                            .font(font_ui(12.5, 600.0))
                            .color(rgb(p.muted)),
                    ),
            ));
            if open {
                for (ix, (cid, cname, d)) in other.iter().enumerate() {
                    other_sec = other_sec
                        .child(self.deadline_row("other", ix, *cid, cname, d, now, is_mobile));
                }
            }
            sections = sections.child(other_sec);
        }

        self.attach_pull_to_refresh(
            col()
                .key("scroll/deadlines")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .px(if is_mobile { 14.0 } else { 32.0 })
                        .py(if is_mobile { 16.0 } else { 24.0 })
                        .gap(if is_mobile { 14.0 } else { 20.0 })
                        .child(header)
                        .child(sections),
                ),
        )
    }

    pub fn announcements_view(&self, is_mobile: bool) -> El {
        let p = palette();
        let q = self.query().trim().to_lowercase();

        let mut items = Vec::new();
        let mut unread_ids = Vec::new();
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
                if self.new_announcements.contains(&n.id) {
                    unread_ids.push(n.id);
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

        let unread_count = unread_ids.len();
        let total_count = items.len();

        let news_stats = row()
            .items_center()
            .gap(14.0)
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Unread")
                    .child(icon(
                        "bell",
                        12.5,
                        rgb(if unread_count > 0 { p.accent } else { p.muted }),
                    ))
                    .child(caption(format!("{unread_count}"))),
            )
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Total announcements")
                    .child(icon("layers", 12.5, rgb(p.muted)))
                    .child(caption(format!("{total_count}"))),
            );

        let header = row()
            .w_full()
            .items_center()
            .justify_between()
            .child(if is_mobile {
                news_stats
            } else {
                col()
                    .gap(4.0)
                    .child(
                        text("News")
                            .font(font_ui(22.0, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(news_stats)
            })
            .child(if unread_count > 0 {
                let ids = unread_ids.clone();
                icon_button("news/mark-all-read", "check", "Mark all as read").on_press(
                    move |s: &mut RustZone| {
                        for id in &ids {
                            s.state.seen_announcements.insert(*id);
                            s.new_announcements.remove(id);
                        }
                        s.state.save();
                        s.push_toast("Marked all announcements as read");
                    },
                )
            } else {
                el()
            });

        let mut list = col().w_full().gap(6.0);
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
                let flat_excerpt = excerpt.split_whitespace().collect::<Vec<_>>().join(" ");
                let snippet: String = flat_excerpt.chars().take(500).collect();
                let date = item
                    .start_date
                    .as_deref()
                    .map(format_compact_due)
                    .unwrap_or_default();
                let title = item.title.clone();
                let html = item.body.html.clone();
                let id = item.id;
                let bar_color = if unread { p.accent } else { p.muted };

                let news_card = if is_mobile {
                    col()
                        .key(format!("news/{cid}/{id}"))
                        .w_full()
                        .px(12.0)
                        .py(11.0)
                        .gap(5.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(
                            1.0,
                            if unread {
                                tint(p.accent, 0x44)
                            } else {
                                divider_subtle()
                            },
                        )
                        .hover_fill(rgb(p.raised))
                        .hover_border(tint(bar_color, 0x66))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| {
                            s.state.seen_announcements.insert(id);
                            s.state.save();
                            s.new_announcements.remove(&id);
                            s.read_announcement(
                                title.clone(),
                                html.clone(),
                                format!("/d2l/home/{cid}"),
                            );
                        })
                        .child(
                            row()
                                .w_full()
                                .items_start()
                                .justify_between()
                                .gap(8.0)
                                .child(
                                    row()
                                        .items_start()
                                        .gap(9.0)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(
                                            el().pt(2.0).child(icon(
                                                "bell",
                                                14.0,
                                                if unread {
                                                    rgb(p.accent)
                                                } else {
                                                    rgb(p.muted)
                                                },
                                            )),
                                        )
                                        .child(
                                            text(item.title.as_str())
                                                .font(font_ui(
                                                    13.5,
                                                    if unread { 600.0 } else { 500.0 },
                                                ))
                                                .color(rgb(p.foreground))
                                                .w_full()
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .wrap()
                                                .max_lines(2),
                                        ),
                                )
                                .child(el().pt(2.0).child(icon("chevron", 13.0, rgb(p.muted)))),
                        )
                        .child(
                            row()
                                .w_full()
                                .pl(23.0)
                                .items_center()
                                .justify_between()
                                .gap(8.0)
                                .child(
                                    row()
                                        .items_center()
                                        .gap(4.0)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(icon("book", 11.0, rgb(p.muted)))
                                        .child(
                                            text(cname)
                                                .font(font_ui(11.5, 400.0))
                                                .color(rgb(p.muted))
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .truncate(),
                                        ),
                                )
                                .child(if !date.is_empty() {
                                    row()
                                        .items_center()
                                        .gap(4.0)
                                        .child(icon("clock", 11.0, rgb(p.muted)))
                                        .child(caption(date))
                                } else {
                                    el()
                                }),
                        )
                        .child(if !snippet.trim().is_empty() {
                            el().w_full().min_w(0.0).pl(23.0).child(
                                text(snippet)
                                    .w_full()
                                    .font(font_ui(12.0, 400.0))
                                    .color(tint(p.muted, 0xcc))
                                    .wrap()
                                    .max_lines(2),
                            )
                        } else {
                            el()
                        })
                } else {
                    row()
                        .key(format!("news/{cid}/{id}"))
                        .w_full()
                        .px(14.0)
                        .py(12.0)
                        .items_center()
                        .justify_between()
                        .gap(16.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(
                            1.0,
                            if unread {
                                tint(p.accent, 0x44)
                            } else {
                                divider_subtle()
                            },
                        )
                        .hover_fill(rgb(p.raised))
                        .hover_border(tint(bar_color, 0x66))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| {
                            s.state.seen_announcements.insert(id);
                            s.state.save();
                            s.new_announcements.remove(&id);
                            s.read_announcement(
                                title.clone(),
                                html.clone(),
                                format!("/d2l/home/{cid}"),
                            );
                        })
                        .child(
                            row()
                                .items_center()
                                .gap(12.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(icon(
                                    "bell",
                                    14.5,
                                    if unread { rgb(p.accent) } else { rgb(p.muted) },
                                ))
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(3.0)
                                        .child(
                                            row()
                                                .w_full()
                                                .items_center()
                                                .gap(10.0)
                                                .child(
                                                    text(item.title.as_str())
                                                        .font(font_ui(
                                                            13.5,
                                                            if unread { 600.0 } else { 500.0 },
                                                        ))
                                                        .color(rgb(p.foreground))
                                                        .grow(1.0)
                                                        .min_w(0.0)
                                                        .truncate(),
                                                )
                                                .child(
                                                    row()
                                                        .items_center()
                                                        .gap(4.0)
                                                        .max_w(220.0)
                                                        .child(icon("book", 11.0, rgb(p.muted)))
                                                        .child(
                                                            text(cname)
                                                                .font(font_ui(12.0, 400.0))
                                                                .color(rgb(p.muted))
                                                                .truncate(),
                                                        ),
                                                ),
                                        )
                                        .child(if !snippet.trim().is_empty() {
                                            text(snippet)
                                                .font(font_ui(12.0, 400.0))
                                                .color(tint(p.muted, 0xcc))
                                                .truncate()
                                        } else {
                                            el()
                                        }),
                                ),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(10.0)
                                .child(
                                    row()
                                        .w(118.0)
                                        .items_center()
                                        .justify_end()
                                        .gap(5.0)
                                        .child(if !date.is_empty() {
                                            row()
                                                .items_center()
                                                .gap(5.0)
                                                .child(icon("clock", 12.0, rgb(p.muted)))
                                                .child(caption(date))
                                        } else {
                                            el()
                                        }),
                                )
                                .child(icon("chevron", 13.0, rgb(p.muted))),
                        )
                };

                list = list.child(motion::interactive(news_card));
            }
        }

        self.attach_pull_to_refresh(
            col()
                .key("scroll/announcements")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .px(if is_mobile { 14.0 } else { 32.0 })
                        .py(if is_mobile { 16.0 } else { 24.0 })
                        .gap(if is_mobile { 14.0 } else { 20.0 })
                        .child(header)
                        .child(list),
                ),
        )
    }

    pub fn all_grades_view(&self, is_mobile: bool) -> El {
        let p = palette();
        let q = self.query().trim().to_lowercase();
        let mut sections = col().w_full().gap(20.0);
        let mut module_count = 0usize;
        let mut graded_count = 0usize;
        let mut avg_sum = 0.0f64;

        for course in &self.courses {
            let Some(grades) = self.grades_cache.get(&course.id) else {
                continue;
            };
            let filtered: Vec<_> = grades
                .iter()
                .filter(|g| {
                    q.is_empty()
                        || g.grade_object_name.to_lowercase().contains(&q)
                        || course.title().to_lowercase().contains(&q)
                })
                .collect();
            if filtered.is_empty() {
                continue;
            }
            module_count += 1;

            let mut mod_sum = 0.0f64;
            let mut mod_cnt = 0usize;
            for g in &filtered {
                if let Some(r) = g.ratio() {
                    mod_sum += r * 100.0;
                    mod_cnt += 1;
                    avg_sum += r * 100.0;
                    graded_count += 1;
                }
            }
            let mod_avg = (mod_cnt > 0).then_some(mod_sum / mod_cnt as f64);

            let mut rows = col().w_full().gap(6.0);
            for (ix, g) in filtered.iter().enumerate() {
                let score = g.display_score();
                let ratio = g.ratio();
                let color = match ratio {
                    Some(r) if r >= 0.7 => p.green,
                    Some(r) if r >= 0.6 => p.blue,
                    Some(r) if r >= 0.5 => p.yellow,
                    Some(_) => p.red,
                    None => p.muted,
                };
                let comment = g
                    .comments
                    .as_ref()
                    .map(|c| {
                        let t = c.text.trim();
                        if !t.is_empty() {
                            t.to_owned()
                        } else {
                            strip_html_plain(&c.html)
                        }
                    })
                    .filter(|s| !s.is_empty());

                // Match against course deadlines so clicking opens the assignment feedback
                let matched_fid = self.deadlines_cache.get(&course.id).and_then(|dls| {
                    let needle = g.grade_object_name.trim().to_lowercase();
                    dls.iter()
                        .find(|d| {
                            d.kind == DeadlineKind::Assignment && {
                                let t = d.title.trim().to_lowercase();
                                t == needle || t.contains(&needle) || needle.contains(&t)
                            }
                        })
                        .map(|d| d.id)
                });
                let cid = course.id;

                let score_badge = if ratio.is_some() {
                    row()
                        .px(8.0)
                        .py(3.0)
                        .items_center()
                        .gap(5.0)
                        .radius(r_pill())
                        .continuous_corners()
                        .fill(tint(color, 0x22))
                        .border(1.0, tint(color, 0x44))
                        .child(icon("award", 11.5, rgb(color)))
                        .child(
                            text(score)
                                .font(font_ui(11.5, 600.0))
                                .color(rgb(color)),
                        )
                } else {
                    caption(score)
                };

                let row_el = if is_mobile {
                    let mut card = col()
                        .key(format!("grade/{}/{ix}", course.id))
                        .w_full()
                        .px(12.0)
                        .py(10.0)
                        .gap(8.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .hover_fill(rgb(p.raised))
                        .hover_border(tint(color, 0x55))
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
                                        .child(
                                            text(g.grade_object_name.as_str())
                                                .font(font_ui(13.0, 500.0))
                                                .color(rgb(p.foreground))
                                                .w_full()
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .wrap()
                                                .max_lines(2),
                                        )
                                        .child(if let Some(cmt) = comment {
                                            el().help(cmt)
                                                .child(icon("file_text", 13.0, rgb(p.accent)))
                                        } else {
                                            el()
                                        }),
                                )
                                .child(score_badge),
                        );
                    if let Some(r) = ratio {
                        card = card.child(
                            el().w_full()
                                .h(4.0)
                                .radius(2.0)
                                .fill(tint(p.foreground, 0x14))
                                .child(
                                    el().h(4.0)
                                        .w_frac((r as f32).clamp(0.0, 1.0))
                                        .radius(2.0)
                                        .fill(rgb(color)),
                                ),
                        );
                    }
                    card
                } else {
                    row()
                        .key(format!("grade/{}/{ix}", course.id))
                        .w_full()
                        .px(14.0)
                        .py(10.0)
                        .items_center()
                        .justify_between()
                        .gap(16.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .hover_fill(rgb(p.raised))
                        .hover_border(tint(color, 0x55))
                        .child(
                            row()
                                .items_center()
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(g.grade_object_name.as_str())
                                        .font(font_ui(13.0, 500.0))
                                        .color(rgb(p.foreground))
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(if let Some(cmt) = comment {
                                    el().help(cmt)
                                        .child(icon("file_text", 13.0, rgb(p.accent)))
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(14.0)
                                .child(if let Some(r) = ratio {
                                    el().w(96.0)
                                        .h(4.0)
                                        .radius(2.0)
                                        .fill(tint(p.foreground, 0x14))
                                        .child(
                                            el().h(4.0)
                                                .w_frac((r as f32).clamp(0.0, 1.0))
                                                .radius(2.0)
                                                .fill(rgb(color)),
                                        )
                                } else {
                                    el().w(96.0)
                                })
                                .child(
                                    row()
                                        .w(96.0)
                                        .items_center()
                                        .justify_end()
                                        .child(score_badge),
                                ),
                        )
                };

                rows = rows.child(if let Some(fid) = matched_fid {
                    motion::interactive(
                        row_el
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut RustZone| s.open_assignment(cid, fid, None)),
                    )
                } else {
                    row_el
                });
            }

            let c_open = course.clone();
            let mod_header = motion::interactive(
                row()
                    .key(format!("grades-mod/{}", course.id))
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .radius(r_sm())
                    .hover_fill(tint(p.foreground, 0x0e))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| {
                        s.open_course(c_open.clone());
                        s.set_course_tab(crate::CourseTab::Grades);
                    })
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(icon("book", 14.5, rgb(p.accent)))
                            .child(if is_mobile {
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(1.0)
                                    .child(
                                        text(course.title())
                                            .font(font_ui(14.0, 600.0))
                                            .color(rgb(p.foreground))
                                            .truncate(),
                                    )
                                    .child(
                                        text(course.label())
                                            .font(font_ui(11.0, 400.0))
                                            .color(rgb(p.muted))
                                            .truncate(),
                                    )
                            } else {
                                row()
                                    .items_center()
                                    .gap(8.0)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(
                                        text(course.title())
                                            .font(font_ui(14.5, 600.0))
                                            .color(rgb(p.foreground))
                                            .truncate(),
                                    )
                                    .child(
                                        text(course.label())
                                            .font(font_ui(12.0, 400.0))
                                            .color(rgb(p.muted))
                                            .truncate(),
                                    )
                            }),
                    )
                    .child(if let Some(avg) = mod_avg {
                        let ac = if avg >= 70.0 {
                            p.green
                        } else if avg >= 60.0 {
                            p.blue
                        } else if avg >= 50.0 {
                            p.yellow
                        } else {
                            p.red
                        };
                        row()
                            .px(8.0)
                            .py(3.0)
                            .items_center()
                            .gap(5.0)
                            .radius(r_pill())
                            .fill(tint(ac, 0x22))
                            .help("Module average")
                            .child(icon("award", 12.0, rgb(ac)))
                            .child(
                                text(format!("{avg:.0}%"))
                                    .font(font_ui(12.0, 700.0))
                                    .color(rgb(ac)),
                            )
                    } else {
                        el()
                    }),
            );

            sections = sections.child(col().w_full().gap(8.0).child(mod_header).child(rows));
        }

        if module_count == 0 {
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

        let grades_stats = row()
            .items_center()
            .gap(14.0)
            .child(if graded_count > 0 {
                let overall = avg_sum / graded_count as f64;
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Overall average")
                    .child(icon("award", 12.5, rgb(p.green)))
                    .child(caption(format!("{overall:.0}%")))
            } else {
                el()
            })
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Courses with grades")
                    .child(icon("book", 12.5, rgb(p.muted)))
                    .child(caption(format!("{module_count}"))),
            )
            .child(
                row()
                    .items_center()
                    .gap(5.0)
                    .help("Graded items")
                    .child(icon("check", 12.5, rgb(p.muted)))
                    .child(caption(format!("{graded_count}"))),
            );

        let header = if is_mobile {
            grades_stats
        } else {
            col()
                .gap(4.0)
                .child(
                    text("Grades")
                        .font(font_ui(22.0, 700.0))
                        .color(rgb(p.foreground)),
                )
                .child(grades_stats)
        };

        self.attach_pull_to_refresh(
            col()
                .key("scroll/grades")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .px(if is_mobile { 14.0 } else { 32.0 })
                        .py(if is_mobile { 16.0 } else { 24.0 })
                        .gap(if is_mobile { 14.0 } else { 20.0 })
                        .child(header)
                        .child(sections),
                ),
        )
    }
}
