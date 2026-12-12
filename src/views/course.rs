//! Course detail shell: animated tabs (Content, Activity, Files, Grades), offline sync, and Files/Activity/Grades tabs.
use crate::{
    CourseTab, RustZone,
    api::{
        DeadlineKind, DeadlineUrgency, format_iso_short, now_unix_secs, strip_html_plain,
        today_local_ymd,
    },
    cache::ResourceViewMode,
    motion,
    theme::palette,
    ui::{
        button, button_icon, caption, contrast_text, divider_subtle, font_mono, font_ui,
        glass_circle_button, glass_pill_button, glass_tokens, icon, icon_button, icon_control,
        pill, r_lg, r_md, r_pill, r_sm, rgb, scroll_spec, tint,
    },
    views::{
        display_file_title, feeds::format_compact_due, kind_icon_and_color, topic_icon_and_color,
    },
};
use rune::{Cursor, El, SurfaceFit, col, el, row, text};
use std::sync::Arc;

impl RustZone {
    pub fn course_view(&self, is_mobile: bool, viewport_w: f32) -> El {
        let p = palette();
        let Some(course) = &self.course else {
            return col()
                .w_full()
                .h_full()
                .center()
                .child(caption("No course selected"));
        };
        let course_id = course.id;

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
                    icon_button("course/web", "external", "Open in LearningZone").on_press(
                        move |s: &mut RustZone| {
                            s.open_url(&format!("/d2l/home/{course_id}"));
                        },
                    ),
                )
        };

        let is_syncing = self
            .course_sync
            .as_ref()
            .is_some_and(|s| s.course_id == course_id);

        let tab_bar = if is_mobile && is_syncing {
            Some(
                row()
                    .key("course/tabbar")
                    .w_full()
                    .px(14.0)
                    .py(6.0)
                    .items_center()
                    .justify_between()
                    .child(sync_control),
            )
        } else {
            None
        };

        let (tab_key, tab_body) = match self.course_tab {
            CourseTab::Teaching(tab) => (
                match tab {
                    crate::lecturer_manage::ManageTab::Create => "course-tab/create",
                    crate::lecturer_manage::ManageTab::Items => "course-tab/manage",
                    crate::lecturer_manage::ManageTab::Marking => "course-tab/marking",
                    crate::lecturer_manage::ManageTab::Classlist => "course-tab/classlist",
                },
                self.lecturer_page(viewport_w),
            ),
            CourseTab::Content => {
                if self.has_teaching_access(course_id)
                    && self.lecturer.content_mode != crate::lecturer::ContentMode::Browse
                {
                    (
                        "course-tab/content-editor",
                        if self.lecturer.content_mode == crate::lecturer::ContentMode::Upload {
                            self.content_upload_page(viewport_w)
                        } else {
                            self.lecturer_page(viewport_w)
                        },
                    )
                } else {
                    (
                        "course-tab/content",
                        self.content_browser_view(is_mobile, viewport_w),
                    )
                }
            }
            CourseTab::Activity => (
                "course-tab/activity",
                self.course_activity_view(course_id, is_mobile),
            ),
            CourseTab::Files => (
                "course-tab/files",
                self.course_files_view(course_id, is_mobile, viewport_w),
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

        let mut root = col().w_full().grow(1.0).min_h(0.0);
        if let Some(tb) = tab_bar {
            root = root.child(tb);
        }
        root.child(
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

    fn course_files_view(&self, course_id: u64, is_mobile: bool, viewport_w: f32) -> El {
        let p = palette();

        let kind_label = |k: &str| -> String {
            match k {
                "ASSIGNMENT" => "Assignment".to_owned(),
                "LINK" => "Link".to_owned(),
                other => other.to_owned(),
            }
        };
        let display_title = |r: &crate::ResourceRow| -> String {
            display_file_title(&r.title, &r.kind, r.topic.file())
        };

        let mut filters = row().items_center().gap(6.0).flex_wrap();
        let all_on = self.resource_filter.is_none();
        filters = filters.child(motion::interactive(
            el().key("files/filter-all")
                .px(11.0)
                .py(5.0)
                .radius(r_pill())
                .continuous_corners()
                .fill(if all_on { rgb(p.accent) } else { rgb(p.panel) })
                .border(
                    1.0,
                    if all_on {
                        rgb(p.accent)
                    } else {
                        divider_subtle()
                    },
                )
                .hover_fill(if all_on { rgb(p.accent) } else { rgb(p.raised) })
                .motion(motion::SNAPPY)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut RustZone| {
                    s.resource_filter = None;
                    s.rebuild_rows();
                })
                .child(
                    text("All")
                        .font(font_ui(11.5, if all_on { 600.0 } else { 500.0 }))
                        .color(if all_on {
                            contrast_text(p.accent)
                        } else {
                            rgb(p.muted)
                        }),
                ),
        ));
        for kind in &self.available_kinds {
            let active = self.resource_filter.as_deref() == Some(kind.as_str());
            let k = kind.clone();
            filters = filters.child(motion::interactive(
                el().key(format!("files/filter-{kind}"))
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
                            divider_subtle()
                        },
                    )
                    .hover_fill(if active { rgb(p.accent) } else { rgb(p.raised) })
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| {
                        s.resource_filter = Some(k.clone());
                        s.rebuild_rows();
                    })
                    .child(
                        text(kind_label(kind))
                            .font(font_ui(11.5, if active { 600.0 } else { 500.0 }))
                            .color(if active {
                                contrast_text(p.accent)
                            } else {
                                rgb(p.muted)
                            }),
                    ),
            ));
        }

        let mode_btn = |key: &str, ic: &str, hint: &str, target: ResourceViewMode| {
            let active = self.state.resource_view_mode == target;
            motion::interactive(
                el().key(key)
                    .size(28.0, 26.0)
                    .center()
                    .radius(r_sm())
                    .continuous_corners()
                    .fill(if active {
                        tint(p.accent, 0x26)
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .hover_fill(if active {
                        tint(p.accent, 0x32)
                    } else {
                        rgb(p.raised)
                    })
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .help(hint)
                    .on_press(move |s: &mut RustZone| {
                        s.state.resource_view_mode = target;
                        s.state.save();
                    })
                    .child(icon(
                        ic,
                        13.5,
                        if active { rgb(p.accent) } else { rgb(p.muted) },
                    )),
            )
        };

        let mode_switcher = row()
            .padding(3.0)
            .gap(2.0)
            .items_center()
            .radius(r_md())
            .continuous_corners()
            .fill(rgb(p.panel))
            .border(1.0, divider_subtle())
            .child(mode_btn(
                "files/mode-list",
                "list",
                "Grouped list view",
                ResourceViewMode::List,
            ))
            .child(mode_btn(
                "files/mode-compact",
                "compact",
                "Compact list view",
                ResourceViewMode::Compact,
            ))
            .child(mode_btn(
                "files/mode-grid",
                "grid",
                "Grid card view",
                ResourceViewMode::Grid,
            ));

        let action_controls = row()
            .items_center()
            .gap(8.0)
            .shrink_by(0.0)
            .child(mode_switcher)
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
                button_icon("files/download-all", "download", "Download all")
                    .on_press(|s: &mut RustZone| s.download_visible_resources()),
            );

        let controls = if is_mobile {
            let (glass_fill, glass_rim, glass_shadow) = glass_tokens();
            let filter_label = self.resource_filter.as_deref().unwrap_or("All").to_owned();
            let control_w = ((viewport_w - 32.0 - 36.0 - 16.0) / 2.0).max(64.0);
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
                            .min_w(0.0)
                            .truncate()
                            .font(font_ui(12.0, 600.0))
                            .color(if filter_active {
                                rgb(p.accent)
                            } else {
                                rgb(p.foreground)
                            }),
                    ),
            );

            let filter_pill = filter_pill.max_w(control_w).min_w(0.0).shrink();
            let sort_pill =
                glass_pill_button("files/sort", "sort", self.state.resource_sort.label())
                    .max_w(control_w)
                    .on_press(|s: &mut RustZone| {
                        s.state.resource_sort = s.state.resource_sort.next();
                        s.state.save();
                        s.rebuild_rows();
                    });

            let dl_all_btn = glass_circle_button("files/download-all", "download", "Download all")
                .on_press(|s: &mut RustZone| s.download_visible_resources());

            row()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .min_w(0.0)
                        .grow(1.0)
                        .flex_wrap()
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
                        .on_secondary_press_local(crate::context_menu::topic_handler(
                            course_id,
                            Arc::clone(&r.topic),
                        ))
                        .has_popup(rune::HasPopup::Menu)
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
                                    text("…").font(font_mono(11.0, 600.0)).color(rgb(p.yellow))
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
        } else if self.state.resource_view_mode == ResourceViewMode::Grid {
            let cols = 4usize;
            let mut grid = col().w_full().gap(12.0);
            for chunk in self.rows.chunks(cols) {
                let mut r_row = row().w_full().gap(12.0);
                for r in chunk {
                    let (ic, color) = topic_icon_and_color(&r.topic, &r.kind);
                    let topic_open = Arc::clone(&r.topic);
                    let topic_dl = Arc::clone(&r.topic);
                    let tid = r.topic.topic_id;
                    let title_note = r.title.clone();
                    let is_dl = self.downloading.contains(&tid);
                    let is_cached = r.is_cached;
                    let is_pinned = self.state.is_topic_pinned(course_id, tid);
                    let folder_short = r
                        .folder
                        .rsplit('/')
                        .next()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Course files")
                        .to_owned();

                    let topic_copy = Arc::clone(&r.topic);
                    let is_file = r.topic.file();
                    let pin_btn = icon_control(
                        format!("file-pin/{tid}"),
                        if is_pinned {
                            "Unpin"
                        } else {
                            "Pin to dashboard"
                        },
                        icon(
                            if is_pinned { "star_filled" } else { "star" },
                            15.0,
                            if is_pinned {
                                rgb(p.yellow)
                            } else {
                                rgb(p.muted)
                            },
                        ),
                    )
                    .on_press(move |s: &mut RustZone| s.toggle_pin_topic_ui(course_id, tid));
                    let note_btn = icon_button(format!("file-note/{tid}"), "file_text", "Notes")
                        .on_press(move |s: &mut RustZone| {
                            s.open_note_editor(course_id, tid, title_note.clone());
                        });
                    let copy_btn = if is_file {
                        icon_button(
                            format!("file-copy/{tid}"),
                            "copy",
                            "Copy file to clipboard (y)",
                        )
                        .on_press(move |s: &mut RustZone| {
                            s.yank_topic_file(Arc::clone(&topic_copy));
                        })
                    } else {
                        el()
                    };
                    let dl_btn = icon_button(
                        format!("file-dl/{tid}"),
                        if is_cached { "folder_open" } else { "download" },
                        if is_cached {
                            "Show in folder"
                        } else {
                            "Download"
                        },
                    )
                    .on_press(move |s: &mut RustZone| {
                        s.resource(Arc::clone(&topic_dl), false, is_cached);
                    });

                    let card = motion::interactive(
                        col()
                            .key(format!("file-grid/{tid}"))
                            .on_secondary_press_local(crate::context_menu::topic_handler(
                                course_id,
                                Arc::clone(&r.topic),
                            ))
                            .has_popup(rune::HasPopup::Menu)
                            .grow(1.0)
                            .min_w(0.0)
                            .padding(14.0)
                            .gap(10.0)
                            .radius(r_lg())
                            .continuous_corners()
                            .fill(rgb(p.panel))
                            .border(1.0, divider_subtle())
                            .hover_fill(rgb(p.raised))
                            .hover_border(tint(color, 0x55))
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut RustZone| s.open_topic(Arc::clone(&topic_open)))
                            .child(
                                row()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .gap(8.0)
                                    .child(
                                        el().size(36.0, 36.0)
                                            .radius(r_md())
                                            .continuous_corners()
                                            .fill(tint(color, 0x1e))
                                            .border(1.0, tint(color, 0x38))
                                            .center()
                                            .shrink_by(0.0)
                                            .child(icon(ic, 17.0, rgb(color))),
                                    )
                                    .child(
                                        row()
                                            .items_center()
                                            .gap(5.0)
                                            .child(if !is_file {
                                                pill(kind_label(&r.kind), color)
                                            } else {
                                                el()
                                            })
                                            .child(if is_dl {
                                                pill("…", p.yellow)
                                            } else if is_cached {
                                                el().size(20.0, 20.0)
                                                    .radius(10.0)
                                                    .fill(tint(p.green, 0x22))
                                                    .center()
                                                    .help("Cached offline")
                                                    .child(icon("check", 11.0, rgb(p.green)))
                                            } else {
                                                el()
                                            }),
                                    ),
                            )
                            .child(
                                col()
                                    .w_full()
                                    .grow(1.0)
                                    .gap(3.0)
                                    .child(
                                        text(display_title(r))
                                            .w_full()
                                            .font(font_ui(13.0, 600.0).lh(18.5))
                                            .color(rgb(p.foreground))
                                            .wrap()
                                            .max_lines(2),
                                    )
                                    .child(
                                        text(folder_short)
                                            .w_full()
                                            .font(font_ui(11.5, 400.0))
                                            .color(rgb(p.muted))
                                            .truncate(),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .pt(6.0)
                                    .items_center()
                                    .justify_end()
                                    .gap(4.0)
                                    .border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle())
                                    .child(pin_btn)
                                    .child(note_btn)
                                    .child(copy_btn)
                                    .child(dl_btn),
                            ),
                    );
                    r_row = r_row.child(card);
                }
                for _ in chunk.len()..cols {
                    r_row = r_row.child(el().grow(1.0).min_w(0.0));
                }
                grid = grid.child(r_row);
            }
            body = body.child(grid);
        } else if self.state.resource_view_mode == ResourceViewMode::Compact {
            let mut card = col()
                .w_full()
                .radius(r_lg())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .clip_rounded(r_lg());
            for (ix, r) in self.rows.iter().enumerate() {
                let (ic, color) = topic_icon_and_color(&r.topic, &r.kind);
                let topic_open = Arc::clone(&r.topic);
                let topic_dl = Arc::clone(&r.topic);
                let tid = r.topic.topic_id;
                let title_note = r.title.clone();
                let is_dl = self.downloading.contains(&tid);
                let is_cached = r.is_cached;
                let is_pinned = self.state.is_topic_pinned(course_id, tid);
                let folder_short = r
                    .folder
                    .rsplit('/')
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("")
                    .to_owned();

                let topic_copy = Arc::clone(&r.topic);
                let is_file = r.topic.file();
                let pin_btn = icon_control(
                    format!("file-pin/{tid}"),
                    if is_pinned {
                        "Unpin"
                    } else {
                        "Pin to dashboard"
                    },
                    icon(
                        if is_pinned { "star_filled" } else { "star" },
                        14.5,
                        if is_pinned {
                            rgb(p.yellow)
                        } else {
                            rgb(p.muted)
                        },
                    ),
                )
                .on_press(move |s: &mut RustZone| s.toggle_pin_topic_ui(course_id, tid));
                let note_btn = icon_button(format!("file-note/{tid}"), "file_text", "Notes")
                    .on_press(move |s: &mut RustZone| {
                        s.open_note_editor(course_id, tid, title_note.clone());
                    });
                let copy_btn = if is_file {
                    icon_button(
                        format!("file-copy/{tid}"),
                        "copy",
                        "Copy file to clipboard (y)",
                    )
                    .on_press(move |s: &mut RustZone| {
                        s.yank_topic_file(Arc::clone(&topic_copy));
                    })
                } else {
                    el()
                };
                let dl_btn = icon_button(
                    format!("file-dl/{tid}"),
                    if is_cached { "folder_open" } else { "download" },
                    if is_cached {
                        "Show in folder"
                    } else {
                        "Download"
                    },
                )
                .on_press(move |s: &mut RustZone| {
                    s.resource(Arc::clone(&topic_dl), false, is_cached);
                });

                let mut item_row = row()
                    .key(format!("file-row/{tid}"))
                    .on_secondary_press_local(crate::context_menu::topic_handler(
                        course_id,
                        Arc::clone(&r.topic),
                    ))
                    .has_popup(rune::HasPopup::Menu)
                    .w_full()
                    .px(14.0)
                    .py(8.5)
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .hover_fill(rgb(p.raised))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.open_topic(Arc::clone(&topic_open)))
                    .child(
                        row()
                            .items_center()
                            .gap(10.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                el().size(26.0, 26.0)
                                    .radius(r_sm())
                                    .continuous_corners()
                                    .fill(tint(color, 0x1e))
                                    .center()
                                    .shrink_by(0.0)
                                    .child(icon(ic, 13.5, rgb(color))),
                            )
                            .child(
                                text(display_title(r))
                                    .font(font_ui(13.0, 500.0))
                                    .color(rgb(p.foreground))
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .truncate(),
                            ),
                    )
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .shrink_by(0.0)
                            .child(if !folder_short.is_empty() {
                                el().max_w(200.0).child(
                                    text(folder_short)
                                        .font(font_ui(11.5, 400.0))
                                        .color(rgb(p.muted))
                                        .truncate(),
                                )
                            } else {
                                el()
                            })
                            .child(if !is_file {
                                pill(kind_label(&r.kind), color)
                            } else {
                                el()
                            })
                            .child(if is_dl {
                                pill("Downloading…", p.yellow)
                            } else if is_cached {
                                el().size(20.0, 20.0)
                                    .radius(10.0)
                                    .fill(tint(p.green, 0x22))
                                    .center()
                                    .help("Cached offline")
                                    .child(icon("check", 11.0, rgb(p.green)))
                            } else {
                                el()
                            })
                            .child(pin_btn)
                            .child(note_btn)
                            .child(copy_btn)
                            .child(dl_btn),
                    );
                if ix > 0 {
                    item_row = item_row.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                }
                card = card.child(motion::interactive(item_row));
            }
            body = body.child(card);
        } else {
            // Clean single-line grouped list: merge all rows per folder so sections never split,
            // show breadcrumb context once in each section header, and keep rows crisp and single-line.
            let mut folder_groups: Vec<(String, String, String, Vec<&crate::ResourceRow>)> =
                Vec::new();
            for r in &self.rows {
                let key = r.folder.trim().to_owned();
                if let Some(existing) = folder_groups.iter_mut().find(|g| g.0 == key) {
                    existing.3.push(r);
                } else {
                    let segments: Vec<&str> = key
                        .split('/')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .collect();
                    let title = segments
                        .last()
                        .copied()
                        .unwrap_or("Course Files")
                        .to_owned();
                    let parent = if segments.len() > 1 {
                        // Show up to the last two parent segments for concise orientation.
                        let start = segments.len().saturating_sub(3);
                        segments[start..segments.len() - 1].join(" / ")
                    } else {
                        String::new()
                    };
                    folder_groups.push((key, title, parent, vec![r]));
                }
            }
            let mut groups_col = col().w_full().gap(18.0);
            for (_key, folder_title, folder_parent, group_rows) in folder_groups {
                let mut hdr_left = row().items_center().gap(8.0).grow(1.0).min_w(0.0).child(
                    text(folder_title)
                        .font(font_ui(12.5, 600.0))
                        .color(rgb(p.foreground))
                        .truncate(),
                );
                if !folder_parent.is_empty() {
                    hdr_left = hdr_left.child(
                        text(folder_parent)
                            .font(font_ui(11.5, 400.0))
                            .color(rgb(p.muted))
                            .truncate(),
                    );
                }
                let hdr = row()
                    .w_full()
                    .px(4.0)
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .child(hdr_left)
                    .child(caption(format!("{}", group_rows.len())));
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
                    let title_note = r.title.clone();
                    let is_dl = self.downloading.contains(&tid);
                    let is_cached = r.is_cached;
                    let is_pinned = self.state.is_topic_pinned(course_id, tid);

                    let topic_copy = Arc::clone(&r.topic);
                    let is_file = r.topic.file();
                    let pin_btn = icon_control(
                        format!("file-pin/{tid}"),
                        if is_pinned {
                            "Unpin"
                        } else {
                            "Pin to dashboard"
                        },
                        icon(
                            if is_pinned { "star_filled" } else { "star" },
                            14.5,
                            if is_pinned {
                                rgb(p.yellow)
                            } else {
                                rgb(p.muted)
                            },
                        ),
                    )
                    .on_press(move |s: &mut RustZone| s.toggle_pin_topic_ui(course_id, tid));
                    let note_btn = icon_button(format!("file-note/{tid}"), "file_text", "Notes")
                        .on_press(move |s: &mut RustZone| {
                            s.open_note_editor(course_id, tid, title_note.clone());
                        });
                    let copy_btn = if is_file {
                        icon_button(
                            format!("file-copy/{tid}"),
                            "copy",
                            "Copy file to clipboard (y)",
                        )
                        .on_press(move |s: &mut RustZone| {
                            s.yank_topic_file(Arc::clone(&topic_copy));
                        })
                    } else {
                        el()
                    };
                    let dl_btn = icon_button(
                        format!("file-dl/{tid}"),
                        if is_cached { "folder_open" } else { "download" },
                        if is_cached {
                            "Show in folder"
                        } else {
                            "Download"
                        },
                    )
                    .on_press(move |s: &mut RustZone| {
                        s.resource(Arc::clone(&topic_dl), false, is_cached);
                    });

                    let mut item_row = row()
                        .key(format!("file-row/{tid}"))
                        .on_secondary_press_local(crate::context_menu::topic_handler(
                            course_id,
                            Arc::clone(&r.topic),
                        ))
                        .has_popup(rune::HasPopup::Menu)
                        .w_full()
                        .px(14.0)
                        .py(9.0)
                        .items_center()
                        .justify_between()
                        .gap(12.0)
                        .hover_fill(rgb(p.raised))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.open_topic(Arc::clone(&topic_open)))
                        .child(
                            row()
                                .items_center()
                                .gap(11.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    el().size(28.0, 28.0)
                                        .radius(r_sm())
                                        .continuous_corners()
                                        .fill(tint(color, 0x1e))
                                        .border(1.0, tint(color, 0x32))
                                        .center()
                                        .shrink_by(0.0)
                                        .child(icon(ic, 14.0, rgb(color))),
                                )
                                .child(
                                    text(display_title(r))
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
                                .child(if !is_file {
                                    pill(kind_label(&r.kind), color)
                                } else {
                                    el()
                                })
                                .child(if is_dl {
                                    pill("Downloading…", p.yellow)
                                } else if is_cached {
                                    el().size(20.0, 20.0)
                                        .radius(10.0)
                                        .fill(tint(p.green, 0x22))
                                        .center()
                                        .help("Cached offline")
                                        .child(icon("check", 11.0, rgb(p.green)))
                                } else {
                                    el()
                                })
                                .child(pin_btn)
                                .child(note_btn)
                                .child(copy_btn)
                                .child(dl_btn),
                        );
                    if ix > 0 {
                        item_row = item_row.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                    }
                    card = card.child(motion::interactive(item_row));
                }
                groups_col = groups_col.child(col().w_full().gap(6.0).child(hdr).child(card));
            }
            body = body.child(groups_col);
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
                        .pb(104.0)
                        .gap(14.0)
                        .child(controls)
                        .child(body),
                ),
        )
    }

    fn course_activity_view(&self, course_id: u64, is_mobile: bool) -> El {
        let p = palette();
        let posts = self
            .activity_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default();
        let deadlines = self
            .deadlines_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default();
        let news: Vec<_> = self
            .news_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|n| !n.is_hidden)
            .collect();
        let now = now_unix_secs();

        // Partition deadlines into upcoming vs past/done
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

        let (today_y, today_m, today_d) = today_local_ymd();
        let today_iso = format!("{today_y:04}-{today_m:02}-{today_d:02}");

        let format_day_label = |iso_opt: Option<&str>, fallback: &str| -> String {
            if fallback == today_iso {
                return "TODAY".to_owned();
            }
            iso_opt
                .map(format_compact_due)
                .map(|s| s.split(',').next().unwrap_or(&s).trim().to_uppercase())
                .unwrap_or_else(|| fallback.to_owned())
        };

        // Left column: Activity feed with human date headers and elevated post cards
        let mut feed = if is_mobile {
            col().w_full().min_w(0.0).gap(14.0)
        } else {
            col().grow(1.0).min_w(0.0).gap(14.0)
        };
        if posts.is_empty() {
            feed = feed.child(if self.loading || self.fetches.contains((course_id, crate::fetch::Resource::Activity)) {
                col()
                    .w_full()
                    .py(56.0)
                    .center()
                    .child(crate::ui::loading_state(
                        "spinner/activity",
                        "Loading posts…",
                    ))
            } else {
                col()
                    .w_full()
                    .py(48.0)
                    .center()
                    .gap(8.0)
                    .radius(r_lg())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .child(icon("bell", 24.0, rgb(p.muted)))
                    .child(caption("No posts to show."))
            });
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
                let pretty_day = format_day_label(post.published.as_deref(), day);
                let is_today_grp = day == today_iso;
                feed = feed.child(
                    row()
                        .w_full()
                        .pl(4.0)
                        .pt(if ix == 0 { 0.0 } else { 6.0 })
                        .items_center()
                        .gap(8.0)
                        .child(text(pretty_day).font(font_ui(11.0, 700.0)).color(
                            if is_today_grp {
                                rgb(p.accent)
                            } else {
                                rgb(p.muted)
                            },
                        )),
                );
                previous_day = day.to_owned();
            }

            let initials: String = post
                .author
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase();

            let av_size = if is_mobile { 34.0 } else { 36.0 };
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
                            .font(font_ui(if is_mobile { 12.0 } else { 12.5 }, 700.0))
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

            // Desktop: Clean elevated card with header actions, comfortable reading measure, and attachment rows
            let mut card = col()
                .key(format!("activity/{}", post.id))
                .w_full()
                .padding(18.0)
                .gap(12.0)
                .radius(r_lg())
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
                            row()
                                .items_center()
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(avatar)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(1.0)
                                        .child(
                                            text(post.author.as_str())
                                                .font(font_ui(14.0, 600.0))
                                                .color(rgb(p.foreground))
                                                .truncate(),
                                        )
                                        .child(caption(time_label)),
                                ),
                        )
                        .child(motion::interactive(
                            row()
                                .key(format!("read-post/{ix}"))
                                .px(10.0)
                                .py(5.0)
                                .items_center()
                                .gap(6.0)
                                .radius(r_sm())
                                .fill(tint(p.foreground, 0x08))
                                .hover_fill(tint(p.foreground, 0x14))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut RustZone| {
                                    s.read_announcement(
                                        read_title.clone(),
                                        read_html.clone(),
                                        read_url.clone(),
                                    );
                                })
                                .child(icon("book", 12.5, rgb(p.muted)))
                                .child(text("Open").font(font_ui(11.5, 500.0)).color(rgb(p.muted))),
                        )),
                );

            let paras: Vec<&str> = body_text
                .split("\n\n")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if !paras.is_empty() {
                let mut body_col = col().w_full().gap(9.0);
                for para in paras {
                    body_col = body_col.child(
                        text(para)
                            .w_full()
                            .font(font_ui(13.5, 400.0).lh(21.5))
                            .color(tint(p.foreground, 0xe8))
                            .wrap()
                            .selectable(true),
                    );
                }
                card = card.child(body_col);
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
                            .px(12.0)
                            .py(9.0)
                            .items_center()
                            .gap(10.0)
                            .radius(r_md())
                            .continuous_corners()
                            .fill(tint(p.accent, 0x12))
                            .border(1.0, tint(p.accent, 0x2e))
                            .hover_fill(tint(p.accent, 0x22))
                            .cursor(Cursor::Pointer)
                            .help("Open attachment in app")
                            .on_press(move |s: &mut RustZone| {
                                s.open_activity_attachment(att_clone.clone());
                            })
                            .child(icon(ic, 15.5, rgb(color)))
                            .child(
                                text(att.name.as_str())
                                    .font(font_ui(13.0, 500.0))
                                    .color(rgb(p.foreground))
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .truncate(),
                            )
                            .child(icon("open", 13.5, rgb(p.accent))),
                    ));
                }
                card = card.child(files);
            }

            feed = feed.child(card);
        }

        // Right rail: Carded Deadlines + Carded Announcements
        let has_side = !active_dls.is_empty() || !done_dls.is_empty() || !news.is_empty();
        let mut sidebar = if is_mobile {
            col().w_full().gap(16.0)
        } else {
            col().w(340.0).shrink_by(0.0).gap(16.0)
        };

        if !active_dls.is_empty() || !done_dls.is_empty() {
            let render_dl_item =
                |key_prefix: &str, ix: usize, dl: &crate::api::Deadline, top_border: bool| {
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

                    let mut r = row()
                        .key(format!("course-dl/{key_prefix}/{ix}"))
                        .w_full()
                        .px(14.0)
                        .py(11.0)
                        .items_center()
                        .justify_between()
                        .gap(10.0)
                        .hover_fill(rgb(p.raised))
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
                                .gap(10.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(icon(
                                    if is_assignment {
                                        "file_text"
                                    } else {
                                        "clipboard-check"
                                    },
                                    14.0,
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
                                            text(due)
                                                .font(font_ui(11.0, 400.0))
                                                .color(rgb(p.muted))
                                                .truncate(),
                                        ),
                                ),
                        )
                        .child(status_el.shrink_by(0.0));
                    if top_border {
                        r = r.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                    }
                    motion::interactive(r)
                };

            let mut dl_card = col()
                .w_full()
                .radius(r_lg())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .clip_rounded(r_lg())
                .child(
                    row()
                        .w_full()
                        .px(14.0)
                        .py(12.0)
                        .items_center()
                        .justify_between()
                        .border_sides([0.0, 0.0, 1.0, 0.0], divider_subtle())
                        .child(
                            row()
                                .items_center()
                                .gap(8.0)
                                .child(icon("calendar", 14.0, rgb(p.accent)))
                                .child(
                                    text("Deadlines")
                                        .font(font_ui(13.5, 700.0))
                                        .color(rgb(p.foreground)),
                                ),
                        )
                        .child(if !active_dls.is_empty() {
                            pill(format!("{}", active_dls.len()), p.accent)
                        } else {
                            el()
                        }),
                );

            if active_dls.is_empty() {
                dl_card = dl_card.child(
                    row()
                        .w_full()
                        .px(14.0)
                        .py(12.0)
                        .items_center()
                        .gap(8.0)
                        .child(icon("check", 13.5, rgb(p.green)))
                        .child(caption("No upcoming deadlines")),
                );
            } else {
                for (ix, dl) in active_dls.iter().enumerate() {
                    dl_card = dl_card.child(render_dl_item("active", ix, dl, ix > 0));
                }
            }

            if !done_dls.is_empty() {
                let open = self.show_course_done_deadlines;
                dl_card = dl_card.child(motion::interactive(
                    row()
                        .key("course-dl/toggle-done")
                        .w_full()
                        .px(14.0)
                        .py(10.0)
                        .items_center()
                        .gap(7.0)
                        .border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle())
                        .hover_fill(rgb(p.raised))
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
                        .child(
                            text(format!("Past ({})", done_dls.len()))
                                .font(font_ui(12.0, 600.0))
                                .color(rgb(p.muted)),
                        ),
                ));
                if open {
                    for (ix, dl) in done_dls.iter().enumerate() {
                        dl_card = dl_card.child(render_dl_item("done", ix, dl, true));
                    }
                }
            }

            sidebar = sidebar.child(dl_card);
        }

        if !news.is_empty() {
            let mut news_card = col()
                .w_full()
                .radius(r_lg())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .clip_rounded(r_lg())
                .child(
                    row()
                        .w_full()
                        .px(14.0)
                        .py(12.0)
                        .items_center()
                        .gap(8.0)
                        .border_sides([0.0, 0.0, 1.0, 0.0], divider_subtle())
                        .child(icon("bell", 14.0, rgb(p.accent)))
                        .child(
                            text("Announcements")
                                .font(font_ui(13.5, 700.0))
                                .color(rgb(p.foreground)),
                        ),
                );
            for (ix, item) in news.into_iter().take(6).enumerate() {
                let date = item
                    .start_date
                    .as_deref()
                    .map(format_compact_due)
                    .map(|s| s.split(',').next().unwrap_or(&s).trim().to_owned())
                    .unwrap_or_default();
                let title = item.title.clone();
                let html = item.body.html.clone();
                let url = format!("/d2l/home/{course_id}");

                let mut item_row = row()
                    .key(format!("course-news/{ix}"))
                    .w_full()
                    .px(14.0)
                    .py(11.0)
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .hover_fill(rgb(p.raised))
                    .cursor(Cursor::Pointer)
                    .help("Read announcement")
                    .on_press(move |s: &mut RustZone| {
                        s.read_announcement(title.clone(), html.clone(), url.clone());
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(item.title.as_str())
                                    .font(font_ui(12.5, 600.0))
                                    .color(rgb(p.foreground))
                                    .truncate(),
                            )
                            .child(caption(date)),
                    )
                    .child(icon("chevron", 13.0, rgb(p.muted)));
                if ix > 0 {
                    item_row = item_row.border_sides([1.0, 0.0, 0.0, 0.0], divider_subtle());
                }
                news_card = news_card.child(motion::interactive(item_row));
            }
            sidebar = sidebar.child(news_card);
        }

        let layout = if is_mobile {
            let mut stacked = col()
                .w_full()
                .px(14.0)
                .pt(10.0)
                .pb(104.0)
                .gap(18.0)
                .child(feed);
            if has_side {
                stacked = stacked.child(sidebar);
            }
            stacked
        } else {
            let mut split = row()
                .w_full()
                .px(28.0)
                .pt(20.0)
                .pb(104.0)
                .items_start()
                .gap(24.0)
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
                        .pt(if is_mobile { 16.0 } else { 20.0 })
                        .pb(104.0)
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
                    .child(crate::ui::loading_state(
                        "spinner/quizzes",
                        "Loading quizzes…",
                    )),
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
                        .pt(if is_mobile { 16.0 } else { 20.0 })
                        .pb(104.0)
                        .child(list),
                ),
        )
    }
}
