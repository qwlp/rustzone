use super::lecturer::{input_field, kind_icon};
use crate::{
    RustZone,
    lecturer::Kind,
    lecturer_manage::ManageTab,
    theme::palette,
    ui::{
        button_icon, button_icon_accent, caption, divider_color, font_ui, icon, icon_button, r_md,
        rgb, tint,
    },
};
use rune::{El, col, el, row, text, text_input};

impl RustZone {
    pub fn lecturer_management_page(&self, viewport_w: f32) -> El {
        let p = palette();
        let m = &self.lecturer.manage;
        let mut content = col().w_full().gap(16.0);
        if let Some(error) = &m.error {
            content = content.child(
                text(error)
                    .font(font_ui(13.0, 400.0))
                    .color(rgb(p.red))
                    .wrap(),
            );
        }
        if let Some(message) = &m.message {
            content = content.child(caption(message).wrap());
        }
        let (title, name) = match m.tab {
            ManageTab::Items => (
                if self.course_tab == crate::CourseTab::Content {
                    if m.selected.is_some() {
                        "Edit item"
                    } else {
                        "Course tools"
                    }
                } else {
                    "Manage"
                },
                "settings",
            ),
            ManageTab::Marking => ("Marking", "check"),
            ManageTab::Classlist => ("Classlist", "cap"),
            ManageTab::Create => ("Create", "plus"),
        };
        let mut footer = None;
        if m.loading {
            content = content.child(caption(if m.pending_mutation {
                "Saving…"
            } else {
                "Loading…"
            }));
        } else {
            content = content.child(match m.tab {
                ManageTab::Items => self.lecturer_items_panel(),
                ManageTab::Marking => self.lecturer_marking_panel(viewport_w),
                ManageTab::Classlist => self.lecturer_classlist_panel(),
                ManageTab::Create => col(),
            });
            if m.tab == ManageTab::Items && m.selected.is_some() {
                footer = Some(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            button_icon("lecturer/manage/discard", "close", "Discard")
                                .on_press(|s: &mut RustZone| s.discard_lecturer_changes()),
                        )
                        .child(
                            button_icon_accent("lecturer/manage/save", "save", "Save changes")
                                .on_press(|s: &mut RustZone| s.save_lecturer_changes()),
                        ),
                );
            }
            if m.tab == ManageTab::Marking
                && let Some(entry) = m.selected_entry.and_then(|i| m.entries.get(i))
            {
                let published = entry.feedback["IsGraded"].as_bool() == Some(true);
                let mut actions = row().gap(8.0);
                if !published {
                    actions = actions.child(
                        button_icon("lecturer/marking/save-draft", "save", "Save draft")
                            .on_press(|s: &mut RustZone| s.save_lecturer_feedback(false)),
                    );
                }
                footer = Some(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            icon_button("lecturer/marking/discard", "close", "Discard feedback")
                                .on_press(|s: &mut RustZone| s.discard_lecturer_changes()),
                        )
                        .child(
                            actions.child(
                                button_icon_accent(
                                    "lecturer/marking/publish",
                                    "check",
                                    if published { "Update" } else { "Publish" },
                                )
                                .on_press(|s: &mut RustZone| s.save_lecturer_feedback(true)),
                            ),
                        ),
                );
            }
        }
        self.lecturer_page_frame(title, name, content, footer, viewport_w)
    }

    fn lecturer_items_panel(&self) -> El {
        let p = palette();
        let m = &self.lecturer.manage;
        let mut filters = row().w_full().gap(6.0).wrap();
        for (kind, label) in [
            (Kind::Module, "Content"),
            (Kind::Assignment, "Assignments"),
            (Kind::Quiz, "Quizzes"),
            (Kind::Announcement, "News"),
        ] {
            if self.course_tab == crate::CourseTab::Content && kind == Kind::Module {
                continue;
            }
            filters = filters.child(
                button_icon(
                    format!("lecturer/manage/list/{kind:?}"),
                    kind_icon(kind),
                    label,
                )
                .fill(if m.list_kind == kind {
                    tint(p.accent, 0x28)
                } else {
                    rgb(p.panel)
                })
                .on_press(move |s: &mut RustZone| s.load_lecturer_items(kind)),
            );
        }
        let mut root = col().w_full().gap(16.0);
        if self.course_tab != crate::CourseTab::Content || m.selected.is_none() {
            root = root.child(filters);
        }
        if let Some(item) = &m.selected {
            let kind = item.kind;
            let id = item.id;
            let list_kind = m.list_kind;
            root = root
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            button_icon(
                                "lecturer/manage/back",
                                "back",
                                if self.course_tab == crate::CourseTab::Content {
                                    "Content"
                                } else {
                                    "All items"
                                },
                            )
                            .on_press(move |s: &mut RustZone| {
                                if s.course_tab == crate::CourseTab::Content {
                                    s.return_to_content();
                                } else {
                                    s.load_lecturer_items(list_kind);
                                }
                            }),
                        )
                        .child(
                            icon_button("lecturer/manage/reload", "refresh", "Reload item")
                                .on_press(move |s: &mut RustZone| {
                                    s.discard_lecturer_changes();
                                    s.load_lecturer_detail(kind, id);
                                }),
                        ),
                )
                .child(input_field(
                    "lecturer/manage/title",
                    "Title",
                    &m.title,
                    "Title",
                    false,
                    |s| &mut s.lecturer.manage.title,
                ))
                .child(input_field(
                    "lecturer/manage/body",
                    match kind {
                        Kind::Quiz | Kind::Assignment => "Instructions",
                        Kind::Announcement => "Announcement",
                        _ => "Description",
                    },
                    &m.body,
                    "Write here…",
                    true,
                    |s| &mut s.lecturer.manage.body,
                ));
            {
                root = root.child(input_field(
                    "lecturer/manage/start",
                    "Available from (UTC)",
                    &m.start,
                    "2026-12-01T09:00:00Z",
                    false,
                    |s| &mut s.lecturer.manage.start,
                ));
            }
            {
                root = root.child(input_field(
                    "lecturer/manage/end",
                    "Available until (UTC)",
                    &m.end,
                    "2026-12-01T09:00:00Z",
                    false,
                    |s| &mut s.lecturer.manage.end,
                ));
            }
            if matches!(kind, Kind::Assignment | Kind::Quiz) {
                root = root.child(input_field(
                    "lecturer/manage/grade_item",
                    "Gradebook item ID",
                    &m.grade_item,
                    "Unlinked",
                    false,
                    |s| &mut s.lecturer.manage.grade_item,
                ));
            }
            if kind != Kind::Announcement {
                root = root.child(input_field(
                    "lecturer/manage/due",
                    "Due date (UTC)",
                    &m.due,
                    "No due date",
                    false,
                    |s| &mut s.lecturer.manage.due,
                ));
            }
            root = root.child(
                button_icon(
                    "lecturer/manage/visibility",
                    if m.hidden { "eye-off" } else { "eye" },
                    if m.hidden {
                        "Hidden from students"
                    } else {
                        "Visible to students"
                    },
                )
                .on_press(|s: &mut RustZone| s.lecturer.manage.hidden = !s.lecturer.manage.hidden),
            );
            if kind == Kind::Assignment {
                let name = item.title.clone();
                root = root.child(button_icon("lecturer/manage/brief", "paperclip", "Attach brief in Brightspace")
                    .on_press(move |s: &mut RustZone| {
                        if s.lecturer.manage.dirty() {
                            s.lecturer.manage.error = Some("Save or discard your changes first.".into());
                        } else {
                            s.brief_window(id, &name);
                        }
                    }));
                root = root.child(
                    button_icon(
                        "lecturer/manage/mark",
                        "clipboard-check",
                        "Review submissions",
                    )
                    .on_press(move |s: &mut RustZone| {
                        if s.lecturer.manage.dirty() {
                            s.lecturer.manage.error =
                                Some("Save or discard your changes first.".into());
                            return;
                        }
                        s.course_tab = crate::CourseTab::Teaching(ManageTab::Marking);
                        s.lecturer.manage.tab = ManageTab::Marking;
                        s.load_marking_submissions(id);
                    }),
                );
            }
            if matches!(kind, Kind::Module | Kind::Lesson) {
                root = root.child(
                    row()
                        .gap(8.)
                        .flex_wrap()
                        .child(
                            button_icon("manage/first", "sort", "Move to start")
                                .on_press(|s: &mut RustZone| s.move_content(true)),
                        )
                        .child(
                            button_icon("manage/last", "sort", "Move to end")
                                .on_press(|s: &mut RustZone| s.move_content(false)),
                        ),
                );
                if kind == Kind::Lesson
                    && m.selected
                        .as_ref()
                        .is_some_and(|item| item.raw["TopicType"] == 1)
                {
                    if let Some(path) = &m.replacement {
                        root = root
                            .child(
                                caption(format!(
                                    "Replace the lesson file with {}?",
                                    path.display()
                                ))
                                .wrap(),
                            )
                            .child(
                                row()
                                    .gap(8.)
                                    .flex_wrap()
                                    .child(
                                        button_icon_accent(
                                            "manage/replace-confirm",
                                            "upload",
                                            "Replace file",
                                        )
                                        .on_press(|s: &mut RustZone| s.replace_lesson()),
                                    )
                                    .child(
                                        button_icon("manage/replace-cancel", "close", "Cancel")
                                            .on_press(|s: &mut RustZone| {
                                                s.lecturer.manage.replacement = None
                                            }),
                                    ),
                            );
                    } else {
                        root = root.child(
                            row().child(
                                button_icon("manage/replace", "upload", "Choose replacement file")
                                    .on_press_tx(|s: &mut RustZone, tx: &mut rune::Tx| {
                                        s.choose_replacement(tx)
                                    }),
                            ),
                        );
                    }
                }
            }
            root = root.child(self.conditions_view());
            if m.confirm_delete {
                root = root
                    .child(
                        caption(format!(
                            "Delete “{}”? {}",
                            item.title,
                            if kind == Kind::Module {
                                "This also removes its content structure."
                            } else if matches!(kind, Kind::Assignment | Kind::Quiz) {
                                "Submissions or attempts may be removed."
                            } else {
                                "This cannot be undone here."
                            }
                        ))
                        .wrap(),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .child(
                                button_icon("lecturer/manage/confirm-delete", "trash", "Delete")
                                    .on_press(|s: &mut RustZone| s.delete_lecturer_item()),
                            )
                            .child(
                                button_icon("lecturer/manage/cancel-delete", "close", "Cancel")
                                    .on_press(|s: &mut RustZone| {
                                        s.lecturer.manage.confirm_delete = false
                                    }),
                            ),
                    );
            } else {
                root = root.child(
                    button_icon("lecturer/manage/delete", "trash", "Delete…")
                        .on_press(|s: &mut RustZone| s.lecturer.manage.confirm_delete = true),
                );
            }
            return root;
        }
        if m.items.is_empty() {
            root = root.child(caption("No items"));
        }
        for item in &m.items {
            let kind = item.kind;
            let id = item.id;
            root = root.child(
                button_icon(
                    format!("lecturer/manage/item/{kind:?}/{id}"),
                    kind_icon(kind),
                    &item.title,
                )
                .on_press(move |s: &mut RustZone| s.load_lecturer_detail(kind, id)),
            );
        }
        root
    }

    fn lecturer_marking_panel(&self, viewport_w: f32) -> El {
        let p = palette();
        let m = &self.lecturer.manage;
        let course_id = self.lecturer.course_id;
        let mut root = col().w_full().gap(16.0);
        let Some(folder) = &m.folder else {
            for folder in &m.folders {
                let id = folder.id;
                root = root.child(
                    button_icon(
                        format!("lecturer/marking/folder/{id}"),
                        "file_text",
                        &folder.title,
                    )
                    .on_press(move |s: &mut RustZone| s.load_marking_submissions(id)),
                );
            }
            if m.folders.is_empty() {
                root = root.child(caption("No assignments"));
            }
            return root;
        };
        let folder_id = folder.id;
        let selected = m.selected_entry.and_then(|i| m.entries.get(i));
        if selected.is_some() {
            root = root.child(
                caption(&folder.title)
                    .key("lecturer/marking/assignment-title")
                    .wrap(),
            );
        }
        let Some(entry) = selected else {
            if m.entries.is_empty() {
                root = root.child(caption("No submissions yet"));
            }
            if !m.entries.is_empty() {
                root = root.child(
                    button_icon(
                        "marking/download-all",
                        "download",
                        "Download all submissions",
                    )
                    .on_press(|s: &mut RustZone| s.download_all_submissions()),
                );
            }
            for (index, entry) in m.entries.iter().enumerate() {
                let published = entry.feedback["IsGraded"].as_bool() == Some(true);
                root = root.child(
                    button_icon(
                        format!("lecturer/marking/entry/{index}"),
                        if published { "check" } else { "file" },
                        &entry.name,
                    )
                    .child(rune::el().grow(1.0))
                    .child(crate::ui::pill(
                        if published { "Marked" } else { "Needs review" },
                        if published { p.green } else { p.muted },
                    ))
                    .on_press(move |s: &mut RustZone| s.lecturer.manage.select_entry(index)),
                );
            }
            return root;
        };
        let mut files = col()
            .key("lecturer/marking/files")
            .w_full()
            .gap(14.0)
            .child(
                row()
                    .items_center()
                    .gap(8.0)
                    .child(icon("folder", 17.0, rgb(p.accent)))
                    .child(caption("Submission")),
            );
        for submission in &entry.submissions {
            if let Some(date) = &submission.submission_date {
                files = files.child(caption(crate::api::format_iso_short(date)));
            }
            if !submission.comment_text.is_empty() {
                files = files.child(caption(&submission.comment_text).wrap());
            }
            for file in &submission.files {
                let submission_id = submission.id;
                let file_id = file.file_id;
                let name = file.file_name.clone();
                let download_name = name.clone();
                files = files.child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(8.0)
                        .padding(12.0)
                        .radius(r_md())
                        .border(1.0, divider_color())
                        .child(icon("file", 18.0, rgb(p.muted)))
                        .child(caption(&name).grow(1.0).min_w(0.0).wrap())
                        .child(
                            icon_button(
                                format!("lecturer/marking/open/{submission_id}/{file_id}"),
                                "open",
                                "Open submission file",
                            )
                            .on_press(move |s: &mut RustZone| {
                                s.open_submission_file(
                                    course_id,
                                    folder_id,
                                    submission_id,
                                    file_id,
                                    name.clone(),
                                    false,
                                )
                            }),
                        )
                        .child(
                            icon_button(
                                format!("lecturer/marking/download/{submission_id}/{file_id}"),
                                "download",
                                "Download",
                            )
                            .on_press(move |s: &mut RustZone| {
                                s.open_submission_file(
                                    course_id,
                                    folder_id,
                                    submission_id,
                                    file_id,
                                    download_name.clone(),
                                    true,
                                )
                            }),
                        ),
                );
            }
        }

        let denominator = folder.raw["Assessment"]["ScoreDenominator"]
            .as_f64()
            .map(|n| format!("/ {n}"))
            .unwrap_or_default();
        let score = col()
            .key("lecturer/marking/score-group")
            .w_full()
            .gap(16.0)
            .child(
                row()
                    .items_center()
                    .gap(8.0)
                    .child(icon("award", 17.0, rgb(p.accent)))
                    .child(caption(if entry.feedback["GradedSymbol"].is_string() {
                        "Grade symbol"
                    } else {
                        "Score"
                    })),
            )
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(12.0)
                    .child(
                        el().w(120.0)
                            .padding(12.0)
                            .radius(12.0)
                            .fill(rgb(p.raised))
                            .child(
                                text_input(&m.score, font_ui(30.0, 500.0).lh(40.0))
                                    .key("lecturer/marking/score")
                                    .label("Score")
                                    .single_line()
                                    .w_full()
                                    .color(rgb(p.foreground))
                                    .placeholder("0", rgb(p.muted))
                                    .on_edit(|s: &mut RustZone| &mut s.lecturer.manage.score),
                            ),
                    )
                    .child(
                        text(denominator)
                            .font(font_ui(20.0, 400.0))
                            .color(rgb(p.muted)),
                    ),
            );
        let feedback = col()
            .w_full()
            .gap(14.0)
            .child(
                row()
                    .items_center()
                    .gap(8.0)
                    .child(icon("file_text", 17.0, rgb(p.accent)))
                    .child(caption("Feedback")),
            )
            .child(
                el().w_full()
                    .padding(12.0)
                    .radius(12.0)
                    .fill(rgb(p.raised))
                    .child(
                        text_input(&m.feedback, font_ui(14.0, 400.0).lh(22.0))
                            .key("lecturer/marking/feedback")
                            .label("Feedback")
                            .w_full()
                            .min_h(90.0)
                            .color(rgb(p.foreground))
                            .placeholder("Add feedback…", rgb(p.muted))
                            .on_edit(|s: &mut RustZone| &mut s.lecturer.manage.feedback),
                    ),
            );
        let wide = viewport_w >= 800.0;
        let mut grading = if wide { row() } else { col() };
        grading = grading
            .key("lecturer/marking/grading")
            .w_full()
            .gap(24.0)
            .child(
                score
                    .w(if wide { 210.0 } else { viewport_w - 92.0 })
                    .min_w(0.0),
            )
            .child(
                feedback
                    .w(if wide { 0.0 } else { viewport_w - 92.0 })
                    .grow(1.0)
                    .min_w(0.0),
            );
        let mut attachments = col().w_full().gap(8.0);
        attachments = attachments.child(self.attachment_drop_zone("lecturer/marking/attach"));
        if let Some(files) = entry.feedback["Files"].as_array() {
            for file in files {
                attachments = attachments.child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(8.0)
                        .child(icon("paperclip", 14.0, rgb(p.green)))
                        .child(
                            caption(file["FileName"].as_str().unwrap_or("Attachment"))
                                .grow(1.0)
                                .min_w(0.0)
                                .wrap(),
                        ),
                );
            }
        }
        for (index, file) in m.feedback_files.iter().enumerate() {
            attachments = attachments.child(
                row()
                    .key(format!("lecturer/marking/attachment/{index}"))
                    .w_full()
                    .items_center()
                    .gap(8.0)
                    .child(icon("upload", 14.0, rgb(p.accent)))
                    .child(
                        caption(file.file_name().unwrap_or_default().to_string_lossy())
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(
                        icon_button(
                            format!("lecturer/marking/remove-attachment/{index}"),
                            "close",
                            "Remove pending attachment",
                        )
                        .on_press(move |s: &mut RustZone| {
                            if !s.lecturer.manage.loading
                                && index < s.lecturer.manage.feedback_files.len()
                            {
                                s.lecturer.manage.feedback_files.remove(index);
                            }
                        }),
                    ),
            );
        }
        let card = |key: &str, content: El| {
            el().key(key)
                .w_full()
                .padding(18.0)
                .radius(r_md())
                .fill(rgb(p.panel))
                .border(1.0, divider_color())
                .child(content)
        };
        let mut criteria = col().w_full().gap(10.);
        if !m.criteria.is_empty() {
            criteria = criteria
                .child(caption("Rubric overrides · Review the overall score before saving").wrap());
            for (i, c) in m.criteria.iter().enumerate() {
                criteria = criteria
                    .child(caption(&c.label))
                    .child(
                        text_input(&c.score, font_ui(14., 500.))
                            .key(format!("criterion/{i}/score"))
                            .label("Criterion score")
                            .single_line()
                            .w_full()
                            .color(rgb(p.foreground))
                            .placeholder("Criterion score", rgb(p.muted))
                            .on_edit(move |s: &mut RustZone| {
                                &mut s.lecturer.manage.criteria[i].score
                            }),
                    )
                    .child(
                        text_input(&c.comment, font_ui(14., 400.))
                            .key(format!("criterion/{i}/comment"))
                            .label("Criterion feedback")
                            .w_full()
                            .color(rgb(p.foreground))
                            .placeholder("Criterion feedback", rgb(p.muted))
                            .on_edit(move |s: &mut RustZone| {
                                &mut s.lecturer.manage.criteria[i].comment
                            }),
                    );
            }
        }
        let workspace = col();
        root.child(
            workspace
                .key("lecturer/marking/workspace")
                .w_full()
                .gap(16.0)
                .child(card("lecturer/marking/submission-card", files).min_w(0.0))
                .child(
                    card(
                        "lecturer/marking/grading-card",
                        col()
                            .w_full()
                            .gap(14.0)
                            .child(grading)
                            .child(criteria)
                            .child(attachments),
                    )
                    .min_w(0.0),
                ),
        )
    }

    pub(super) fn marking_list_toolbar(&self, viewport_w: f32) -> El {
        let p = palette();
        let m = &self.lecturer.manage;
        let mut header = row()
            .key("lecturer/heading")
            .w_full()
            .items_center()
            .gap(10.0);
        if let Some(folder) = &m.folder {
            let id = folder.id;
            header = header.child(
                icon_button("lecturer/marking/back", "back", "Back to assignments").on_press(
                    |s: &mut RustZone| {
                        if s.lecturer.manage.loading {
                            return;
                        }
                        if s.lecturer.manage.marking_dirty() {
                            s.lecturer.manage.error =
                                Some("Save or discard your feedback first.".into());
                            return;
                        }
                        s.lecturer.manage.folder = None;
                    },
                ),
            );
            if viewport_w >= 720.0 {
                header =
                    header
                        .child(caption("Marking"))
                        .child(icon("chevron", 12.0, rgb(p.muted)));
            }
            header = header
                .child(
                    text(&folder.title)
                        .font(font_ui(16.0, 600.0))
                        .color(rgb(p.foreground))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help(&folder.title),
                )
                .child(caption(m.entries.len().to_string()).help("Submissions"))
                .child(
                    icon_button("lecturer/marking/reload", "refresh", "Reload submissions")
                        .on_press(move |s: &mut RustZone| s.load_marking_submissions(id)),
                );
        } else {
            header = header
                .child(icon("clipboard-check", 19.0, rgb(p.accent)))
                .child(
                    text("Marking")
                        .font(font_ui(20.0, 600.0))
                        .color(rgb(p.foreground))
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    icon_button(
                        "lecturer/marking/reload-folders",
                        "refresh",
                        "Reload assignments",
                    )
                    .on_press(|s: &mut RustZone| s.lecturer_manage_tab(ManageTab::Marking)),
                );
        }
        header
    }

    pub(super) fn marking_student_toolbar(&self, viewport_w: f32) -> El {
        let p = palette();
        let m = &self.lecturer.manage;
        let index = m.selected_entry.unwrap_or(0);
        let Some(entry) = m.entries.get(index) else {
            return el();
        };
        let marked = entry.feedback["IsGraded"].as_bool() == Some(true);
        let mut header = row()
            .key("lecturer/heading")
            .w_full()
            .items_center()
            .gap(10.0)
            .child(
                icon_button("lecturer/marking/back", "back", "Back to submissions").on_press(
                    |s: &mut RustZone| {
                        if s.lecturer.manage.loading {
                            return;
                        }
                        if s.lecturer.manage.marking_dirty() {
                            s.lecturer.manage.error =
                                Some("Save or discard your feedback first.".into());
                        } else {
                            s.lecturer.manage.selected_entry = None;
                        }
                    },
                ),
            )
            .child(
                text(&entry.name)
                    .font(font_ui(if viewport_w < 720.0 { 15.0 } else { 18.0 }, 600.0))
                    .color(rgb(p.foreground))
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                icon(
                    if marked { "check" } else { "clipboard-check" },
                    17.0,
                    rgb(if marked { p.green } else { p.muted }),
                )
                .help(if marked { "Marked" } else { "Needs marking" }),
            )
            .child(
                icon_button(
                    "lecturer/marking/previous",
                    "chevron-left",
                    "Previous student",
                )
                .on_press(move |s: &mut RustZone| {
                    if index > 0 {
                        s.lecturer.manage.select_entry(index - 1);
                    }
                }),
            )
            .child(caption(format!("{}/{}", index + 1, m.entries.len())))
            .child(
                icon_button("lecturer/marking/next", "chevron", "Next student").on_press(
                    move |s: &mut RustZone| {
                        if index + 1 < s.lecturer.manage.entries.len() {
                            s.lecturer.manage.select_entry(index + 1);
                        }
                    },
                ),
            );
        if let Some(folder) = &m.folder {
            let id = folder.id;
            header = header.child(
                icon_button("lecturer/marking/reload", "refresh", "Reload submissions")
                    .on_press(move |s: &mut RustZone| s.load_marking_submissions(id)),
            );
        }
        header
    }

    fn lecturer_classlist_panel(&self) -> El {
        let p = palette();
        let m = &self.lecturer.manage;
        let query = m.search.text.trim().to_lowercase();
        let mut root = col().w_full().gap(16.0).child(
            row()
                .w_full()
                .items_center()
                .gap(12.0)
                .child(
                    input_field(
                        "lecturer/classlist/search",
                        "Search",
                        &m.search,
                        "Name, email or student ID",
                        false,
                        |s| &mut s.lecturer.manage.search,
                    )
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(
                    icon_button("lecturer/classlist/reload", "refresh", "Reload classlist")
                        .on_press(|s: &mut RustZone| s.lecturer_manage_tab(ManageTab::Classlist)),
                ),
        );
        let members: Vec<_> = m
            .members
            .iter()
            .filter(|v| {
                query.is_empty()
                    || [&v.name, &v.role, &v.email, &v.student_id]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&query))
            })
            .collect();
        root = root.child(caption(format!("{} members", members.len())));
        for member in members {
            root = root.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(12.0)
                    .py(12.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], divider_color())
                    .child(icon("cap", 20.0, rgb(p.muted)))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(4.0)
                            .child(
                                text(&member.name)
                                    .font(font_ui(14.0, 500.0))
                                    .color(rgb(p.foreground)),
                            )
                            .child(
                                caption(if member.email.is_empty() {
                                    &member.student_id
                                } else {
                                    &member.email
                                })
                                .wrap(),
                            ),
                    )
                    .child(crate::ui::pill(&member.role, p.muted)),
            );
        }
        root
    }
}
