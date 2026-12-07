//! Course detail shell: animated tabs (Content, Activity, Files, Grades), offline sync, and Files/Activity/Grades tabs.
use crate::{
    CourseTab, RustZone,
    api::{DeadlineKind, DeadlineUrgency, format_iso_short, now_unix_secs, strip_html_plain},
    cache::ResourceViewMode,
    motion,
    theme::palette,
    ui::{
        button, button_icon, caption, contrast_text, divider_color, divider_subtle, font_mono,
        font_ui, glass_circle_button, glass_pill_button, glass_tokens, icon, icon_button, pill,
        r_lg, r_md, r_pill, r_sm, rgb, scroll_spec, tint,
    },
    views::{feeds::format_compact_due, kind_icon_and_color, topic_icon_and_color},
};
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, text};
use std::sync::Arc;

impl RustZone {
    pub fn course_view(&self, is_mobile: bool) -> El {
        let p = palette();
        let Some(course) = &self.course else {
            return col().w_full().h_full().center().child(caption("No course selected"));
        };
        let course_id = course.id;

        let tab_btn = |key: &str, label: &str, icon_name: &str, tab: CourseTab| {
            let active = self.course_tab == tab;
            let fg = if active {
                contrast_text(p.accent)
            } else {
                rgb(p.muted)
            };
            if is_mobile {
                motion::interactive(
                    col()
                        .key(key)
                        .role("tab")
                        .grow(1.0)
                        .min_w(0.0)
                        .py(6.0)
                        .px(4.0)
                        .items_center()
                        .justify_center()
                        .gap(3.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(if active {
                            rgb(p.accent)
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(if active {
                            rgb(p.accent)
                        } else {
                            tint(p.foreground, 0x10)
                        })
                        .motion(motion::SNAPPY)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.set_course_tab(tab))
                        .child(icon(icon_name, 14.0, fg))
                        .child(
                            text(label)
                                .font(font_ui(10.5, if active { 600.0 } else { 500.0 }))
                                .color(fg)
                                .truncate(),
                        ),
                )
            } else {
                motion::interactive(
                    row()
                        .key(key)
                        .role("tab")
                        .px(12.0)
                        .py(6.0)
                        .items_center()
                        .gap(6.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(if active {
                            rgb(p.accent)
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(if active {
                            rgb(p.accent)
                        } else {
                            tint(p.foreground, 0x10)
                        })
                        .motion(motion::SNAPPY)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.set_course_tab(tab))
                        .child(icon(icon_name, 13.5, fg))
                        .child(
                            text(label)
                                .font(font_ui(12.5, if active { 600.0 } else { 500.0 }))
                                .color(fg),
                        ),
                )
            }
        };

        let sync_control = if let Some(sync) = &self.course_sync
            && sync.course_id == course_id
        {
            let pct = if sync.total > 0 {
                (sync.completed as f32 / sync.total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            row()
                .items_center()
                .gap(10.0)
                .child(
                    col()
                        .w(140.0)
                        .gap(4.0)
                        .child(caption(format!(
                            "Syncing {}/{}…",
                            sync.completed, sync.total
                        )))
                        .child(
                            el().w_full()
                                .h(4.0)
                                .radius(2.0)
                                .fill(tint(p.foreground, 0x18))
                                .child(
                                    el().h(4.0)
                                        .w_frac(pct)
                                        .radius(2.0)
                                        .fill(rgb(p.accent))
                                        .motion(motion::SMOOTH),
                                ),
                        ),
                )
                .child(
                    button("course/cancel-sync", "Cancel")
                        .on_press(|s: &mut RustZone| s.cancel_course_offline_sync()),
                )
        } else {
            row()
                .items_center()
                .gap(6.0)
                .child(
                    button_icon("course/sync", "download", "Sync offline")
                        .on_press(|s: &mut RustZone| s.start_course_offline_sync()),
                )
                .child(
                    icon_button("course/web", "external", "Open in LearningZone")
                        .on_press(move |s: &mut RustZone| {
                            s.open_url(&format!("/d2l/home/{course_id}"));
                        }),
                )
        };

        let is_syncing = self
            .course_sync
            .as_ref()
            .is_some_and(|s| s.course_id == course_id);

        let tab_bar = if is_mobile {
            if is_syncing {
                row()
                    .key("course/tabbar")
                    .w_full()
                    .px(14.0)
                    .py(6.0)
                    .items_center()
                    .justify_between()
                    .child(sync_control)
            } else {
                el()
            }
        } else {
            row()
                .key("course/tabbar")
                .w_full()
                .px(20.0)
                .py(10.0)
                .items_center()
                .justify_between()
                .fill(rgb(p.panel))
                .border_sides([0.0, 0.0, 1.0, 0.0], divider_color())
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(tab_btn("tab/activity", "Activity", "bell", CourseTab::Activity))
                        .child(tab_btn("tab/content", "Content", "layers", CourseTab::Content))
                        .child(tab_btn("tab/files", "Files", "folder", CourseTab::Files))
                        .child(tab_btn("tab/quizzes", "Quizzes", "clipboard-check", CourseTab::Quizzes))
                        .child(tab_btn("tab/grades", "Grades", "award", CourseTab::Grades)),
                )
                .child(sync_control)
        };

        let (tab_key, tab_body) = match self.course_tab {
            CourseTab::Content => ("course-tab/content", self.content_browser_view(is_mobile)),
            CourseTab::Activity => (
                "course-tab/activity",
                self.course_activity_view(course_id, is_mobile),
            ),
            CourseTab::Files => (
                "course-tab/files",
                self.course_files_view(course_id, is_mobile),
            ),
            CourseTab::Quizzes => (
                "course-tab/quizzes",
                self.course_quizzes_view(course_id, is_mobile),
            ),
            CourseTab::Grades => (
                "course-tab/grades",
                self.course_grades_list(course_id, is_mobile),
            ),
        };

        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(tab_bar)
            .child(
                col()
                    .key(tab_key)
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .transition(motion::view_transition())
                    .transition_motion(motion::SMOOTH, motion::SNAPPY)
                    .child(tab_body),
            )
    }

    fn course_files_view(&self, course_id: u64, is_mobile: bool) -> El {
        let p = palette();

        let mut filters = row().items_center().gap(6.0).flex_wrap();
        let all_on = self.resource_filter.is_none();
        filters = filters.child(motion::interactive(
            el().key("files/filter-all")
                .px(10.0)
                .py(4.5)
                .radius(r_pill())
                .continuous_corners()
                .fill(if all_on { rgb(p.accent) } else { rgb(p.panel) })
                .border(1.0, if all_on { rgb(p.accent) } else { tint(p.foreground, 0x16) })
                .motion(motion::SNAPPY)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut RustZone| {
                    s.resource_filter = None;
                    s.rebuild_rows();
                })
                .child(
                    text("All")
                        .font(font_ui(11.5, if all_on { 600.0 } else { 500.0 }))
                        .color(if all_on { contrast_text(p.accent) } else { rgb(p.muted) }),
                ),
        ));
        for kind in &self.available_kinds {
            let active = self.resource_filter.as_deref() == Some(kind.as_str());
            let k = kind.clone();
            filters = filters.child(motion::interactive(
                el().key(format!("files/filter-{kind}"))
                    .px(10.0)
                    .py(4.5)
                    .radius(r_pill())
                    .continuous_corners()
                    .fill(if active { rgb(p.accent) } else { rgb(p.panel) })
                    .border(1.0, if active { rgb(p.accent) } else { tint(p.foreground, 0x16) })
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| {
                        s.resource_filter = Some(k.clone());
                        s.rebuild_rows();
                    })
                    .child(
                        text(kind.as_str())
                            .font(font_ui(11.5, if active { 600.0 } else { 500.0 }))
                            .color(if active { contrast_text(p.accent) } else { rgb(p.muted) }),
                    ),
            ));
        }

        let action_controls = row()
            .items_center()
            .gap(8.0)
            .flex_wrap()
            .child(
                button(
                    "files/sort",
                    format!("Sort: {}", self.state.resource_sort.label()),
                )
                .on_press(|s: &mut RustZone| {
                    s.state.resource_sort = s.state.resource_sort.next();
                    s.state.save();
                    s.rebuild_rows();
                }),
            )
            .child(
                button(
                    "files/layout",
                    match self.state.resource_view_mode {
                        ResourceViewMode::List => "List",
                        ResourceViewMode::Compact => "Compact",
                        ResourceViewMode::Grid => "Grid",
                    },
                )
                .on_press(|s: &mut RustZone| {
                    s.state.resource_view_mode = match s.state.resource_view_mode {
                        ResourceViewMode::List => ResourceViewMode::Compact,
                        ResourceViewMode::Compact => ResourceViewMode::Grid,
                        ResourceViewMode::Grid => ResourceViewMode::List,
                    };
                    s.state.save();
                }),
            )
            .child(
                button_icon("files/download-all", "download", "Download all")
                    .on_press(|s: &mut RustZone| s.download_visible_resources()),
            );

        let controls = if is_mobile {
            let (glass_fill, glass_rim, glass_shadow) = glass_tokens();
            let filter_label = self
                .resource_filter
                .as_deref()
                .unwrap_or("All")
                .to_owned();
            let filter_active = self.resource_filter.is_some();
            let filter_pill = motion::interactive(
                row()
                    .key("files/filter-cycle")
                    .h(36.0)
                    .px(12.0)
                    .items_center()
                    .gap(6.0)
                    .radius(18.0)
                    .continuous_corners()
                    .fill(if filter_active {
                        tint(p.accent, 0x24)
                    } else {
                        glass_fill
                    })
                    .border(
                        1.0,
                        if filter_active {
                            tint(p.accent, 0x52)
                        } else {
                            glass_rim
                        },
                    )
                    .shadow(4.0, 14.0, glass_shadow)
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut RustZone| {
                        if s.available_kinds.is_empty() {
                            s.resource_filter = None;
                        } else {
                            let next = match s.resource_filter.as_deref() {
                                None => s.available_kinds.first().cloned(),
                                Some(cur) => s
                                    .available_kinds
                                    .iter()
                                    .position(|k| k == cur)
                                    .and_then(|i| s.available_kinds.get(i + 1).cloned()),
                            };
                            s.resource_filter = next;
                        }
                        s.rebuild_rows();
                    })
                    .child(icon(
                        "filter",
                        13.5,
                        if filter_active {
                            rgb(p.accent)
                        } else {
                            rgb(p.muted)
                        },
                    ))
                    .child(
                        text(filter_label)
                            .font(font_ui(12.0, 600.0))
                            .color(if filter_active {
                                rgb(p.accent)
                            } else {
                                rgb(p.foreground)
                            }),
                    ),
            );

            let sort_pill = glass_pill_button(
                "files/sort",
                "sort",
                self.state.resource_sort.label(),
            )
            .on_press(|s: &mut RustZone| {
                s.state.resource_sort = s.state.resource_sort.next();
                s.state.save();
                s.rebuild_rows();
            });

            let dl_all_btn =
                glass_circle_button("files/download-all", "download", "Download all")
                    .on_press(|s: &mut RustZone| s.download_visible_resources());

            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(filter_pill)
                        .child(sort_pill),
                )
                .child(dl_all_btn)
        } else {
            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(12.0)
                .child(filters)
                .child(action_controls)
        };

        let mut body = col().w_full().gap(if is_mobile { 14.0 } else { 6.0 });
        if self.rows.is_empty() {
            body = body.child(
                col()
                    .w_full()
                    .py(56.0)
                    .center()
                    .gap(8.0)
                    .child(icon("folder", 28.0, rgb(p.muted)))
                    .child(caption("No files match the current filter.")),
            );
        } else if is_mobile {
            let mut folder_groups: Vec<(String, Vec<&crate::ResourceRow>)> = Vec::new();
            for r in &self.rows {
                let folder_label = r
                    .folder
                    .rsplit('/')
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("FILES")
                    .to_uppercase();
                if let Some(last) = folder_groups.last_mut()
                    && last.0 == folder_label
                {
                    last.1.push(r);
                } else {
                    folder_groups.push((folder_label, vec![r]));
                }
            }
            for (folder_label, group_rows) in folder_groups {
                let hdr = el().pl(4.0).child(
                    text(folder_label)
                        .font(font_ui(11.0, 700.0))
                        .color(rgb(p.muted))
                        .truncate(),
                );
                let mut card = col()
                    .w_full()
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .clip_rounded(r_lg());
                for (ix, r) in group_rows.into_iter().enumerate() {
                    let (ic, color) = topic_icon_and_color(&r.topic, &r.kind);
                    let topic_open = Arc::clone(&r.topic);
                    let topic_dl = Arc::clone(&r.topic);
                    let tid = r.topic.topic_id;
                    let is_dl = self.downloading.contains(&tid);
                    let is_cached = r.is_cached;

                    let dl_btn = icon_button(
                        format!("file-dl/{tid}"),
                        if is_cached { "check" } else { "download" },
                        if is_cached { "Cached" } else { "Download" },
                    )
                    .on_press(move |s: &mut RustZone| {
                        s.resource(Arc::clone(&topic_dl), false, is_cached);
                    });

                    let mut item_row = row()
                        .key(format!("file-row/{tid}"))
                        .w_full()
                        .px(12.0)
                        .py(11.0)
                        .items_center()
                        .justify_between()
                        .gap(10.0)
                        .hover_fill(rgb(p.raised))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.open_topic(Arc::clone(&topic_open)));
                    if ix > 0 {
                        item_row = item_row.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                    }
                    item_row = item_row
                        .child(
                            row()
                                .items_center()
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    el().size(32.0, 32.0)
                                        .radius(r_sm())
                                        .continuous_corners()
                                        .fill(tint(color, 0x20))
                                        .center()
                                        .shrink_by(0.0)
                                        .child(icon(ic, 15.0, rgb(color))),
                                )
                                .child(
                                    text(r.title.as_str())
                                        .font(font_ui(13.5, 500.0))
                                        .color(rgb(p.foreground))
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                ),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(6.0)
                                .shrink_by(0.0)
                                .child(if is_dl {
                                    text("…")
                                        .font(font_mono(11.0, 600.0))
                                        .color(rgb(p.yellow))
                                } else {
                                    text(r.kind.as_str())
                                        .font(font_mono(10.5, 600.0))
                                        .color(rgb(if is_cached { p.green } else { p.muted }))
                                })
                                .child(dl_btn),
                        );
                    card = card.child(motion::interactive(item_row));
                }
                body = body.child(col().w_full().gap(6.0).child(hdr).child(card));
            }
        } else {
            let compact = self.state.resource_view_mode == ResourceViewMode::Compact;
            for r in &self.rows {
                let (ic, color) = topic_icon_and_color(&r.topic, &r.kind);
                let topic_open = Arc::clone(&r.topic);
                let topic_dl = Arc::clone(&r.topic);
                let tid = r.topic.topic_id;
                let title_note = r.title.clone();
                let is_dl = self.downloading.contains(&tid);
                let is_cached = r.is_cached;

                let note_btn = icon_button(format!("file-note/{tid}"), "file_text", "Notes")
                    .on_press(move |s: &mut RustZone| {
                        s.open_note_editor(course_id, tid, title_note.clone());
                    });
                let dl_btn = icon_button(
                    format!("file-dl/{tid}"),
                    if r.is_cached { "folder_open" } else { "download" },
                    if r.is_cached {
                        "Show in folder"
                    } else {
                        "Download"
                    },
                )
                .on_press(move |s: &mut RustZone| {
                    s.resource(Arc::clone(&topic_dl), false, is_cached);
                });

                let file_card = row()
                        .key(format!("file-row/{tid}"))
                        .w_full()
                        .px(14.0)
                        .py(if compact { 7.0 } else { 11.0 })
                        .items_center()
                        .justify_between()
                        .gap(12.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .hover_fill(rgb(p.raised))
                        .hover_border(tint(color, 0x55))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.open_topic(Arc::clone(&topic_open)))
                        .child(
                            row()
                                .items_center()
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    el().size(28.0, 28.0)
                                        .radius(r_sm())
                                        .continuous_corners()
                                        .fill(tint(color, 0x22))
                                        .center()
                                        .child(icon(ic, 14.0, rgb(color))),
                                )
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(1.0)
                                        .child(
                                            text(r.title.as_str())
                                                .font(font_ui(13.0, 500.0))
                                                .color(rgb(p.foreground))
                                                .truncate(),
                                        )
                                        .child(if !compact {
                                            text(r.folder.as_str())
                                                .font(font_ui(12.0, 400.0))
                                                .color(rgb(p.muted))
                                                .truncate()
                                        } else {
                                            el()
                                        }),
                                ),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(6.0)
                                .child(pill(r.kind.clone(), color))
                                .child(if r.is_cached {
                                    pill("Cached", p.green)
                                } else if is_dl {
                                    pill("Downloading…", p.yellow)
                                } else {
                                    el()
                                })
                                .child(note_btn)
                                .child(dl_btn),
                        );

                body = body.child(motion::interactive(file_card));
            }
        }

        self.attach_pull_to_refresh(
            col()
                .key("scroll/resources")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .px(if is_mobile { 14.0 } else { 24.0 })
                        .pt(if is_mobile { 10.0 } else { 18.0 })
                        .pb(if is_mobile { 104.0 } else { 18.0 })
                        .gap(14.0)
                        .child(controls)
                        .child(body),
                ),
        )
    }

    fn course_activity_view(&self, course_id: u64, is_mobile: bool) -> El {
        let p = palette();
        let divider = tint(p.foreground, 0x24);
        let posts = self.activity_cache.get(&course_id).cloned().unwrap_or_default();
        let deadlines = self.deadlines_cache.get(&course_id).cloned().unwrap_or_default();
        let news: Vec<_> = self
            .news_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|n| !n.is_hidden)
            .collect();

        let section_heading = |icon_name: &'static str, label: &'static str| {
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .pb(10.0)
                .border_sides([0.0, 0.0, 2.0, 0.0], tint(p.accent, 0x70))
                .child(icon(icon_name, 14.0, rgb(p.muted)))
                .child(
                    text(label)
                        .font(font_ui(14.0, 700.0))
                        .color(rgb(p.foreground)),
                )
        };

        // Left column: Activity feed with date dividers, author avatars, attachments, and "Read post"
        let mut feed = if is_mobile {
            col().w_full().min_w(0.0).gap(14.0)
        } else {
            col().grow(1.0).min_w(0.0).gap(20.0)
        };
        if posts.is_empty() {
            feed = feed.child(if self.loading {
                col()
                    .w_full()
                    .py(56.0)
                    .center()
                    .child(crate::ui::loading_state("spinner/activity", "Loading posts…"))
            } else {
                col()
                    .w_full()
                    .py(48.0)
                    .center()
                    .gap(8.0)
                    .child(icon("bell", 26.0, rgb(p.muted)))
                    .child(caption("No posts to show."))
            });
        } else if !is_mobile {
            feed = feed.child(section_heading("list", "Latest posts"));
        }

        let mut previous_day = String::new();
        for (ix, post) in posts.into_iter().enumerate() {
            let date = post
                .published
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_default();
            let day = date.split(' ').next().unwrap_or_default();
            if !day.is_empty() && day != previous_day {
                if is_mobile {
                    let pretty_day = post
                        .published
                        .as_deref()
                        .map(format_compact_due)
                        .map(|s| s.split(',').next().unwrap_or(&s).trim().to_uppercase())
                        .unwrap_or_else(|| day.to_owned());
                    feed = feed.child(
                        el().pl(4.0).pt(if ix == 0 { 0.0 } else { 4.0 }).child(
                            text(pretty_day)
                                .font(font_ui(11.0, 700.0))
                                .color(rgb(p.muted)),
                        ),
                    );
                } else {
                    feed = feed.child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(10.0)
                            .child(icon("calendar", 13.0, rgb(p.accent)))
                            .child(
                                text(day)
                                    .font(font_ui(11.5, 600.0))
                                    .color(rgb(p.accent)),
                            )
                            .child(el().grow(1.0).h(1.0).fill(divider)),
                    );
                }
                previous_day = day.to_owned();
            }

            let initials: String = post
                .author
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase();

            let av_size = if is_mobile { 34.0 } else { 42.0 };
            let avatar = if let Some(path) = post.author_image.as_ref()
                && let Some(img) = self.cached_image(path).filter(|i| i.size().is_some())
            {
                el().size(av_size, av_size)
                    .radius(r_pill())
                    .continuous_corners()
                    .clip_rounded(r_pill())
                    .shrink_by(0.0)
                    .pixels_fit(img.pixels(), SurfaceFit::Fill)
            } else {
                el().size(av_size, av_size)
                    .radius(r_pill())
                    .continuous_corners()
                    .fill(tint(p.accent, 0x26))
                    .center()
                    .shrink_by(0.0)
                    .child(
                        text(initials)
                            .font(font_ui(if is_mobile { 12.0 } else { 13.5 }, 700.0))
                            .color(rgb(p.accent)),
                    )
            };

            let time_label = date
                .split_once(' ')
                .map(|(_, t)| t)
                .unwrap_or(&date)
                .to_owned();
            let read_title = format!("{} — {}", post.author, date);
            let read_html = post.html.clone();
            let read_url = format!("/d2l/home/{course_id}");
            let body_text = if post.html.trim().is_empty() {
                post.text.clone()
            } else {
                strip_html_plain(&post.html)
            };

            if is_mobile {
                let compact_body = body_text
                    .split("\n\n")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                let mut card = col()
                    .key(format!("activity/{}", post.id))
                    .w_full()
                    .padding(14.0)
                    .gap(10.0)
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .hover_fill(rgb(p.raised))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| {
                        s.read_announcement(
                            read_title.clone(),
                            read_html.clone(),
                            read_url.clone(),
                        );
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
                                    .gap(10.0)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(avatar)
                                    .child(
                                        text(post.author.as_str())
                                            .font(font_ui(14.0, 600.0))
                                            .color(rgb(p.foreground))
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .truncate(),
                                    ),
                            )
                            .child(
                                text(time_label)
                                    .font(font_ui(11.5, 500.0))
                                    .color(rgb(p.muted))
                                    .shrink_by(0.0),
                            ),
                    );
                if !compact_body.is_empty() {
                    card = card.child(
                        text(compact_body)
                            .w_full()
                            .font(font_ui(13.5, 400.0).lh(20.0))
                            .color(tint(p.foreground, 0xe0))
                            .wrap()
                            .max_lines(5),
                    );
                }
                if !post.attachments.is_empty() {
                    let mut files = col().w_full().gap(6.0);
                    for (aix, att) in post.attachments.iter().enumerate() {
                        let (ic, color) = kind_icon_and_color(&att.kind);
                        let att_clone = att.clone();
                        files = files.child(motion::interactive(
                            row()
                                .key(format!("post-att/{ix}/{aix}"))
                                .w_full()
                                .px(11.0)
                                .py(8.5)
                                .items_center()
                                .gap(9.0)
                                .radius(r_md())
                                .continuous_corners()
                                .fill(tint(p.accent, 0x16))
                                .border(1.0, tint(p.accent, 0x30))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut RustZone| {
                                    s.open_activity_attachment(att_clone.clone());
                                })
                                .child(icon(ic, 15.0, rgb(color)))
                                .child(
                                    text(att.name.as_str())
                                        .font(font_ui(12.5, 500.0))
                                        .color(rgb(p.foreground))
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(icon("open", 13.0, rgb(p.accent))),
                        ));
                    }
                    card = card.child(files);
                }
                feed = feed.child(motion::interactive(card));
                continue;
            }

            let mut entry = col()
                .key(format!("activity/{}", post.id))
                .w_full()
                .pb(20.0)
                .gap(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], divider)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(12.0)
                        .child(avatar)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(post.author.as_str())
                                        .font(font_ui(14.5, 700.0))
                                        .color(rgb(p.foreground))
                                        .wrap(),
                                )
                                .child(caption(time_label)),
                        ),
                );

            let body_indent = if is_mobile { 0.0 } else { 54.0 };
            for para in body_text.split("\n\n").map(str::trim).filter(|s| !s.is_empty()) {
                entry = entry.child(
                    col().w_full().pl(body_indent).child(
                        text(para)
                            .w_full()
                            .font(font_ui(13.0, 400.0).lh(21.0))
                            .color(rgb(p.foreground))
                            .wrap()
                            .selectable(true),
                    ),
                );
            }

            if !post.attachments.is_empty() {
                let mut files = col().w_full().pl(body_indent).gap(6.0);
                for (aix, att) in post.attachments.iter().enumerate() {
                    let (ic, color) = kind_icon_and_color(&att.kind);
                    let att_clone = att.clone();
                    files = files.child(motion::interactive(
                        row()
                            .key(format!("post-att/{ix}/{aix}"))
                            .w_full()
                            .px(12.0)
                            .py(10.0)
                            .items_center()
                            .gap(10.0)
                            .radius(r_md())
                            .continuous_corners()
                            .fill(tint(p.accent, 0x14))
                            .border(1.0, tint(p.accent, 0x2a))
                            .hover_fill(tint(p.accent, 0x24))
                            .cursor(Cursor::Pointer)
                            .help("Open attachment in app")
                            .on_press(move |s: &mut RustZone| {
                                s.open_activity_attachment(att_clone.clone());
                            })
                            .child(icon(ic, 16.0, rgb(color)))
                            .child(
                                text(att.name.as_str())
                                    .font(font_ui(13.0, 500.0))
                                    .color(rgb(p.foreground))
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .wrap(),
                            )
                            .child(icon("open", 14.0, rgb(p.accent))),
                    ));
                }
                entry = entry.child(files);
            }

            entry = entry.child(
                row()
                    .w_full()
                    .pl(body_indent)
                    .justify_end()
                    .child(motion::interactive(
                        row()
                            .key(format!("read-post/{ix}"))
                            .px(8.0)
                            .py(4.0)
                            .items_center()
                            .gap(6.0)
                            .radius(r_sm())
                            .hover_fill(tint(p.foreground, 0x10))
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut RustZone| {
                                s.read_announcement(
                                    read_title.clone(),
                                    read_html.clone(),
                                    read_url.clone(),
                                );
                            })
                            .child(icon("book", 13.5, rgb(p.muted)))
                            .child(caption("Read post")),
                    )),
            );

            feed = feed.child(entry);
        }

        // Right rail: Course Deadlines + Course Announcements
        let has_side = !deadlines.is_empty() || !news.is_empty();
        let mut sidebar = if is_mobile {
            col().w_full().gap(22.0)
        } else {
            col().w(310.0).gap(24.0)
        };

        if !deadlines.is_empty() {
            let now = now_unix_secs();
            let mut active_dls = Vec::new();
            let mut done_dls = Vec::new();
            for dl in deadlines {
                let is_done = dl.submitted == Some(true) || dl.score.is_some();
                let is_past = dl.urgency(now) == DeadlineUrgency::Overdue;
                if is_done || is_past {
                    done_dls.push(dl);
                } else {
                    active_dls.push(dl);
                }
            }
            active_dls.sort_by(|a, b| a.due_date.cmp(&b.due_date));
            done_dls.sort_by(|a, b| b.due_date.cmp(&a.due_date));

            let render_dl_item = |key_prefix: &str, ix: usize, dl: &crate::api::Deadline| {
                let is_assignment = dl.kind == DeadlineKind::Assignment;
                let is_sub = dl.submitted == Some(true) || dl.score.is_some();
                let urgency = dl.urgency(now);
                let due = dl
                    .due_date
                    .as_deref()
                    .map(crate::views::feeds::format_compact_due)
                    .unwrap_or_else(|| "Undated".into());
                let cd = dl
                    .due_date
                    .as_deref()
                    .and_then(|iso| crate::views::feeds::format_relative_countdown(iso, now));
                let dl_id = dl.id;

                let status_el = if let Some(sc) = &dl.score {
                    let short_sc = sc.split(" (").next().unwrap_or(sc).to_owned();
                    row()
                        .px(7.0)
                        .py(2.0)
                        .items_center()
                        .gap(4.0)
                        .radius(r_pill())
                        .fill(tint(p.green, 0x22))
                        .help(sc.clone())
                        .child(icon("award", 11.0, rgb(p.green)))
                        .child(
                            text(short_sc)
                                .font(font_ui(11.0, 600.0))
                                .color(rgb(p.green)),
                        )
                } else if is_sub {
                    el().size(22.0, 22.0)
                        .center()
                        .radius(r_pill())
                        .fill(tint(p.green, 0x20))
                        .help("Submitted")
                        .child(icon("upload", 11.5, rgb(p.green)))
                } else if urgency == DeadlineUrgency::Overdue {
                    if dl.submitted == Some(false) {
                        el().size(22.0, 22.0)
                            .center()
                            .radius(r_pill())
                            .fill(tint(p.red, 0x20))
                            .help("Not submitted")
                            .child(icon("close", 11.5, rgb(p.red)))
                    } else {
                        icon("clock", 12.5, rgb(p.muted))
                    }
                } else if let Some(cd) = cd {
                    let c = if urgency == DeadlineUrgency::DueSoon {
                        p.yellow
                    } else {
                        p.blue
                    };
                    pill(cd, c)
                } else {
                    el()
                };

                motion::interactive(
                    row()
                        .key(format!("course-dl/{key_prefix}/{ix}"))
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .items_center()
                        .justify_between()
                        .gap(10.0)
                        .radius(r_sm())
                        .continuous_corners()
                        .hover_fill(tint(p.foreground, 0x10))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| {
                            if is_assignment {
                                s.open_assignment(course_id, dl_id, None);
                            } else {
                                s.open_quiz(course_id, dl_id);
                            }
                        })
                        .child(
                            row()
                                .items_center()
                                .gap(9.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(icon(
                                    if is_assignment {
                                        "file_text"
                                    } else {
                                        "clipboard-check"
                                    },
                                    13.5,
                                    rgb(p.muted),
                                ))
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(2.0)
                                        .child(
                                            text(dl.title.as_str())
                                                .font(font_ui(12.5, 500.0))
                                                .color(if is_sub {
                                                    tint(p.foreground, 0xc8)
                                                } else {
                                                    rgb(p.foreground)
                                                })
                                                .truncate(),
                                        )
                                        .child(
                                            row()
                                                .items_center()
                                                .gap(4.0)
                                                .child(icon("clock", 11.0, rgb(p.muted)))
                                                .child(caption(due)),
                                        ),
                                ),
                        )
                        .child(status_el),
                )
            };

            let mut dl_col = col()
                .w_full()
                .gap(6.0)
                .child(section_heading("calendar", "Deadlines"));

            if active_dls.is_empty() {
                dl_col = dl_col.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(4.0)
                        .items_center()
                        .child(caption("No upcoming deadlines")),
                );
            } else {
                for (ix, dl) in active_dls.iter().enumerate() {
                    dl_col = dl_col.child(render_dl_item("active", ix, dl));
                }
            }

            if !done_dls.is_empty() {
                let open = self.show_course_done_deadlines;
                dl_col = dl_col.child(motion::interactive(
                    row()
                        .key("course-dl/toggle-done")
                        .w_full()
                        .px(10.0)
                        .py(7.0)
                        .items_center()
                        .gap(7.0)
                        .radius(r_sm())
                        .hover_fill(tint(p.foreground, 0x0e))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut RustZone| {
                            s.show_course_done_deadlines = !s.show_course_done_deadlines;
                        })
                        .child(
                            icon("chevron", 12.5, rgb(p.muted))
                                .icon_rotation(if open {
                                    std::f32::consts::FRAC_PI_2
                                } else {
                                    0.0
                                })
                                .motion(motion::SNAPPY),
                        )
                        .child(icon("clock", 12.5, rgb(p.muted)))
                        .child(
                            text(format!("Past ({})", done_dls.len()))
                                .font(font_ui(12.0, 600.0))
                                .color(rgb(p.muted)),
                        ),
                ));
                if open {
                    for (ix, dl) in done_dls.iter().enumerate() {
                        dl_col = dl_col.child(render_dl_item("done", ix, dl));
                    }
                }
            }

            sidebar = sidebar.child(dl_col);
        }

        if !news.is_empty() {
            let mut news_col = col()
                .w_full()
                .gap(12.0)
                .child(section_heading("bell", "Announcements"));
            for (ix, item) in news.into_iter().take(6).enumerate() {
                let date = item
                    .start_date
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_default();
                let body: String = strip_html_plain(&item.body.html).chars().take(150).collect();
                let title = item.title.clone();
                let html = item.body.html.clone();
                let url = format!("/d2l/home/{course_id}");

                let mut card = col()
                    .key(format!("course-news/{ix}"))
                    .w_full()
                    .px(10.0)
                    .py(10.0)
                    .gap(5.0)
                    .radius(r_sm())
                    .continuous_corners()
                    .border_sides([0.0, 0.0, 1.0, 0.0], divider_subtle())
                    .hover_fill(tint(p.foreground, 0x10))
                    .cursor(Cursor::Pointer)
                    .help("Read announcement")
                    .on_press(move |s: &mut RustZone| {
                        s.read_announcement(title.clone(), html.clone(), url.clone());
                    })
                    .child(
                        row()
                            .w_full()
                            .items_start()
                            .justify_between()
                            .gap(8.0)
                            .child(
                                text(item.title.as_str())
                                    .font(font_ui(13.0, 600.0))
                                    .color(rgb(p.foreground))
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .wrap(),
                            )
                            .child(icon("open", 13.0, rgb(p.muted))),
                    )
                    .child(caption(date));

                if !body.trim().is_empty() {
                    card = card.child(
                        text(body)
                            .w_full()
                            .font(font_ui(12.0, 400.0))
                            .color(tint(p.foreground, 0xc0))
                            .wrap()
                            .max_lines(3),
                    );
                }
                news_col = news_col.child(motion::interactive(card));
            }
            sidebar = sidebar.child(news_col);
        }

        let layout = if is_mobile {
            let mut stacked = col()
                .w_full()
                .px(14.0)
                .pt(10.0)
                .pb(104.0)
                .gap(20.0)
                .child(feed);
            if has_side {
                stacked = stacked.child(sidebar);
            }
            stacked
        } else {
            let mut split = row()
                .w_full()
                .px(28.0)
                .py(22.0)
                .items_start()
                .gap(28.0)
                .child(feed);
            if has_side {
                split = split.child(sidebar);
            }
            split
        };

        self.attach_pull_to_refresh(
            col()
                .key("scroll/activity")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(layout),
        )
    }

    fn course_grades_list(&self, course_id: u64, is_mobile: bool) -> El {
        let p = palette();
        let mut list = col().w_full().gap(8.0);
        match self.grades_cache.get(&course_id) {
            Some(grades) if !grades.is_empty() => {
                for (ix, g) in grades.iter().enumerate() {
                    let score = g.display_score();
                    let color = match g.ratio() {
                        Some(r) if r >= 0.7 => p.green,
                        Some(r) if r >= 0.4 => p.yellow,
                        Some(_) => p.red,
                        None => p.muted,
                    };
                    let comment = g
                        .comments
                        .as_ref()
                        .map(|c| {
                            if !c.text.trim().is_empty() {
                                c.text.trim().to_owned()
                            } else {
                                crate::api::strip_html_plain(&c.html)
                            }
                        })
                        .filter(|s| !s.is_empty());

                    let mut card = col()
                        .key(format!("cgrade/{course_id}/{ix}"))
                        .w_full()
                        .px(16.0)
                        .py(12.0)
                        .gap(6.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(12.0)
                                .child(
                                    text(g.grade_object_name.as_str())
                                        .font(font_ui(13.5, 600.0))
                                        .color(rgb(p.foreground))
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(pill(score, color)),
                        );
                    if let Some(c) = comment {
                        card = card.child(
                            text(c)
                                .font(font_ui(12.5, 400.0))
                                .color(rgb(p.muted))
                                .wrap(),
                        );
                    }
                    list = list.child(card);
                }
            }
            _ => {
                list = list.child(
                    col()
                        .w_full()
                        .py(56.0)
                        .center()
                        .gap(8.0)
                        .child(icon("award", 28.0, rgb(p.muted)))
                        .child(caption("No grades published for this course yet.")),
                );
            }
        }

        self.attach_pull_to_refresh(
            col()
                .key("scroll/course-grades")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .px(if is_mobile { 14.0 } else { 24.0 })
                        .py(if is_mobile { 16.0 } else { 20.0 })
                        .child(list),
                ),
        )
    }

    fn course_quizzes_view(&self, course_id: u64, is_mobile: bool) -> El {
        let p = palette();
        let mut list = col().w_full().gap(10.0);

        if self.course_quizzes_loading.contains(&course_id)
            && !self.course_quizzes.contains_key(&course_id)
        {
            list = list.child(
                col()
                    .w_full()
                    .py(64.0)
                    .center()
                    .child(crate::ui::loading_state("spinner/quizzes", "Loading quizzes…")),
            );
        } else if let Some(items) = self.course_quizzes.get(&course_id)
            && !items.is_empty()
        {
            let mut active: Vec<&crate::quiz::QuizListItem> = Vec::new();
            let mut past: Vec<&crate::quiz::QuizListItem> = Vec::new();
            for item in items {
                match item.availability {
                    crate::quiz::QuizAvailability::Open
                    | crate::quiz::QuizAvailability::NotYetOpen => active.push(item),
                    _ => past.push(item),
                }
            }

            let render_quiz_row = |q: &crate::quiz::QuizListItem| {
                let qid = q.quiz_id;
                let (status_lbl, status_col) = match q.availability {
                    crate::quiz::QuizAvailability::Open => ("Open", p.green),
                    crate::quiz::QuizAvailability::NotYetOpen => ("Upcoming", p.yellow),
                    crate::quiz::QuizAvailability::Closed => ("Closed", p.muted),
                    crate::quiz::QuizAvailability::Inactive => ("Unavailable", p.muted),
                    crate::quiz::QuizAvailability::NoAttemptsLeft => ("Completed", p.muted),
                };
                let attempts_str = if q.unlimited_attempts {
                    "∞".into()
                } else {
                    q.attempts_allowed.unwrap_or(1).to_string()
                };
                let mut meta = row().items_center().gap(14.0).flex_wrap();
                if let Some(due) = q.due_date.as_deref() {
                    meta = meta.child(
                        row()
                            .items_center()
                            .gap(5.0)
                            .child(icon("calendar", 12.0, rgb(p.yellow)))
                            .child(caption(format_iso_short(due))),
                    );
                } else if let Some(end) = q.end_date.as_deref() {
                    meta = meta.child(
                        row()
                            .items_center()
                            .gap(5.0)
                            .child(icon("calendar", 12.0, rgb(p.muted)))
                            .child(caption(format_iso_short(end))),
                    );
                }
                if let Some(mins) = q.time_limit_minutes {
                    meta = meta.child(
                        row()
                            .items_center()
                            .gap(5.0)
                            .child(icon("clock", 12.0, rgb(p.muted)))
                            .child(caption(format!("{mins}m"))),
                    );
                }
                meta = meta.child(
                    row()
                        .items_center()
                        .gap(5.0)
                        .child(icon("layers", 12.0, rgb(p.muted)))
                        .child(caption(attempts_str)),
                );

                motion::interactive(
                    row()
                        .key(format!("course-quiz/{qid}"))
                        .w_full()
                        .px(16.0)
                        .py(13.0)
                        .items_center()
                        .justify_between()
                        .gap(12.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .hover_fill(rgb(p.raised))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.open_quiz(course_id, qid))
                        .child(
                            row()
                                .items_center()
                                .gap(12.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(icon("clipboard-check", 16.0, rgb(status_col)))
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(4.0)
                                        .child(
                                            text(q.name.as_str())
                                                .w_full()
                                                .font(font_ui(13.5, 600.0))
                                                .color(rgb(p.foreground))
                                                .wrap(),
                                        )
                                        .child(meta),
                                ),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(8.0)
                                .child(if q.requires_password {
                                    icon("lock", 13.0, rgb(p.muted))
                                } else {
                                    el()
                                })
                                .child(pill(status_lbl, status_col)),
                        ),
                )
            };

            let has_active = !active.is_empty();
            if has_active {
                list = list.child(caption(format!("Active ({})", active.len())));
                for q in active {
                    list = list.child(render_quiz_row(q));
                }
            }
            if !past.is_empty() {
                list = list.child(
                    col()
                        .w_full()
                        .pt(if has_active { 8.0 } else { 0.0 })
                        .child(caption(format!("Past Quizzes ({})", past.len()))),
                );
                for q in past {
                    list = list.child(render_quiz_row(q));
                }
            }
        } else {
            list = list.child(
                col()
                    .w_full()
                    .py(56.0)
                    .center()
                    .gap(8.0)
                    .child(icon("clipboard-check", 28.0, rgb(p.muted)))
                    .child(caption("No quizzes in this course.")),
            );
        }

        self.attach_pull_to_refresh(
            col()
                .key("scroll/course-quizzes")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .px(if is_mobile { 14.0 } else { 24.0 })
                        .py(if is_mobile { 16.0 } else { 20.0 })
                        .child(list),
                ),
        )
    }
}
