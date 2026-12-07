//! Document previewer for PDF, Word, PowerPoint (via MuPDF -> Rune `Pixels`), and native Excel/ODS workbooks.
use crate::{
    RustZone, motion, office, platform,
    theme::palette,
    ui::{
        button, button_icon, caption, contrast_text, divider_color, divider_subtle, font_mono,
        font_ui, glass_capsule, glass_circle_button, glass_tokens, icon, icon_button, pill, r_md,
        r_pill, r_sm, rgb, scroll_spec, tint,
    },
};
use rune::{Cursor, El, MagnifyEvent, ScrollPos, SurfaceFit, Tx, WheelEvent, col, el, row, text};
use std::sync::Arc;

impl RustZone {
    pub fn doc_preview_view(
        &self,
        viewport_w: f32,
        viewport_h: f32,
        is_mobile: bool,
        safe_area: [f32; 4],
    ) -> El {
        let [safe_top, safe_right, safe_bottom, safe_left] = safe_area;
        let p = palette();
        let Some(prev) = &self.doc_preview else {
            return el();
        };
        let topic = Arc::clone(&prev.topic);
        let course_id = self.course.as_ref().map_or(0, |c| c.id);
        let tid = topic.topic_id;
        let title_note = topic.title.clone();
        let local_path = prev.local_path.clone();
        let zoom_pct = (prev.zoom * 100.0).round() as i32;

        let mut zoom_tools = row().items_center().gap(4.0);
        if prev.pdf_path.is_some() {
            zoom_tools = zoom_tools
                .child(
                    icon_button("preview/zoom-out", "minus", "Zoom out (-)")
                        .on_press_tx(|s: &mut RustZone, tx: &mut Tx| {
                            s.adjust_preview_zoom(-0.15, None, tx);
                        }),
                )
                .child(
                    button("preview/zoom-reset", format!("{zoom_pct}%")).on_press_tx(
                        |s: &mut RustZone, tx: &mut Tx| {
                            s.adjust_preview_zoom(0.0, None, tx);
                        },
                    ),
                )
                .child(
                    icon_button("preview/zoom-in", "plus", "Zoom in (+)")
                        .on_press_tx(|s: &mut RustZone, tx: &mut Tx| {
                            s.adjust_preview_zoom(0.15, None, tx);
                        }),
                )
                .child(
                    button(
                        "preview/text-mode",
                        if prev.text_mode { "Pages" } else { "Text" },
                    )
                    .on_press(|s: &mut RustZone| {
                        if let Some(pr) = &mut s.doc_preview {
                            pr.text_mode = !pr.text_mode;
                        }
                    }),
                );
        }

        let is_pinned = self.state.is_topic_pinned(course_id, tid);
        let mut action_tools = row()
            .items_center()
            .gap(if is_mobile { 2.0 } else { 6.0 })
            .child(
                icon_button(
                    "preview/pin",
                    if is_pinned { "star_filled" } else { "star" },
                    if is_pinned {
                        "Unpin from dashboard"
                    } else {
                        "Pin to dashboard"
                    },
                )
                .on_press(move |s: &mut RustZone| s.toggle_pin_topic_ui(course_id, tid)),
            )
            .child(
                icon_button("preview/note", "file_text", "Topic notes").on_press(
                    move |s: &mut RustZone| {
                        s.open_note_editor(course_id, tid, title_note.clone());
                    },
                ),
            );

        if let Some(path) = local_path {
            let p_open = path.clone();
            let p_reveal = path.clone();
            let p_copy = path.clone();
            let copy_label = topic.title.clone();
            if !cfg!(target_os = "android") {
                action_tools = action_tools
                    .child(
                        icon_button("preview/copy", "copy", "Yank file to clipboard (y)").on_press(
                            move |s: &mut RustZone| {
                                s.yank_file_to_clipboard(&p_copy, &copy_label);
                            },
                        ),
                    )
                    .child(
                        icon_button("preview/folder", "folder_open", "Show in folder").on_press(
                            move |_: &mut RustZone| {
                                let _ = platform::show_in_folder(&p_reveal);
                            },
                        ),
                    );
            }
            if is_mobile {
                action_tools = action_tools.child(
                    icon_button("preview/open-ext", "external", "Open in external app").on_press(
                        move |_: &mut RustZone| {
                            let _ = platform::open_target(&p_open);
                        },
                    ),
                );
            } else {
                action_tools = action_tools.child(
                    button_icon("preview/open-ext", "external", "Open").on_press(
                        move |_: &mut RustZone| {
                            let _ = platform::open_target(&p_open);
                        },
                    ),
                );
            }
        }

        let toolbar = if is_mobile {
            let (glass_fill, glass_rim, glass_shadow) = glass_tokens();
            let mut right_tools = row().items_center().gap(6.0).shrink_by(0.0);
            if prev.pdf_path.is_some() && (prev.zoom - 1.0).abs() > 0.02 {
                right_tools = right_tools.child(motion::interactive(
                    el().key("preview/zoom-reset")
                        .h(36.0)
                        .px(10.0)
                        .center()
                        .radius(18.0)
                        .continuous_corners()
                        .fill(glass_fill)
                        .border(1.0, glass_rim)
                        .shadow(4.0, 14.0, glass_shadow)
                        .cursor(Cursor::Pointer)
                        .on_press_tx(|s: &mut RustZone, tx: &mut Tx| {
                            s.adjust_preview_zoom(0.0, None, tx);
                        })
                        .child(
                            text(format!("{zoom_pct}%"))
                                .font(font_mono(11.5, 600.0))
                                .color(rgb(p.foreground)),
                        ),
                ));
            }
            let mut actions_inner = row().items_center().gap(2.0);
            if prev.pdf_path.is_some() {
                actions_inner = actions_inner.child(
                    icon_button(
                        "preview/text-mode",
                        if prev.text_mode { "layers" } else { "type" },
                        if prev.text_mode { "Page view" } else { "Text view" },
                    )
                    .on_press(|s: &mut RustZone| {
                        if let Some(pr) = &mut s.doc_preview {
                            pr.text_mode = !pr.text_mode;
                        }
                    }),
                );
            }
            actions_inner = actions_inner.child(action_tools);
            right_tools = right_tools.child(glass_capsule(actions_inner));

            row()
                .key("preview/toolbar")
                .w_full()
                .pt(safe_top + 8.0)
                .pb(8.0)
                .pl(safe_left + 12.0)
                .pr(safe_right + 12.0)
                .items_center()
                .gap(10.0)
                .fill(rgb(p.background))
                .child(
                    glass_circle_button("preview/back", "back", "Back")
                        .on_press(|s: &mut RustZone| s.navigate_back()),
                )
                .child(
                    text(topic.title.as_str())
                        .font(font_ui(14.5, 600.0))
                        .color(rgb(p.foreground))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(right_tools)
        } else {
            row()
                .key("preview/toolbar")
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
                        .gap(10.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(topic.title.as_str())
                                .font(font_ui(14.5, 600.0))
                                .color(rgb(p.foreground))
                                .truncate(),
                        )
                        .child(pill(prev.kind.clone(), p.accent))
                        .child(if prev.total_pages > 0 {
                            text(format!("Page {} / {}", prev.total_pages, prev.total_pages))
                                .min_w(96.0)
                                .shrink_by(0.0)
                                .font(font_ui(12.0, 500.0))
                                .color(rgb(p.muted))
                                .live_text(&prev.page_label)
                        } else {
                            el()
                        }),
                )
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(zoom_tools)
                        .child(action_tools),
                )
        };

        let body = if prev.loading {
            crate::ui::loading_state("spinner/preview", "Preparing preview…")
        } else if let Some(err) = &prev.error {
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(10.0)
                .child(icon("lock", 26.0, rgb(p.red)))
                .child(caption(err.clone()))
        } else if let Some(office::NativeOfficeDoc::Workbook(sheets)) = &prev.office {
            self.render_native_workbook(sheets, prev.active_sheet)
        } else if prev.text_mode {
            let mut text_col = col()
                .w_full()
                .max_w(820.0)
                .gap(18.0);
            for (ix, page_txt) in prev.page_texts.iter().enumerate() {
                let copy_txt = page_txt.clone();
                text_col = text_col.child(
                    col()
                        .key(format!("preview-txt/{ix}"))
                        .w_full()
                        .padding(18.0)
                        .gap(10.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, divider_subtle())
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .child(caption(format!("Page {}", ix + 1)))
                                .child(
                                    button(format!("preview-copy/{ix}"), "Copy page").on_press_tx(
                                        move |s: &mut RustZone, tx: &mut Tx| {
                                            tx.copy(copy_txt.clone());
                                            s.push_toast(format!("Copied page {} text", ix + 1));
                                        },
                                    ),
                                ),
                        )
                        .child(
                            text(page_txt.as_str())
                                .font(font_ui(13.0, 400.0))
                                .color(rgb(p.foreground))
                                .wrap()
                                .selectable(true),
                        ),
                );
            }
            col()
                .key("scroll/preview-text")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(scroll_spec())
                .child(
                    col()
                        .w_full()
                        .items_center()
                        .px(if is_mobile { 12.0 } else { 24.0 })
                        .py(if is_mobile { 14.0 } else { 24.0 })
                        .child(text_col),
                )
        } else {
            let pad_x = if is_mobile { 10.0 } else { 24.0 };
            let pad_y = if is_mobile { 12.0 } else { 24.0 };
            let page_gap = if is_mobile { 12.0 } else { 18.0 };
            let base_page_w = if viewport_w > 0.0 && (is_mobile || viewport_w < 868.0) {
                (viewport_w - pad_x * 2.0).max(240.0)
            } else {
                820.0
            };
            let page_w = (base_page_w * prev.zoom).clamp(220.0, 1800.0);
            let content_w = (page_w + pad_x * 2.0).max(viewport_w);
            let mut pages_col = col()
                .w(content_w)
                .items_center()
                .px(pad_x)
                .pt(pad_y)
                .pb(pad_y + if is_mobile { safe_bottom + 64.0 } else { 0.0 })
                .gap(page_gap)
                .motion(rune::Spring::NONE);

            let mut page_bottoms = Vec::with_capacity(prev.total_pages);
            let mut cursor_y = pad_y;
            for ix in 0..prev.total_pages {
                let aspect = prev.page_layouts.get(ix).map_or(1.414, |l| l.aspect);
                let page_h = (page_w * aspect).max(160.0);
                cursor_y += page_h + page_gap;
                page_bottoms.push(cursor_y);

                if let Some(px) = prev.page_images.get(&ix) {
                    pages_col = pages_col.child(
                        el().key(format!("pdf-page/{ix}"))
                            .size(page_w, page_h)
                            .radius(r_sm())
                            .clip_rounded(r_sm())
                            .fill(rgb(0xffffff))
                            .pixels_fit(px, SurfaceFit::Fit),
                    );
                } else {
                    pages_col = pages_col.child(
                        el().key(format!("pdf-placeholder/{ix}"))
                            .size(page_w, page_h)
                            .radius(r_sm())
                            .fill(rgb(p.panel))
                            .border(1.0, divider_subtle())
                            .center()
                            .child(caption(format!("Rendering page {}…", ix + 1))),
                    );
                }
            }

            let total_pages = prev.total_pages;
            let page_label = prev.page_label.clone();
            let scroll_pos = Arc::clone(&prev.scroll_pos);
            let last_scroll_window = Arc::clone(&prev.last_scroll_window);
            let tx_msg = self.tx_msg.clone();
            let waker = self.waker.clone();
            let nav = self.navigation;
            col()
                .key("scroll/preview")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll_xy()
                .on_scroll_offset(move |pos: ScrollPos| {
                    if let Ok(mut g) = scroll_pos.lock() {
                        *g = (pos.offset, pos.viewport);
                    }
                    if total_pages == 0 {
                        return;
                    }
                    let y = pos.offset[1] + 120.0;
                    let ix = page_bottoms
                        .iter()
                        .position(|&b| y < b)
                        .unwrap_or(total_pages - 1);
                    if is_mobile {
                        page_label.set(format!("{} / {total_pages}", ix + 1));
                    } else {
                        page_label.set(format!("Page {} / {total_pages}", ix + 1));
                    }

                    let top_y = pos.offset[1].max(0.0);
                    let bot_y = top_y + pos.viewport[1].max(400.0);
                    let first_vis = page_bottoms
                        .iter()
                        .position(|&b| top_y < b)
                        .unwrap_or(total_pages - 1);
                    let last_vis = page_bottoms
                        .iter()
                        .position(|&b| bot_y < b)
                        .unwrap_or(total_pages - 1);
                    let want_start = first_vis.saturating_sub(1);
                    let want_end = (last_vis + 3).min(total_pages);
                    let should_notify = last_scroll_window
                        .lock()
                        .map(|mut g| {
                            if *g != (want_start, want_end) {
                                *g = (want_start, want_end);
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if should_notify {
                        let _ = tx_msg.try_send(crate::AppMsg::DocPreviewEnsurePages {
                            nav,
                            start: want_start,
                            end: want_end,
                        });
                        if let Some(w) = &waker {
                            w();
                        }
                    }
                })
                .on_magnify(|s: &mut RustZone, ev: MagnifyEvent, tx: &mut Tx| {
                    if ev.delta.abs() > 0.0001 {
                        let current = s.doc_preview.as_ref().map_or(1.0, |pr| pr.zoom);
                        s.adjust_preview_zoom(current * ev.delta, Some((ev.x, ev.y)), tx);
                    }
                    true
                })
                .on_wheel(|s: &mut RustZone, ev: WheelEvent, tx: &mut Tx| {
                    if ev.mods.ctrl || ev.mods.cmd {
                        let delta = if ev.dy > 0.0 {
                            0.12
                        } else if ev.dy < 0.0 {
                            -0.12
                        } else {
                            0.0
                        };
                        if delta != 0.0 {
                            s.adjust_preview_zoom(delta, Some((ev.x, ev.y)), tx);
                        }
                        return true;
                    }
                    false
                })
                .child(pages_col)
        };

        let content = col()
            .w_full()
            .h_full()
            .grow(1.0)
            .min_h(0.0)
            .child(toolbar)
            .child(body);

        if is_mobile
            && prev.total_pages > 0
            && !prev.text_mode
            && !prev.loading
            && prev.error.is_none()
            && viewport_w > 0.0
            && viewport_h > 0.0
        {
            let (glass_fill, glass_rim, glass_shadow) = glass_tokens();
            let digits = prev.total_pages.to_string().len().max(1);
            let wide_sample = format!("{} / {}", "8".repeat(digits), "8".repeat(digits));
            let pill_w = (digits as f32 * 16.0 + 44.0).max(76.0);
            let pill_h = 34.0;
            let pill_left = ((viewport_w - pill_w) * 0.5).max(12.0);
            let pill_top = (viewport_h - pill_h - safe_bottom.max(10.0) - 16.0).max(0.0);

            el().w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(content)
                .child(
                    el().key("preview/page-pill")
                        .absolute(pill_left, pill_top)
                        .size(pill_w, pill_h)
                        .center()
                        .radius(pill_h * 0.5)
                        .continuous_corners()
                        .backdrop_blur(24.0)
                        .fill(glass_fill)
                        .border(1.0, glass_rim)
                        .shadow(8.0, 24.0, glass_shadow)
                        .child(
                            text(wide_sample)
                                .font(font_mono(12.0, 600.0))
                                .color(rgb(p.foreground))
                                .live_text(&prev.page_label),
                        ),
                )
        } else {
            content
        }
    }

    fn render_native_workbook(&self, sheets: &[office::Sheet], active_sheet: usize) -> El {
        let p = palette();
        let mut tabs = row().w_full().px(20.0).py(10.0).gap(6.0).flex_wrap();
        for (ix, sheet) in sheets.iter().enumerate() {
            let active = ix == active_sheet;
            tabs = tabs.child(motion::interactive(
                el().key(format!("sheet/{ix}"))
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
                    .on_press(move |s: &mut RustZone| {
                        if let Some(pr) = &mut s.doc_preview {
                            pr.active_sheet = ix;
                        }
                    })
                    .child(
                        text(sheet.name.as_str())
                            .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                            .color(if active {
                                contrast_text(p.accent)
                            } else {
                                rgb(p.muted)
                            }),
                    ),
            ));
        }

        let mut table = col().w_full().px(20.0).py(12.0).gap(2.0);
        if let Some(sheet) = sheets.get(active_sheet) {
            for (r_ix, r) in sheet.rows.iter().take(200).enumerate() {
                let mut trow = row()
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .gap(12.0)
                    .fill(if r_ix == 0 {
                        rgb(p.raised)
                    } else if r_ix % 2 == 1 {
                        rgb(p.panel)
                    } else {
                        rgb(p.background)
                    })
                    .border_sides([0.0, 0.0, 1.0, 0.0], divider_subtle());
                for cell in r.iter().take(16) {
                    trow = trow.child(
                        text(cell.as_str())
                            .font(font_mono(11.5, if r_ix == 0 { 600.0 } else { 400.0 }))
                            .color(rgb(p.foreground))
                            .w(130.0)
                            .truncate(),
                    );
                }
                table = table.child(trow);
            }
        }

        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(tabs)
            .child(
                col()
                    .key("scroll/workbook")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(scroll_spec())
                    .child(table),
            )
    }
}
