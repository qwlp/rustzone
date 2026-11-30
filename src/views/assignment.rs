#[allow(unused_imports)]
use crate::{
    CourseTab, PaletteItem, RustZone, View,
    api::{Course, Module, format_iso_short},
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
    pub(crate) fn assignment_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(a) = &self.assignment else {
            return div().into_any_element();
        };
        let title = a
            .detail
            .as_ref()
            .map(|d| d.name.clone())
            .or_else(|| a.topic.as_ref().map(|t| t.title.clone()))
            .unwrap_or_else(|| "Assignment".into());
        let online_url = format!(
            "/d2l/lms/dropbox/user/folder_submit_files.d2l?db={}&ou={}",
            a.folder_id, a.course_id
        );
        let has_topic = a.topic.is_some();

        let toolbar = div()
            .h(px(52.))
            .flex_shrink_0()
            .px_5()
            .border_b_1()
            .border_color(tint(palette().foreground, 0x10))
            .bg(rgb(palette().panel))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .flex_1()
                    .child(
                        icon_button("close-assignment", "back", "Back · Esc")
                            .on_click(cx.listener(|this, _, _, cx| this.close_assignment(cx))),
                    )
                    .when(has_topic, |s| {
                        s.child(
                            icon_control(
                                "assign-prev",
                                "Previous item in course",
                                icon("chevron")
                                    .size(px(14.))
                                    .with_transformation(Transformation::rotate(percentage(0.5))),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.step_lesson(-1, cx))),
                        )
                        .child(
                            icon_control(
                                "assign-next",
                                "Next item in course",
                                icon("chevron").size(px(14.)),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.step_lesson(1, cx))),
                        )
                    })
                    .child(pill("ASSIGNMENT", palette().accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(fs(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title.clone()),
                    ),
            )
            .child(
                div()
                    .id("assign-open-online")
                    .px_3()
                    .py(px(6.))
                    .rounded(r_md())
                    .bg(rgb(palette().raised))
                    .hover(|s| {
                        s.bg(tint(palette().accent, 0x20))
                            .text_color(rgb(palette().accent))
                    })
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(fs(12.))
                    .text_color(rgb(palette().muted))
                    .child(
                        icon("external")
                            .size(px(13.))
                            .text_color(rgb(palette().accent)),
                    )
                    .child("Open in LearningZone")
                    .on_click(cx.listener(move |this, _, _, cx| this.open_url(&online_url, cx))),
            );

        let mut col = div()
            .w_full()
            .max_w(px(780.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_5()
            .pb_10();

        if a.loading {
            col = col.child(
                div()
                    .flex_shrink_0()
                    .mt_6()
                    .px_5()
                    .py_4()
                    .rounded(r_md())
                    .bg(rgb(palette().raised))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        icon("refresh")
                            .size(px(15.))
                            .text_color(rgb(palette().accent))
                            .with_animation(
                                "assign-spin",
                                Animation::new(Duration::from_millis(850)).repeat(),
                                |svg, t| {
                                    svg.with_transformation(Transformation::rotate(percentage(t)))
                                },
                            ),
                    )
                    .child(caption("Loading assignment details…")),
            );
        } else if let Some(detail) = &a.detail {
            let due_str = detail
                .due_date
                .as_deref()
                .map(|d| format!("Due {}", format_iso_short(d)))
                .unwrap_or_else(|| "No due date".into());

            // 1. Header summary
            col = col.child(
                div()
                    .flex_shrink_0()
                    .p_5()
                    .rounded(r_lg())
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(tint(palette().foreground, 0x12))
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(fs(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(detail.name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        icon("calendar")
                                            .size(px(13.))
                                            .text_color(rgb(palette().muted)),
                                    )
                                    .child(caption(due_str)),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_3()
                            .py(px(6.))
                            .rounded(r_md())
                            .bg(if detail.submitted {
                                tint(palette().green, 0x22)
                            } else {
                                tint(palette().foreground, 0x10)
                            })
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                icon(if detail.submitted { "check" } else { "clock" })
                                    .size(px(14.))
                                    .text_color(rgb(if detail.submitted {
                                        palette().green
                                    } else {
                                        palette().muted
                                    })),
                            )
                            .child(
                                div()
                                    .text_size(fs(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if detail.submitted {
                                        palette().green
                                    } else {
                                        palette().muted
                                    }))
                                    .child(if detail.submitted {
                                        "Submitted"
                                    } else {
                                        "Not Submitted"
                                    }),
                            ),
                    ),
            );

            // 2. Instructions
            if let Some(doc) = &a.instructions_doc {
                let mut instr = div()
                    .flex_shrink_0()
                    .p_5()
                    .rounded(r_lg())
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(tint(palette().foreground, 0x10))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(fs(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette().muted))
                            .child("Instructions"),
                    );
                for block in &doc.blocks {
                    match block {
                        crate::reader::Block::Heading { level, text } => {
                            let line: String = text.iter().map(|s| s.text.as_str()).collect();
                            let sz = match level {
                                1 => 17.,
                                2 => 15.,
                                _ => 14.,
                            };
                            instr = instr.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(sz))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(line),
                            );
                        }
                        crate::reader::Block::Paragraph(spans) => {
                            let line: String = spans.iter().map(|s| s.text.as_str()).collect();
                            if !line.trim().is_empty() {
                                instr = instr.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_size(fs(13.))
                                        .line_height(fs(21.))
                                        .text_color(rgb(palette().foreground))
                                        .child(line),
                                );
                            }
                        }
                        crate::reader::Block::Item {
                            marker,
                            depth,
                            text,
                        } => {
                            let line: String = text.iter().map(|s| s.text.as_str()).collect();
                            instr = instr.child(
                                div()
                                    .flex_shrink_0()
                                    .pl(px(12. + *depth as f32 * 14.))
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .text_size(fs(13.))
                                    .line_height(fs(21.))
                                    .child(
                                        div()
                                            .text_color(rgb(palette().accent))
                                            .child(marker.clone()),
                                    )
                                    .child(div().flex_1().min_w_0().child(line)),
                            );
                        }
                        _ => {}
                    }
                }
                col = col.child(instr);
            } else if !detail.instructions_text.trim().is_empty() {
                col = col.child(
                    div()
                        .flex_shrink_0()
                        .p_5()
                        .rounded(r_lg())
                        .bg(rgb(palette().raised))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(caption("Instructions"))
                        .child(
                            div()
                                .text_size(fs(13.))
                                .line_height(fs(21.))
                                .child(detail.instructions_text.clone()),
                        ),
                );
            }

            // 3. Submission details
            let kv = |k: &'static str, v: String| {
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .py(px(4.))
                    .child(caption(k))
                    .child(
                        div()
                            .text_size(fs(12.))
                            .text_color(rgb(palette().foreground))
                            .child(v),
                    )
            };
            col = col.child(
                div()
                    .flex_shrink_0()
                    .px_5()
                    .py_4()
                    .rounded(r_lg())
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(tint(palette().foreground, 0x10))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex_shrink_0()
                            .mb_1()
                            .text_size(fs(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette().muted))
                            .child("Submission Details"),
                    )
                    .child(kv("Submission type", detail.submission_type.clone()))
                    .child(kv("Allowed files", detail.allowed_files.clone()))
                    .child(kv("Submissions", detail.submissions_rule.clone())),
            );

            // 4. My Work (File Upload + Comment + Submit)
            let mut work = div()
                .flex_shrink_0()
                .p_5()
                .rounded(r_lg())
                .bg(rgb(palette().raised))
                .border_1()
                .border_color(tint(palette().foreground, 0x14))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(fs(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("My Work"),
                        )
                        .child(
                            div()
                                .id("assign-pick-files")
                                .px_3()
                                .py(px(6.))
                                .rounded(r_md())
                                .bg(rgb(palette().panel))
                                .border_1()
                                .border_color(tint(palette().foreground, 0x18))
                                .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(fs(12.))
                                .child(
                                    icon("paperclip")
                                        .size(px(14.))
                                        .text_color(rgb(palette().accent)),
                                )
                                .child("Add Files")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.pick_assignment_files(cx);
                                })),
                        ),
                );

            if a.selected_files.is_empty() {
                work = work.child(
                    div()
                        .id("assign-empty-pick")
                        .flex_shrink_0()
                        .py_5()
                        .px_4()
                        .rounded(r_md())
                        .bg(rgb(palette().panel))
                        .border_1()
                        .border_color(tint(palette().foreground, 0x12))
                        .hover(|s| s.border_color(tint(palette().accent, 0x88)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .text_size(fs(12.))
                        .text_color(rgb(palette().muted))
                        .child(
                            icon("download")
                                .size(px(14.))
                                .text_color(rgb(palette().muted)),
                        )
                        .child("Click to select files to upload")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pick_assignment_files(cx);
                        })),
                );
            } else {
                let mut files_col = div().flex_shrink_0().flex().flex_col().gap_2();
                for (ix, path) in a.selected_files.iter().enumerate() {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file")
                        .to_owned();
                    files_col = files_col.child(
                        div()
                            .flex_shrink_0()
                            .px_3()
                            .py_2()
                            .rounded(r_md())
                            .bg(rgb(palette().panel))
                            .border_1()
                            .border_color(tint(palette().foreground, 0x14))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        icon("file_text")
                                            .size(px(14.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(fs(12.))
                                            .truncate()
                                            .child(fname),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("remove-staged", ix))
                                    .size(px(24.))
                                    .rounded(r_sm())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(tint(palette().red, 0x22)))
                                    .child(
                                        icon("close")
                                            .size(px(12.))
                                            .text_color(rgb(palette().muted)),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(av) = &mut this.assignment
                                            && ix < av.selected_files.len()
                                        {
                                            av.selected_files.remove(ix);
                                            cx.notify();
                                        }
                                    })),
                            ),
                    );
                }
                work = work.child(files_col);
            }

            let comment_active = a.editing_comment;
            work = work
                .child(
                    div()
                        .id("assign-comment-input")
                        .flex_shrink_0()
                        .min_h(px(64.))
                        .px_3()
                        .py_2()
                        .rounded(r_md())
                        .bg(rgb(palette().panel))
                        .border_1()
                        .border_color(if comment_active {
                            tint(palette().accent, 0xcc)
                        } else {
                            tint(palette().foreground, 0x14)
                        })
                        .cursor_text()
                        .text_size(fs(12.))
                        .text_color(rgb(if a.comment.is_empty() {
                            palette().muted
                        } else {
                            palette().foreground
                        }))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(av) = &mut this.assignment {
                                av.editing_comment = true;
                                cx.notify();
                            }
                        }))
                        .child(if a.comment.is_empty() {
                            if comment_active {
                                "Optional comment…|".to_owned()
                            } else {
                                "Comments (optional)…".to_owned()
                            }
                        } else if comment_active {
                            format!("{}|", a.comment)
                        } else {
                            a.comment.clone()
                        }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            crate::ui::button_icon(
                                "assign-submit-btn", "upload",
                                if a.submitting {
                                    "Submitting…"
                                } else {
                                    "Submit"
                                },
                            )
                            .bg(rgb(palette().accent))
                            .text_color(rgb(palette().background))
                            .border_color(rgb(palette().accent))
                            .when(a.submitting || a.selected_files.is_empty(), |s| s.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.submit_assignment_work(cx);
                            })),
                        )
                        .when_some(a.success.clone(), |s, msg| {
                            s.child(
                                div()
                                    .text_size(fs(12.))
                                    .text_color(rgb(palette().green))
                                    .child(msg),
                            )
                        }),
                );

            if let Some(err) = &a.error {
                work = work.child(
                    div()
                        .flex_shrink_0()
                        .p_3()
                        .rounded(r_sm())
                        .bg(tint(palette().red, 0x18))
                        .text_size(fs(12.))
                        .text_color(rgb(palette().red))
                        .child(err.clone()),
                );
            }
            col = col.child(work);

            // 5. Past Submissions & Feedback
            if !detail.submissions.is_empty() || detail.score.is_some() || detail.feedback_text.is_some() {
                let mut subs_section = div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(fs(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette().muted))
                            .child(format!("Submissions ({})", detail.submissions.len())),
                    );

                if detail.score.is_some() || detail.feedback_text.is_some() {
                    subs_section = subs_section.child(
                        div()
                            .flex_shrink_0()
                            .p_4()
                            .rounded(r_lg())
                            .bg(tint(palette().green, 0x14))
                            .border_1()
                            .border_color(tint(palette().green, 0x33))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when_some(detail.score.clone(), |s, sc| {
                                s.child(
                                    div()
                                        .text_size(fs(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette().green))
                                        .child(format!("Score: {sc}")),
                                )
                            })
                            .when_some(detail.feedback_text.clone(), |s, fb| {
                                s.child(
                                    div()
                                        .text_size(fs(13.))
                                        .line_height(fs(20.))
                                        .child(fb),
                                )
                            }),
                    );
                }

                for (six, sub) in detail.submissions.iter().enumerate() {
                    let sub_date = sub
                        .submission_date
                        .as_deref()
                        .map(format_iso_short)
                        .unwrap_or_default();
                    let mut scard = div()
                        .flex_shrink_0()
                        .p_4()
                        .rounded(r_lg())
                        .bg(rgb(palette().raised))
                        .border_1()
                        .border_color(tint(palette().foreground, 0x10))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(fs(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(format!("Submission {}", six + 1)),
                                        )
                                        .child(pill(
                                            if detail.score.is_some() {
                                                "EVALUATED"
                                            } else {
                                                "PENDING"
                                            },
                                            if detail.score.is_some() {
                                                palette().green
                                            } else {
                                                palette().muted
                                            },
                                        )),
                                )
                                .child(caption(sub_date)),
                        );
                    if !sub.comment_text.is_empty() {
                        scard = scard.child(
                            div()
                                .flex_shrink_0()
                                .text_size(fs(12.))
                                .text_color(rgb(palette().muted))
                                .child(sub.comment_text.clone()),
                        );
                    }
                    for f in &sub.files {
                        let size_str = if f.size >= 1024 * 1024 {
                            format!("{:.1} MB", f.size as f64 / (1024.0 * 1024.0))
                        } else if f.size >= 1024 {
                            format!("{:.1} KB", f.size as f64 / 1024.0)
                        } else {
                            format!("{} B", f.size)
                        };
                        scard = scard.child(
                            div()
                                .flex_shrink_0()
                                .px_3()
                                .py_2()
                                .rounded(r_sm())
                                .bg(rgb(palette().panel))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            icon("file_text")
                                                .size(px(13.))
                                                .text_color(rgb(palette().blue)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(fs(12.))
                                                .truncate()
                                                .child(f.file_name.clone()),
                                        ),
                                )
                                .child(caption(size_str)),
                        );
                    }
                    subs_section = subs_section.child(scard);
                }
                col = col.child(subs_section);
            }
        } else if let Some(err) = &a.error {
            col = col.child(
                div()
                    .flex_shrink_0()
                    .p_5()
                    .rounded(r_md())
                    .bg(tint(palette().red, 0x18))
                    .border_1()
                    .border_color(tint(palette().red, 0x44))
                    .text_size(fs(13.))
                    .text_color(rgb(palette().red))
                    .child(err.clone()),
            );
        }

        let scroll = div()
            .id("assignment-scroll")
            .track_scroll(&a.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_7()
            .py_6()
            .flex()
            .flex_col()
            .items_center()
            .child(col.max_w(px(960.)));

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(scroll)
            .into_any_element()
    }

}
