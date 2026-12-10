//! Global feeds: Deadlines, Announcements, and All Grades views.
use crate::{
    DeadlineFilter, RustZone,
    api::{
        Deadline, DeadlineKind, DeadlineUrgency, format_iso_short, now_unix_secs, parse_iso_unix,
        strip_html_plain, today_local_ymd,
    },
    motion,
    theme::palette,
    ui::{
        caption, contrast_text, divider_subtle, font_mono, font_ui, icon, icon_button, pill, r_lg,
        r_md, r_pill, r_sm, rgb, scroll_spec, tint,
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

fn format_day_group_header(iso: &str, today: (i32, u32, u32)) -> (String, bool) {
    let short = format_iso_short(iso);
    let compact = format_compact_due(iso);
    let date_only = compact.split(',').next().unwrap_or(&compact).trim();
    let b = short.as_bytes();
    if b.len() >= 10 && b[4] == b'-' && b[7] == b'-' {
        let y = short[0..4].parse::<i32>().unwrap_or(0);
        let m = short[5..7].parse::<u32>().unwrap_or(0);
        let d = short[8..10].parse::<u32>().unwrap_or(0);
        if (y, m, d) == today {
            return (format!("TODAY, {}", date_only.to_uppercase()), true);
        }
        // Simple next-day check (handles normal days and month rollovers approximately via unix secs)
        if let (Some(due_ts), Some(now_ts)) = (parse_iso_unix(iso), Some(now_unix_secs())) {
            let diff_days = (due_ts - now_ts) / 86_400;
            if diff_days == 0 && (y, m, d) != today {
                return (format!("TOMORROW, {}", date_only.to_uppercase()), false);
            }
            if diff_days == 1 {
                return (format!("TOMORROW, {}", date_only.to_uppercase()), false);
            }
        }
        return (date_only.to_uppercase(), false);
    }
    (date_only.to_uppercase(), false)
}

fn format_month_group_header(iso: &str) -> String {
    let short = format_iso_short(iso);
    let b = short.as_bytes();
    if b.len() >= 7 && b[4] == b'-' {
        let month = match &short[5..7] {
            "01" => "JANUARY",
            "02" => "FEBRUARY",
            "03" => "MARCH",
            "04" => "APRIL",
            "05" => "MAY",
            "06" => "JUNE",
            "07" => "JULY",
            "08" => "AUGUST",
            "09" => "SEPTEMBER",
            "10" => "OCTOBER",
            "11" => "NOVEMBER",
            "12" => "DECEMBER",
            _ => "RECENT",
        };
        return month.to_owned();
    }
    "RECENT".to_owned()
}

type DeadlineDayGroup<'a> = (String, bool, Vec<(usize, u64, &'a str, &'a Deadline)>);
type NewsMonthGroup<'a> = (String, Vec<(u64, String, &'a crate::api::NewsItem)>);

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
                        .key(format!("deadline/{key_prefix}/{cid}/{ix}/score"))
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
            let mut item_row = row()
                .key(format!("deadline/{key_prefix}/{cid}/{ix}"))
                .w_full()
                .px(14.0)
                .py(12.0)
                .items_center()
                .justify_between()
                .gap(12.0)
                .hover_fill(rgb(p.raised))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut RustZone| {
                    if let Some(fid) = folder_id {
                        s.open_assignment(cid, fid, None);
                    } else if let Some(qid) = quiz_id {
                        s.open_quiz(cid, qid);
                    } else if !url.is_empty() {
                        s.open_url(&url);
                    }
                });
            if ix > 0 {
                item_row = item_row.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
            }
            let subtitle_el = if key_prefix.starts_with("up") || due_str.is_none() {
                text(cname.to_owned())
                    .font(font_ui(11.5, 400.0))
                    .color(rgb(p.muted))
                    .truncate()
            } else {
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(8.0)
                    .child(
                        text(cname.to_owned())
                            .font(font_ui(11.5, 400.0))
                            .color(rgb(p.muted))
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(
                        text(due_str.unwrap_or_default())
                            .font(font_ui(11.0, 500.0))
                            .color(rgb(p.muted))
                            .shrink_by(0.0),
                    )
            };
            item_row
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            text(d.title.as_str())
                                .font(font_ui(13.5, 600.0))
                                .color(if is_past_done {
                                    tint(p.foreground, 0xc8)
                                } else {
                                    rgb(p.foreground)
                                })
                                .w_full()
                                .wrap()
                                .max_lines(2),
                        )
                        .child(subtitle_el),
                )
                .child(status_el.shrink_by(0.0))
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
                        .shrink_by(0.0)
                        .items_center()
                        .gap(12.0)
                        .child(
                            row()
                                .key(format!("deadline/{key_prefix}/{cid}/{ix}/due"))
                                .min_w(118.0)
                                .shrink_by(0.0)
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
                                .key(format!("deadline/{key_prefix}/{cid}/{ix}/status"))
                                .min_w(76.0)
                                .shrink_by(0.0)
                                .items_center()
                                .justify_end()
                                .child(status_el.shrink_by(0.0)),
                        ),
                )
        };

        motion::interactive(row_body)
    }

    pub fn deadlines_view(&self, is_mobile: bool, viewport_w: f32) -> El {
        let p = palette();
        let now = now_unix_secs();
        let q = self.query().trim().to_lowercase();

        let mut upcoming: Vec<(u64, String, &Deadline)> = Vec::new();
        let mut past: Vec<(u64, String, &Deadline)> = Vec::new();
        let mut other: Vec<(u64, String, &Deadline)> = Vec::new();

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
                    other.push((*cid, cname.clone(), d));
                } else if urgency == DeadlineUrgency::Overdue {
                    past.push((*cid, cname.clone(), d));
                } else {
                    upcoming.push((*cid, cname.clone(), d));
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
            let mut pill_row = row()
                .key(key)
                .px(if is_mobile { 12.0 } else { 10.0 })
                .py(5.5)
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
                .on_press(move |s: &mut RustZone| s.deadline_filter = target);
            if !is_mobile {
                pill_row = pill_row.child(icon(ic, 12.5, fg));
            }
            motion::interactive(
                pill_row.child(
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
            let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
                + (((p.background >> 8) & 0xff) as f32 * 0.587)
                + ((p.background & 0xff) as f32 * 0.114);
            let is_light = bg_luma > 128.0;
            let glass_fill = if is_light {
                tint(p.panel, 0xCC)
            } else {
                tint(p.panel, 0xB8)
            };
            let glass_rim = if is_light {
                tint(0xffffff, 0x90)
            } else {
                tint(0xffffff, 0x24)
            };
            let glass_shadow = if is_light {
                tint(0x000000, 0x1A)
            } else {
                tint(0x000000, 0x3C)
            };

            let seg_pad = 3.5;
            let seg_h = 36.0;
            let seg_item_w = ((viewport_w - 28.0 - if viewport_w < 280.0 { 0.0 } else { 44.0 } - seg_pad * 2.0) / 3.0).clamp(1.0, 72.0);
            let seg_w = seg_item_w * 3.0 + seg_pad * 2.0;
            let seg_pill_h = seg_h - seg_pad * 2.0;
            let active_ix = match self.deadline_filter {
                DeadlineFilter::All => 0,
                DeadlineFilter::Assignments => 1,
                DeadlineFilter::Quizzes => 2,
            };
            let pill_x = seg_pad + active_ix as f32 * seg_item_w;
            let seg_btn = |key: &str, label: &str, target: DeadlineFilter| {
                let active = self.deadline_filter == target;
                el().key(key)
                    .w(seg_item_w)
                    .h(seg_pill_h)
                    .center()
                    .radius(seg_pill_h * 0.5)
                    .continuous_corners()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.deadline_filter = target)
                    .child(
                        text(label).max_w((seg_item_w - 8.0).max(1.0)).truncate()
                            .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                            .color(if active { rgb(p.accent) } else { rgb(p.muted) }),
                    )
            };

            let segmented = el()
                .key("dl/segmented-glass")
                .size(seg_w, seg_h)
                .radius(seg_h * 0.5)
                .continuous_corners()
                .fill(glass_fill)
                .border(1.0, glass_rim)
                .shadow(4.0, 14.0, glass_shadow)
                .clip_rounded(seg_h * 0.5)
                .child(
                    el().key("dl/filter-pill")
                        .absolute(pill_x, seg_pad)
                        .size(seg_item_w, seg_pill_h)
                        .radius(seg_pill_h * 0.5)
                        .continuous_corners()
                        .fill(tint(p.accent, 0x24))
                        .border(1.0, tint(p.accent, 0x52))
                        .motion(rune::Spring::new(0.32, 0.16)),
                )
                .child(
                    row()
                        .w_full()
                        .h_full()
                        .px(seg_pad)
                        .items_center()
                        .child(seg_btn("dl/all", "All", DeadlineFilter::All))
                        .child(seg_btn("dl/assign", "Tasks", DeadlineFilter::Assignments))
                        .child(seg_btn("dl/quiz", "Quizzes", DeadlineFilter::Quizzes)),
                );

            let export_glass = motion::interactive(
                el().key("dl/export")
                    .size(36.0, 36.0)
                    .center()
                    .radius(18.0)
                    .continuous_corners()
                    .fill(glass_fill)
                    .border(1.0, glass_rim)
                    .shadow(4.0, 14.0, glass_shadow)
                    .cursor(Cursor::Pointer)
                    .help("Export .ics")
                    .on_press(|s: &mut RustZone| s.export_deadlines_ics())
                    .child(icon("download", 15.0, rgb(p.foreground))),
            );

            row()
                .w_full().flex_wrap()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(segmented)
                .child(export_glass)
        } else {
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(title_block)
                .child(filters_row)
        };

        let mut sections = col().w_full().gap(if is_mobile { 14.0 } else { 18.0 });

        // 1. Upcoming deadlines
        if upcoming.is_empty() {
            sections = sections.child(
                row()
                    .w_full()
                    .px(16.0)
                    .py(18.0)
                    .items_center()
                    .gap(10.0)
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .child(icon("calendar", 15.0, rgb(p.muted)))
                    .child(caption("No upcoming deadlines.")),
            );
        } else if is_mobile {
            let today = today_local_ymd();
            let mut groups: Vec<DeadlineDayGroup<'_>> = Vec::new();
            for (ix, (cid, cname, d)) in upcoming.iter().enumerate() {
                let (label, is_today) = d
                    .due_date
                    .as_deref()
                    .map(|iso| format_day_group_header(iso, today))
                    .unwrap_or_else(|| ("UPCOMING".to_owned(), false));
                if let Some(last) = groups.last_mut()
                    && last.0 == label
                {
                    last.2.push((ix, *cid, cname.as_str(), d));
                } else {
                    groups.push((label, is_today, vec![(ix, *cid, cname.as_str(), d)]));
                }
            }
            for (g_ix, (label, is_today, items)) in groups.into_iter().enumerate() {
                let mut hdr = row().items_center().gap(6.0).pl(4.0);
                if is_today {
                    hdr = hdr.child(el().size(6.0, 6.0).radius(3.0).fill(rgb(p.accent)));
                }
                hdr = hdr.child(
                    text(label)
                        .font(font_ui(11.0, 700.0))
                        .color(if is_today { rgb(p.accent) } else { rgb(p.muted) }),
                );
                let mut card = col()
                    .w_full()
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .clip_rounded(r_lg());
                let g_prefix = format!("up-{g_ix}");
                for (row_ix, (_orig_ix, cid, cname, d)) in items.into_iter().enumerate() {
                    card = card.child(self.deadline_row(&g_prefix, row_ix, cid, cname, d, now, true));
                }
                sections = sections.child(col().w_full().gap(6.0).child(hdr).child(card));
            }
        } else {
            let mut up_col = col().w_full().gap(6.0);
            for (ix, (cid, cname, d)) in upcoming.iter().enumerate() {
                up_col = up_col.child(self.deadline_row("up", ix, *cid, cname, d, now, is_mobile));
            }
            sections = sections.child(up_col);
        }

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
                let mut past_list = if is_mobile {
                    col()
                        .w_full()
                        .radius(r_lg())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .clip_rounded(r_lg())
                } else {
                    col().w_full().gap(6.0)
                };
                for (ix, (cid, cname, d)) in past.iter().enumerate() {
                    past_list = past_list
                        .child(self.deadline_row("past", ix, *cid, cname, d, now, is_mobile));
                }
                past_sec = past_sec.child(past_list);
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
                let mut other_list = if is_mobile {
                    col()
                        .w_full()
                        .radius(r_lg())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .clip_rounded(r_lg())
                } else {
                    col().w_full().gap(6.0)
                };
                for (ix, (cid, cname, d)) in other.iter().enumerate() {
                    other_list = other_list
                        .child(self.deadline_row("other", ix, *cid, cname, d, now, is_mobile));
                }
                other_sec = other_sec.child(other_list);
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
                        .pt(if is_mobile { 14.0 } else { 24.0 })
                        .pb(if is_mobile { 104.0 } else { 24.0 })
                        .gap(if is_mobile { 12.0 } else { 20.0 })
                        .child(header)
                        .child(sections),
                ),
        )
    }

    pub fn announcements_view(&self, is_mobile: bool, viewport_w: f32) -> El {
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
                if is_mobile && self.news_unread_only && !self.new_announcements.contains(&n.id) {
                    continue;
                }
                if !q.is_empty()
                    && !n.title.to_lowercase().contains(&q)
                    && !cname.to_lowercase().contains(&q)
                {
                    continue;
                }
                items.push((*cid, cname.clone(), n));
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

        let header = if is_mobile {
            let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
                + (((p.background >> 8) & 0xff) as f32 * 0.587)
                + ((p.background & 0xff) as f32 * 0.114);
            let is_light = bg_luma > 128.0;
            let glass_fill = if is_light {
                tint(p.panel, 0xCC)
            } else {
                tint(p.panel, 0xB8)
            };
            let glass_rim = if is_light {
                tint(0xffffff, 0x90)
            } else {
                tint(0xffffff, 0x24)
            };
            let glass_shadow = if is_light {
                tint(0x000000, 0x1A)
            } else {
                tint(0x000000, 0x3C)
            };

            let seg_pad = 3.5;
            let seg_h = 36.0;
            let seg_item_w = ((viewport_w - 28.0 - if unread_count > 0 && viewport_w >= 280.0 { 48.0 } else { 0.0 } - seg_pad * 2.0) / 2.0).clamp(1.0, 88.0);
            let seg_w = seg_item_w * 2.0 + seg_pad * 2.0;
            let seg_pill_h = seg_h - seg_pad * 2.0;
            let pill_x = seg_pad + if self.news_unread_only { seg_item_w } else { 0.0 };
            let unread_label = if unread_count > 0 {
                format!("Unread ({unread_count})")
            } else {
                "Unread".to_owned()
            };

            let segmented = el()
                .key("news/segmented-glass")
                .size(seg_w, seg_h)
                .radius(seg_h * 0.5)
                .continuous_corners()
                .fill(glass_fill)
                .border(1.0, glass_rim)
                .shadow(4.0, 14.0, glass_shadow)
                .clip_rounded(seg_h * 0.5)
                .child(
                    el().key("news/filter-pill")
                        .absolute(pill_x, seg_pad)
                        .size(seg_item_w, seg_pill_h)
                        .radius(seg_pill_h * 0.5)
                        .continuous_corners()
                        .fill(tint(p.accent, 0x24))
                        .border(1.0, tint(p.accent, 0x52))
                        .motion(rune::Spring::new(0.32, 0.16)),
                )
                .child(
                    row()
                        .w_full()
                        .h_full()
                        .px(seg_pad)
                        .items_center()
                        .child(
                            el().key("news/filter-all")
                                .w(seg_item_w)
                                .h(seg_pill_h)
                                .center()
                                .radius(seg_pill_h * 0.5)
                                .continuous_corners()
                                .cursor(Cursor::Pointer)
                                .on_press(|s: &mut RustZone| s.news_unread_only = false)
                                .child(
                                    text("All").max_w((seg_item_w - 8.0).max(1.0)).truncate()
                                        .font(font_ui(
                                            12.0,
                                            if !self.news_unread_only { 600.0 } else { 500.0 },
                                        ))
                                        .color(if !self.news_unread_only {
                                            rgb(p.accent)
                                        } else {
                                            rgb(p.muted)
                                        }),
                                ),
                        )
                        .child(
                            el().key("news/filter-unread")
                                .w(seg_item_w)
                                .h(seg_pill_h)
                                .center()
                                .radius(seg_pill_h * 0.5)
                                .continuous_corners()
                                .cursor(Cursor::Pointer)
                                .on_press(|s: &mut RustZone| s.news_unread_only = true)
                                .child(
                                    text(unread_label).max_w((seg_item_w - 8.0).max(1.0)).truncate()
                                        .font(font_ui(
                                            12.0,
                                            if self.news_unread_only { 600.0 } else { 500.0 },
                                        ))
                                        .color(if self.news_unread_only {
                                            rgb(p.accent)
                                        } else {
                                            rgb(p.muted)
                                        }),
                                ),
                        ),
                );

            row()
                .w_full().flex_wrap()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(segmented)
                .child(if unread_count > 0 {
                    let ids = unread_ids.clone();
                    motion::interactive(
                        row()
                            .key("news/mark-all-read")
                            .label("Mark all as read").help("Mark all as read")
                            .h(36.0)
                            .px(12.0)
                            .items_center()
                            .gap(6.0)
                            .radius(18.0)
                            .continuous_corners()
                            .fill(glass_fill)
                            .border(1.0, glass_rim)
                            .shadow(4.0, 14.0, glass_shadow)
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut RustZone| {
                                for id in &ids {
                                    s.state.seen_announcements.insert(*id);
                                    s.new_announcements.remove(id);
                                }
                                s.state.save();
                                s.push_toast("Marked all announcements as read");
                            })
                            .child(icon("check", 12.5, rgb(p.foreground)))
                            .child(if viewport_w >= 420.0 {
                                text("Mark read").font(font_ui(11.5, 600.0)).color(rgb(p.foreground))
                            } else { el() }),
                    )
                } else {
                    el()
                })
        } else {
            let unread_label = if unread_count > 0 {
                format!("Unread ({unread_count})")
            } else {
                "Unread".to_owned()
            };
            let filter_pill = |key: &str, label: String, active: bool, target: bool| {
                motion::interactive(
                    el().key(key)
                        .px(11.0)
                        .py(5.0)
                        .radius(r_pill())
                        .fill(if active {
                            tint(p.accent, 0x22)
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .hover_fill(if active {
                            tint(p.accent, 0x2c)
                        } else {
                            rgb(p.raised)
                        })
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.news_unread_only = target)
                        .child(
                            text(label)
                                .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                                .color(if active {
                                    rgb(p.accent)
                                } else {
                                    rgb(p.muted)
                                }),
                        ),
                )
            };

            let mut right_actions = row().items_center().gap(6.0).child(
                row()
                    .padding(3.0)
                    .gap(2.0)
                    .radius(r_pill())
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .child(filter_pill(
                        "news/filter-all",
                        "All".to_owned(),
                        !self.news_unread_only,
                        false,
                    ))
                    .child(filter_pill(
                        "news/filter-unread",
                        unread_label,
                        self.news_unread_only,
                        true,
                    )),
            );
            if unread_count > 0 {
                let ids = unread_ids.clone();
                right_actions = right_actions.child(
                    icon_button("news/mark-all-read", "check", "Mark all as read").on_press(
                        move |s: &mut RustZone| {
                            for id in &ids {
                                s.state.seen_announcements.insert(*id);
                                s.new_announcements.remove(id);
                            }
                            s.state.save();
                            s.push_toast("Marked all announcements as read");
                        },
                    ),
                );
            }

            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(12.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(
                            text("News")
                                .font(font_ui(22.0, 700.0))
                                .color(rgb(p.foreground)),
                        )
                        .child(news_stats),
                )
                .child(right_actions)
        };

        let mut list = col().w_full().gap(if is_mobile { 14.0 } else { 16.0 });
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
        } else if is_mobile {
            let mut month_groups: Vec<NewsMonthGroup<'_>> =
                Vec::new();
            for entry in items {
                let label = entry
                    .2
                    .start_date
                    .as_deref()
                    .map(format_month_group_header)
                    .unwrap_or_else(|| "RECENT".to_owned());
                if let Some(last) = month_groups.last_mut()
                    && last.0 == label
                {
                    last.1.push(entry);
                } else {
                    month_groups.push((label, vec![entry]));
                }
            }
            for (month_label, group_items) in month_groups {
                let hdr = el().pl(4.0).child(
                    text(month_label)
                        .font(font_ui(11.0, 700.0))
                        .color(rgb(p.muted)),
                );
                let mut card = col()
                    .w_full()
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .clip_rounded(r_lg());
                for (ix, (cid, cname, item)) in group_items.into_iter().enumerate() {
                    let unread = self.new_announcements.contains(&item.id);
                    let date = item
                        .start_date
                        .as_deref()
                        .map(format_compact_due)
                        .unwrap_or_default();
                    let short_date = date.split(',').next().unwrap_or(&date).trim().to_owned();
                    let title = item.title.clone();
                    let html = item.body.html.clone();
                    let id = item.id;
                    let mut item_col = col()
                        .key(format!("news/{cid}/{id}"))
                        .w_full()
                        .px(14.0)
                        .py(12.0)
                        .gap(4.0)
                        .hover_fill(rgb(p.raised))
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
                        });
                    if ix > 0 {
                        item_col = item_col.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                    }
                    let mut title_left = row()
                        .items_start()
                        .gap(7.0)
                        .grow(1.0)
                        .min_w(0.0);
                    if unread {
                        title_left = title_left.child(
                            el().pt(5.5).shrink_by(0.0).child(
                                el().size(6.0, 6.0)
                                    .radius(3.0)
                                    .fill(rgb(p.accent)),
                            ),
                        );
                    }
                    title_left = title_left.child(
                        text(item.title.as_str())
                            .font(font_ui(13.5, if unread { 600.0 } else { 500.0 }))
                            .color(rgb(p.foreground))
                            .w_full()
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap()
                            .max_lines(2),
                    );
                    let title_row = row()
                        .w_full()
                        .items_start()
                        .justify_between()
                        .gap(10.0)
                        .child(title_left)
                        .child(if !short_date.is_empty() {
                            el().pt(1.5).shrink_by(0.0).child(
                                text(short_date)
                                    .font(font_ui(11.0, 500.0))
                                    .color(rgb(p.muted)),
                            )
                        } else {
                            el()
                        });
                    item_col = item_col.child(title_row).child(
                        el().pl(if unread { 13.0 } else { 0.0 }).child(
                            text(cname)
                                .font(font_ui(11.5, 400.0))
                                .color(rgb(p.muted))
                                .truncate(),
                        ),
                    );
                    card = card.child(motion::interactive(item_col));
                }
                list = list.child(col().w_full().gap(6.0).child(hdr).child(card));
            }
        } else {
            let mut month_groups: Vec<NewsMonthGroup<'_>> =
                Vec::new();
            for entry in items {
                let label = entry
                    .2
                    .start_date
                    .as_deref()
                    .map(format_month_group_header)
                    .unwrap_or_else(|| "RECENT".to_owned());
                if let Some(last) = month_groups.last_mut()
                    && last.0 == label
                {
                    last.1.push(entry);
                } else {
                    month_groups.push((label, vec![entry]));
                }
            }
            for (month_label, group_items) in month_groups {
                let hdr = el().pl(4.0).child(
                    text(month_label)
                        .font(font_ui(11.0, 700.0))
                        .color(rgb(p.muted)),
                );
                let mut card = col()
                    .w_full()
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .clip_rounded(r_lg());
                for (ix, (cid, cname, item)) in group_items.into_iter().enumerate() {
                    let unread = self.new_announcements.contains(&item.id);
                    let date = item
                        .start_date
                        .as_deref()
                        .map(format_compact_due)
                        .unwrap_or_default();
                    let short_date = date.split(',').next().unwrap_or(&date).trim().to_owned();
                    let title = item.title.clone();
                    let html = item.body.html.clone();
                    let id = item.id;

                    let mut item_row = row()
                        .key(format!("news/{cid}/{id}"))
                        .w_full()
                        .px(16.0)
                        .py(12.0)
                        .items_center()
                        .justify_between()
                        .gap(16.0)
                        .hover_fill(rgb(p.raised))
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
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    el().size(6.0, 6.0)
                                        .shrink_by(0.0)
                                        .radius(3.0)
                                        .fill(if unread {
                                            rgb(p.accent)
                                        } else {
                                            rune::Color::TRANSPARENT
                                        }),
                                )
                                .child(
                                    text(item.title.as_str())
                                        .font(font_ui(
                                            13.5,
                                            if unread { 600.0 } else { 500.0 },
                                        ))
                                        .color(if unread {
                                            rgb(p.foreground)
                                        } else {
                                            tint(p.foreground, 0xd8)
                                        })
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                ),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(14.0)
                                .shrink_by(0.0)
                                .child(
                                    el().max_w(260.0).child(
                                        text(cname)
                                            .font(font_ui(12.0, 400.0))
                                            .color(rgb(p.muted))
                                            .truncate(),
                                    ),
                                )
                                .child(
                                    el().w(54.0).items_end().child(
                                        text(short_date)
                                            .font(font_ui(12.0, 500.0))
                                            .color(tint(p.muted, 0xcc)),
                                    ),
                                )
                                .child(icon("chevron", 13.0, tint(p.muted, 0x99))),
                        );
                    if ix > 0 {
                        item_row = item_row.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                    }
                    card = card.child(motion::interactive(item_row));
                }
                list = list.child(col().w_full().gap(6.0).child(hdr).child(card));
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
                        .pt(if is_mobile { 14.0 } else { 24.0 })
                        .pb(if is_mobile { 104.0 } else { 28.0 })
                        .gap(if is_mobile { 12.0 } else { 20.0 })
                        .child(header)
                        .child(list),
                ),
        )
    }

    pub fn all_grades_view(&self, is_mobile: bool, viewport_w: f32) -> El {
        let p = palette();
        let q = self.query().trim().to_lowercase();
        let mut sections = col().w_full().gap(20.0);
        let mut module_count = 0usize;
        let mut graded_count = 0usize;
        let mut avg_sum = 0.0f64;

        let mut grade_years: Vec<u32> = self
            .courses
            .iter()
            .filter(|c| self.grades_cache.get(&c.id).is_some_and(|g| !g.is_empty()))
            .filter_map(|c| c.year())
            .collect();
        grade_years.sort_unstable();
        grade_years.dedup();
        grade_years.reverse();

        for course in &self.courses {
            if is_mobile
                && let Some(y) = self.grades_year
                && course.year() != Some(y)
            {
                continue;
            }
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

            let mut rows = if is_mobile {
                col().w_full()
            } else {
                col().w_full().gap(6.0)
            };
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
                            text(score.clone())
                                .font(font_ui(11.5, 600.0))
                                .color(rgb(color)),
                        )
                } else {
                    caption(score.clone())
                };

                let row_el = if is_mobile {
                    let mut item = col()
                        .key(format!("grade/{}/{ix}", course.id))
                        .w_full()
                        .px(14.0)
                        .py(11.0)
                        .gap(6.0)
                        .border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle())
                        .hover_fill(rgb(p.raised))
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(12.0)
                                .child(
                                    row()
                                        .items_center()
                                        .gap(6.0)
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
                                                .shrink_by(0.0)
                                                .child(icon("file_text", 12.5, rgb(p.accent)))
                                        } else {
                                            el()
                                        }),
                                )
                                .child(
                                    text(score)
                                        .font(font_mono(13.0, 700.0))
                                        .color(rgb(color))
                                        .shrink_by(0.0),
                                ),
                        );
                    if let Some(r) = ratio {
                        item = item.child(
                            el().w_full()
                                .h(3.0)
                                .radius(1.5)
                                .fill(tint(p.foreground, 0x10))
                                .child(
                                    el().h(3.0)
                                        .w_frac((r as f32).clamp(0.0, 1.0))
                                        .radius(1.5)
                                        .fill(rgb(color)),
                                ),
                        );
                    }
                    item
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
            if is_mobile {
                let mod_header = motion::interactive(
                    row()
                        .key(format!("grades-mod/{}", course.id))
                        .w_full()
                        .px(14.0)
                        .py(12.0)
                        .items_center()
                        .justify_between()
                        .gap(12.0)
                        .hover_fill(tint(p.foreground, 0x0a))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| {
                            s.open_course(c_open.clone());
                            s.set_course_tab(crate::CourseTab::Grades);
                        })
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(course.title())
                                        .font(font_ui(14.5, 600.0))
                                        .color(rgb(p.foreground))
                                        .truncate(),
                                )
                                .child(
                                    text(course.label())
                                        .font(font_ui(11.0, 400.0))
                                        .color(rgb(p.muted))
                                        .truncate(),
                                ),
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
                            el().px(10.0)
                                .py(4.0)
                                .radius(r_pill())
                                .fill(tint(ac, 0x22))
                                .border(1.0, tint(ac, 0x44))
                                .shrink_by(0.0)
                                .child(
                                    text(format!("{avg:.0}%"))
                                        .font(font_mono(12.5, 700.0))
                                        .color(rgb(ac)),
                                )
                        } else {
                            el()
                        }),
                );

                sections = sections.child(
                    col()
                        .w_full()
                        .radius(r_lg())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .clip_rounded(r_lg())
                        .child(mod_header)
                        .child(rows),
                );
            } else {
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
                                .child(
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
                                        ),
                                ),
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
            let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
                + (((p.background >> 8) & 0xff) as f32 * 0.587)
                + ((p.background & 0xff) as f32 * 0.114);
            let is_light = bg_luma > 128.0;
            let glass_fill = if is_light {
                tint(p.panel, 0xCC)
            } else {
                tint(p.panel, 0xB8)
            };
            let glass_rim = if is_light {
                tint(0xffffff, 0x90)
            } else {
                tint(0xffffff, 0x24)
            };
            let glass_shadow = if is_light {
                tint(0x000000, 0x1A)
            } else {
                tint(0x000000, 0x3C)
            };

            let mut hdr_col = col().w_full().gap(12.0);
            if !grade_years.is_empty() {
                let shown_years: Vec<u32> = grade_years.iter().copied().take(3).collect();
                let count = 1 + shown_years.len();
                let seg_pad = 3.5;
                let seg_h = 36.0;
                let seg_item_w = ((viewport_w - 28.0 - seg_pad * 2.0) / count as f32).clamp(1.0, 64.0);
                let seg_w = seg_item_w * count as f32 + seg_pad * 2.0;
                let seg_pill_h = seg_h - seg_pad * 2.0;
                let active_ix = match self.grades_year {
                    None => 0,
                    Some(y) => shown_years
                        .iter()
                        .position(|&sy| sy == y)
                        .map_or(0, |i| i + 1),
                };
                let pill_x = seg_pad + active_ix as f32 * seg_item_w;
                let mut seg_row = row().w_full().h_full().px(seg_pad).items_center().child(
                    el().key("grades/year-all")
                        .w(seg_item_w)
                        .h(seg_pill_h)
                        .center()
                        .radius(seg_pill_h * 0.5)
                        .continuous_corners()
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut RustZone| s.grades_year = None)
                        .child(
                            text("All").max_w((seg_item_w - 6.0).max(1.0)).truncate()
                                .font(font_ui(
                                    12.0,
                                    if self.grades_year.is_none() { 600.0 } else { 500.0 },
                                ))
                                .color(if self.grades_year.is_none() {
                                    rgb(p.accent)
                                } else {
                                    rgb(p.muted)
                                }),
                        ),
                );
                for y in shown_years {
                    let active = self.grades_year == Some(y);
                    seg_row = seg_row.child(
                        el().key(format!("grades/year-{y}"))
                            .w(seg_item_w)
                            .h(seg_pill_h)
                            .center()
                            .radius(seg_pill_h * 0.5)
                            .continuous_corners()
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut RustZone| s.grades_year = Some(y))
                            .child(
                                text(format!("{y}")).max_w((seg_item_w - 6.0).max(1.0)).truncate()
                                    .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                                    .color(if active { rgb(p.accent) } else { rgb(p.muted) }),
                            ),
                    );
                }
                let segmented = el()
                    .key("grades/segmented-glass")
                    .size(seg_w, seg_h)
                    .radius(seg_h * 0.5)
                    .continuous_corners()
                    .fill(glass_fill)
                    .border(1.0, glass_rim)
                    .shadow(4.0, 14.0, glass_shadow)
                    .clip_rounded(seg_h * 0.5)
                    .child(
                        el().key("grades/year-pill")
                            .absolute(pill_x, seg_pad)
                            .size(seg_item_w, seg_pill_h)
                            .radius(seg_pill_h * 0.5)
                            .continuous_corners()
                            .fill(tint(p.accent, 0x24))
                            .border(1.0, tint(p.accent, 0x52))
                            .motion(rune::Spring::new(0.32, 0.16)),
                    )
                    .child(seg_row);
                hdr_col = hdr_col.child(segmented);
            }
            if graded_count > 0 {
                let overall = avg_sum / graded_count as f64;
                let overall_color = if overall >= 70.0 {
                    p.green
                } else if overall >= 60.0 {
                    p.blue
                } else if overall >= 50.0 {
                    p.yellow
                } else {
                    p.red
                };
                hdr_col = hdr_col.child(
                    col()
                        .w_full()
                        .padding(16.0)
                        .gap(12.0)
                        .radius(r_lg())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(
                            row()
                                .w_full()
                                .items_end()
                                .justify_between()
                                .gap(12.0)
                                .child(
                                    col()
                                        .gap(2.0)
                                        .child(
                                            text(format!("{overall:.0}%"))
                                                .font(font_ui(32.0, 700.0))
                                                .color(rgb(overall_color)),
                                        )
                                        .child(caption("Overall average")),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(20.0)
                                        .child(
                                            col()
                                                .items_end()
                                                .gap(1.0)
                                                .child(
                                                    text(format!("{module_count}"))
                                                        .font(font_ui(16.0, 700.0))
                                                        .color(rgb(p.foreground)),
                                                )
                                                .child(caption("Courses")),
                                        )
                                        .child(
                                            col()
                                                .items_end()
                                                .gap(1.0)
                                                .child(
                                                    text(format!("{graded_count}"))
                                                        .font(font_ui(16.0, 700.0))
                                                        .color(rgb(p.foreground)),
                                                )
                                                .child(caption("Graded")),
                                        ),
                                ),
                        )
                        .child(
                            el().w_full()
                                .h(5.0)
                                .radius(2.5)
                                .fill(tint(p.foreground, 0x12))
                                .child(
                                    el().h(5.0)
                                        .w_frac(((overall / 100.0) as f32).clamp(0.0, 1.0))
                                        .radius(2.5)
                                        .fill(rgb(overall_color)),
                                ),
                        ),
                );
            }
            hdr_col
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
                        .pt(if is_mobile { 14.0 } else { 24.0 })
                        .pb(if is_mobile { 104.0 } else { 24.0 })
                        .gap(if is_mobile { 14.0 } else { 20.0 })
                        .child(header)
                        .child(sections),
                ),
        )
    }
}

#[cfg(test)]
mod deadline_layout_tests {
    use super::*;

    fn view(state: &(RustZone, Deadline), _: &mut rune::Cx<(RustZone, Deadline)>) -> El {
        col().w_full().padding(24.0)
            .child(state.0.deadline_row("test", 0, 101, "Data Structures and Algorithms",
                &state.1, 0, false))
    }

    #[test]
    fn score_badge_and_due_date_fit_without_overlapping() {
        for width in [640.0, 800.0, 1240.0] {
            for font_size in [14.0, 22.0] {
                for score in ["99 / 100", "1000 / 1000 (100%)"] {
                    let mut app = RustZone::from_state(crate::cli::CliOptions {
                        cookie: "/tmp/rustzone-layout-test-no-cookie".into(),
                        initial_course: None, initial_page: None, benchmark: false,
                        scroll_check: false, onboarding: false,
                    }, crate::cache::AppState { onboarded: true, ..Default::default() });
                    crate::demo_scene_populate(&mut app);
                    let mut theme = (*palette()).clone();
                    theme.font_size = font_size;
                    crate::theme::apply(theme);
                    let deadline = Deadline {
                        id: 42, course_id: 101, kind: DeadlineKind::Assignment,
                        title: "The Back Button".into(),
                        due_date: Some("2026-12-15T23:59:00Z".into()), url: String::new(),
                        submitted: Some(true), score: Some(score.into()),
                    };
                    let mut rt = rune::Runtime::new((app, deadline), view, (width, 400.0), rune::Env::new(true, 1.0));
                    rt.frame(0.0);
                    let bounds = |key: &str| rt.elements().iter()
                        .find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
                    let row = bounds("deadline/test/101/0");
                    let due = bounds("deadline/test/101/0/due");
                    let badge = bounds("deadline/test/101/0/status");
                    let text = bounds("deadline/test/101/0/score");
                    assert!(due[0] + due[2] + 11.9 <= badge[0], "date overlaps badge: {due:?}, {badge:?}");
                    assert!(text[0] >= badge[0] && text[0] + text[2] <= badge[0] + badge[2] + 0.1,
                        "score overflows badge: {text:?}, {badge:?}");
                    assert!(badge[0] + badge[2] <= row[0] + row[2] - 13.9,
                        "badge overflows row: {badge:?}, {row:?}");
                }
            }
        }
    }
}
