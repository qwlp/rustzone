//! Assignment detail, feedback, and submission view with native file picker and `TextEdit` comment box.
use crate::{
    RustZone,
    api::format_iso_short,
    cache, motion,
    theme::palette,
    ui::{
        button_accent, button_icon, caption, divider_color, divider_subtle, font_ui, h_divider,
        icon, icon_button, pill, r_md, r_sm, rgb, scroll_spec, tint,
    },
};
use rune::{Cursor, El, Tx, col, el, row, text, text_input};

impl RustZone {
    pub fn assignment_view(&self, is_mobile: bool) -> El {
        let p = palette();
        let Some(a) = &self.assignment else {
            return el();
        };

        let title = a
            .detail
            .as_ref()
            .map(|d| d.name.clone())
            .or_else(|| a.topic.as_ref().map(|t| t.title.clone()))
            .unwrap_or_else(|| "Assignment".into());

        let toolbar = row()
            .key("assign/toolbar")
            .w_full()
            .px(if is_mobile { 12.0 } else { 20.0 })
            .py(10.0)
            .items_center()
            .justify_between()
            .gap(10.0)
            .fill(rgb(p.panel))
            .border_sides([0.0, 0.0, 1.0, 0.0], divider_color())
            .child(
                row()
                    .items_center()
                    .gap(10.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text(title.as_str())
                            .font(font_ui(14.5, 600.0))
                            .color(rgb(p.foreground))
                            .truncate(),
                    ),
            )
            .child(
                button_icon("assign/pick", "upload", "Add files").on_press_tx(
                    |s: &mut RustZone, tx: &mut Tx| s.pick_assignment_files(tx),
                ),
            );

        let body = if a.loading {
            col()
                .w_full()
                .grow(1.0)
                .center()
                .child(caption("Loading assignment details…"))
        } else if let Some(err) = &a.error
            && a.detail.is_none()
        {
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(8.0)
                .child(icon("lock", 26.0, rgb(p.red)))
                .child(caption(err.clone()))
        } else if let Some(detail) = &a.detail {
            let mut inner = col().w_full().max_w(780.0).gap(18.0);

            // Header summary card
            let due = detail
                .due_date
                .as_deref()
                .map(format_iso_short)
                .unwrap_or_else(|| "No due date".into());
            let mut meta = row()
                .items_center()
                .gap(8.0)
                .flex_wrap()
                .child(pill(format!("Due: {due}"), p.yellow))
                .child(pill(
                    if detail.submitted {
                        "Submitted"
                    } else {
                        "Not submitted"
                    },
                    if detail.submitted { p.green } else { p.muted },
                ));
            if let Some(score) = &detail.score {
                meta = meta.child(pill(format!("Score: {score}"), p.accent));
            }

            inner = inner.child(
                col()
                    .w_full()
                    .padding(18.0)
                    .gap(10.0)
                    .radius(r_md())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, divider_subtle())
                    .child(
                        text(detail.name.as_str())
                            .font(font_ui(19.0, 700.0))
                            .color(rgb(p.foreground))
                            .wrap(),
                    )
                    .child(meta)
                    .child(if !detail.allowed_files.is_empty() {
                        row()
                            .w_full()
                            .items_center()
                            .gap(12.0)
                            .flex_wrap()
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("upload", 12.0, rgb(p.muted)))
                                    .child(caption(detail.submission_type.clone())),
                            )
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("file", 12.0, rgb(p.muted)))
                                    .child(caption(detail.allowed_files.clone())),
                            )
                    } else {
                        row()
                            .items_center()
                            .gap(5.0)
                            .child(icon("upload", 12.0, rgb(p.muted)))
                            .child(caption(detail.submission_type.clone()))
                    }),
            );

            // Feedback card if graded
            if detail.feedback_text.is_some() || !detail.feedback_attachments.is_empty() {
                let mut fb = col()
                    .w_full()
                    .padding(16.0)
                    .gap(10.0)
                    .radius(r_md())
                    .continuous_corners()
                    .fill(tint(p.green, 0x16))
                    .border(1.0, tint(p.green, 0x44))
                    .child(
                        text("Feedback")
                            .font(font_ui(14.0, 700.0))
                            .color(rgb(p.green)),
                    );
                if let Some(txt) = &detail.feedback_text {
                    fb = fb.child(
                        text(txt.as_str())
                            .font(font_ui(13.0, 400.0))
                            .color(rgb(p.foreground))
                            .wrap()
                            .selectable(true),
                    );
                }
                if !detail.feedback_attachments.is_empty() {
                    let mut att_col = col().w_full().gap(6.0);
                    for (f_ix, att) in detail.feedback_attachments.iter().enumerate() {
                        let name_open = att.name.clone();
                        let url_open = att.url.clone();
                        let name_dl = att.name.clone();
                        let url_dl = att.url.clone();
                        let ext = att
                            .name
                            .rsplit('.')
                            .next()
                            .filter(|s| !s.is_empty() && s.len() <= 6 && *s != att.name)
                            .unwrap_or("")
                            .to_ascii_uppercase();
                        let ic = match ext.as_str() {
                            "PDF" => "file-pdf",
                            "PPTX" | "PPT" => "file-slides",
                            "XLSX" | "XLS" | "CSV" => "file-sheet",
                            "ZIP" | "TAR" | "GZ" => "file-zip",
                            _ => "file_text",
                        };
                        att_col = att_col.child(motion::interactive(
                            row()
                                .key(format!("assign/fb-att/{f_ix}"))
                                .w_full()
                                .px(12.0)
                                .py(8.0)
                                .items_center()
                                .justify_between()
                                .gap(10.0)
                                .radius(r_sm())
                                .continuous_corners()
                                .fill(rgb(p.panel))
                                .border(1.0, tint(p.green, 0x44))
                                .hover_fill(rgb(p.raised))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut RustZone| {
                                    s.open_assignment_file(
                                        name_open.clone(),
                                        url_open.clone(),
                                        false,
                                    );
                                })
                                .child(
                                    row()
                                        .items_center()
                                        .gap(8.0)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(icon(ic, 14.5, rgb(p.green)))
                                        .child(
                                            text(att.name.as_str())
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
                                        .gap(6.0)
                                        .child(if !ext.is_empty() {
                                            pill(&ext, p.green)
                                        } else {
                                            el()
                                        })
                                        .child(
                                            icon_button(
                                                format!("assign/fb-dl/{f_ix}"),
                                                "download",
                                                "Download to Downloads",
                                            )
                                            .on_press(move |s: &mut RustZone| {
                                                s.open_assignment_file(
                                                    name_dl.clone(),
                                                    url_dl.clone(),
                                                    true,
                                                );
                                            }),
                                        ),
                                ),
                        ));
                    }
                    fb = fb.child(att_col);
                }
                inner = inner.child(fb);
            }

            // Instructions
            if let Some(doc) = &a.instructions_doc {
                inner = inner.child(
                    col()
                        .w_full()
                        .padding(18.0)
                        .gap(12.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(
                            text("Instructions")
                                .font(font_ui(14.0, 700.0))
                                .color(rgb(p.foreground)),
                        )
                        .child(h_divider())
                        .child(self.render_doc_blocks(doc, 13.5)),
                );
            } else if !detail.instructions_text.trim().is_empty() {
                inner = inner.child(
                    col()
                        .w_full()
                        .padding(18.0)
                        .gap(10.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(
                            text("Instructions")
                                .font(font_ui(14.0, 700.0))
                                .color(rgb(p.foreground)),
                        )
                        .child(
                            text(detail.instructions_text.as_str())
                                .font(font_ui(13.0, 400.0))
                                .color(rgb(p.foreground))
                                .wrap()
                                .selectable(true),
                        ),
                );
            }

            // Submission card
            let mut sub_card = col()
                .w_full()
                .padding(if is_mobile { 14.0 } else { 18.0 })
                .gap(12.0)
                .radius(r_md())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(10.0)
                        .child(
                            text("Submit work")
                                .font(font_ui(14.0, 700.0))
                                .color(rgb(p.foreground)),
                        )
                        .child(
                            row()
                                .items_center()
                                .gap(8.0)
                                .child(if is_mobile {
                                    el()
                                } else {
                                    caption("Ctrl+V to paste files")
                                })
                                .child(
                                    button_icon("assign/choose-files", "paperclip", "Choose files…")
                                        .on_press_tx(|s: &mut RustZone, tx: &mut Tx| {
                                            s.pick_assignment_files(tx);
                                        }),
                                ),
                        ),
                );

            if !a.selected_files.is_empty() {
                let mut files_col = col().w_full().gap(6.0);
                for (ix, path) in a.selected_files.iter().enumerate() {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file")
                        .to_owned();
                    files_col = files_col.child(
                        row()
                            .key(format!("assign/file/{ix}"))
                            .w_full()
                            .px(10.0)
                            .py(7.0)
                            .items_center()
                            .justify_between()
                            .radius(r_sm())
                            .fill(rgb(p.raised))
                            .child(
                                text(fname)
                                    .font(font_ui(12.5, 500.0))
                                    .color(rgb(p.foreground))
                                    .truncate(),
                            )
                            .child(
                                icon_button(format!("assign/rm/{ix}"), "trash", "Remove").on_press(
                                    move |s: &mut RustZone| {
                                        if let Some(av) = &mut s.assignment
                                            && ix < av.selected_files.len()
                                        {
                                            av.selected_files.remove(ix);
                                        }
                                    },
                                ),
                            ),
                    );
                }
                sub_card = sub_card.child(files_col);
            }

            sub_card = sub_card
                .child(
                    el().w_full()
                        .min_h(72.0)
                        .padding(10.0)
                        .radius(r_sm())
                        .fill(rgb(p.background))
                        .border(1.0, divider_color())
                        .child(
                            text_input(&self.assignment_comment_edit, font_ui(13.0, 400.0))
                                .key("assign/comment")
                                .label("Submission comment")
                                .w_full()
                                .color(rgb(p.foreground))
                                .placeholder("Optional submission comment…", rgb(p.muted))
                                .on_edit(|s: &mut RustZone| &mut s.assignment_comment_edit),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap(10.0)
                        .child(
                            button_accent(
                                "assign/submit",
                                if a.submitting {
                                    "Submitting…"
                                } else {
                                    "Submit assignment"
                                },
                            )
                            .on_press(|s: &mut RustZone| s.submit_assignment_work()),
                        )
                        .child(if let Some(ok) = &a.success {
                            pill(ok.clone(), p.green)
                        } else if let Some(err) = &a.error {
                            pill(err.clone(), p.red)
                        } else {
                            el()
                        }),
                );

            inner = inner.child(sub_card);

            // Previous submissions
            if !detail.submissions.is_empty() {
                let course_id = detail.course_id;
                let folder_id = detail.id;
                let mut prev_col = col().w_full().gap(8.0).child(
                    text("Previous submissions")
                        .font(font_ui(14.0, 700.0))
                        .color(rgb(p.foreground)),
                );
                for (s_ix, sub) in detail.submissions.iter().enumerate() {
                    let sub_id = sub.id;
                    let date = sub
                        .submission_date
                        .as_deref()
                        .map(format_iso_short)
                        .unwrap_or_default();
                    let mut sub_box = col()
                        .w_full()
                        .padding(12.0)
                        .gap(8.0)
                        .radius(r_sm())
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(caption(date));
                    if !sub.comment_text.trim().is_empty() {
                        sub_box = sub_box.child(
                            text(sub.comment_text.as_str())
                                .font(font_ui(12.5, 400.0))
                                .color(rgb(p.muted))
                                .wrap(),
                        );
                    }
                    for (fl_ix, fl) in sub.files.iter().enumerate() {
                        let fid = fl.file_id;
                        let name_open = fl.file_name.clone();
                        let name_dl = fl.file_name.clone();
                        let url_open = fl.download_url.clone();
                        let url_dl = fl.download_url.clone();
                        let size_str = cache::format_bytes(fl.size);
                        sub_box = sub_box.child(motion::interactive(
                            row()
                                .key(format!("assign/prev/{s_ix}/{fl_ix}"))
                                .w_full()
                                .px(10.0)
                                .py(7.0)
                                .items_center()
                                .justify_between()
                                .gap(10.0)
                                .radius(r_sm())
                                .fill(rgb(p.raised))
                                .hover_fill(tint(p.accent, 0x16))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut RustZone| {
                                    if let Some(url) = &url_open {
                                        s.open_assignment_file(
                                            name_open.clone(),
                                            url.clone(),
                                            false,
                                        );
                                    } else {
                                        s.open_submission_file(
                                            course_id,
                                            folder_id,
                                            sub_id,
                                            fid,
                                            name_open.clone(),
                                            false,
                                        );
                                    }
                                })
                                .child(
                                    row()
                                        .items_center()
                                        .gap(8.0)
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(icon("file_text", 13.5, rgb(p.accent)))
                                        .child(
                                            text(fl.file_name.as_str())
                                                .font(font_ui(12.5, 500.0))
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
                                        .child(caption(size_str))
                                        .child(
                                            icon_button(
                                                format!("assign/prev-dl/{s_ix}/{fl_ix}"),
                                                "download",
                                                "Download to Downloads",
                                            )
                                            .on_press(move |s: &mut RustZone| {
                                                if let Some(url) = &url_dl {
                                                    s.open_assignment_file(
                                                        name_dl.clone(),
                                                        url.clone(),
                                                        true,
                                                    );
                                                } else {
                                                    s.open_submission_file(
                                                        course_id,
                                                        folder_id,
                                                        sub_id,
                                                        fid,
                                                        name_dl.clone(),
                                                        true,
                                                    );
                                                }
                                            }),
                                        ),
                                ),
                        ));
                    }
                    prev_col = prev_col.child(sub_box);
                }
                inner = inner.child(prev_col);
            }

            col()
                .key("scroll/assignment")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .items_center()
                        .px(28.0)
                        .py(24.0)
                        .child(inner),
                )
        } else {
            col().w_full().grow(1.0).center().child(caption("No details"))
        };

        col().w_full().grow(1.0).min_h(0.0).child(toolbar).child(body)
    }
}
