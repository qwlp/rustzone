#[allow(unused_imports)]
use crate::{
    CourseTab, PaletteItem, RustZone, View,
    api::{Course, Module, format_iso_short},
    cache::{CourseViewMode, ResourceViewMode},
    office::NativeOfficeDoc,
    scroll,
    theme::palette,
    ui::{
        Hint, button, caption, fs, icon, icon_button, icon_control, pill, r_lg, r_md, r_pill,
        r_sm, tint,
    },
};
#[allow(unused_imports)]
use super::{kind_icon_and_color, topic_icon_and_color};
use gpui::{canvas, div, img, prelude::*, px, rgb, *};
#[allow(unused_imports)]
use std::{sync::Arc, time::Duration};

impl RustZone {
    /// Unified native viewer:
    /// - Pure-Rust selectable DOCX (`docx-rs`), PPTX (`zip`+`quick-xml`), and XLSX/XLS/ODS (`calamine`)
    /// - Interactive selectable PDF viewer (`pdftoppm` + `pdftotext -bbox-layout` word hit-testing & highlights)
    pub(crate) fn doc_preview_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(prev) = &self.doc_preview else {
            return div().into_any_element();
        };
        let topic = Arc::clone(&prev.topic);
        let dl_topic = Arc::clone(&topic);
        let local_path = prev.local_path.clone();
        let (_, kind_col) = kind_icon_and_color(&prev.kind);
        let is_office = prev.office.is_some();
        let page_count = prev.loaded_pages;
        let total_pages = prev.total_pages.max(page_count);
        let remaining_pages = total_pages.saturating_sub(page_count);
        let zoom_pct = (prev.zoom * 100.0).round() as u32;
        let query_trimmed = self.query.trim().to_owned();
        let matching_pages = self.preview_matching_pages();
        let match_count = matching_pages.len();
        let selected_words = self
            .selected_preview_text()
            .map(|t| t.split_whitespace().count())
            .filter(|&n| n > 0);
        let current_page = if page_count > 0 {
            let page_w = (820.0 * prev.zoom).clamp(480.0, 2050.0);
            let scroll_y = (-f32::from(prev.pdf_scroll.offset().y)).max(0.0) + 120.0;
            let mut acc = 16.0f32;
            let mut cur = page_count;
            for i in 0..page_count {
                let aspect = prev
                    .page_layouts
                    .get(i)
                    .map(|l| l.aspect)
                    .unwrap_or(1.414);
                acc += page_w * aspect + 20.0;
                if scroll_y < acc {
                    cur = i + 1;
                    break;
                }
            }
            cur.min(total_pages)
        } else {
            0
        };
        let subtitle_count = match &prev.office {
            Some(NativeOfficeDoc::Workbook(sh)) => format!("{} sheets", sh.len()),
            None if page_count > 0 => format!("Page {current_page} / {total_pages}"),
            None => String::new(),
        };

        let toolbar = div()
            .h(px(48.))
            .flex_shrink_0()
            .px_4()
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
                        icon_button("close-preview", "back", "Back · Esc")
                            .size(px(30.))
                            .on_click(cx.listener(|this, _, _, cx| this.close_doc_preview(cx))),
                    )
                    .child(pill(prev.kind.clone(), kind_col))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(fs(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(topic.title.clone()),
                    )
                    .when(!subtitle_count.is_empty(), |s| s.child(caption(subtitle_count))),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    // Compact copy icon when words/blocks are selected
                    .when_some(selected_words, |s, count| {
                        s.child(
                            icon_control(
                                "preview-copy-selection",
                                "Copy selection · Ctrl+C",
                                icon("copy")
                                    .size(px(14.))
                                    .text_color(rgb(palette().green)),
                            )
                            .size(px(30.))
                            .bg(tint(palette().green, 0x22))
                            .tooltip(move |_, cx| {
                                cx.new(|_| Hint(format!("Copy {count} words · Ctrl+C").into()))
                                    .into()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_preview_selection(cx);
                            })),
                        )
                    })
                    // PDF search match navigation (only when searching)
                    .when(!is_office && !query_trimmed.is_empty(), |s| {
                        let badge = if match_count == 0 {
                            "0".into()
                        } else {
                            format!(
                                "{}/{}",
                                prev.match_index.min(match_count - 1) + 1,
                                match_count,
                            )
                        };
                        s.child(
                            div()
                                .px_2()
                                .py(px(3.))
                                .rounded(r_sm())
                                .bg(tint(
                                    if match_count > 0 {
                                        palette().accent
                                    } else {
                                        palette().red
                                    },
                                    0x1e,
                                ))
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(fs(11.))
                                        .text_color(rgb(if match_count > 0 {
                                            palette().accent
                                        } else {
                                            palette().red
                                        }))
                                        .child(badge),
                                )
                                .when(match_count > 1, |s| {
                                    s.child(
                                        div()
                                            .id("preview-match-prev")
                                            .px_1()
                                            .cursor_pointer()
                                            .text_size(fs(11.))
                                            .child("↑")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.jump_preview_match(-1, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("preview-match-next")
                                            .px_1()
                                            .cursor_pointer()
                                            .text_size(fs(11.))
                                            .child("↓")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.jump_preview_match(1, cx);
                                            })),
                                    )
                                }),
                        )
                    })
                    // Compact PDF Text View toggle icon
                    .when(!is_office && !prev.page_texts.is_empty(), |s| {
                        let active = prev.text_mode;
                        s.child(
                            icon_control(
                                "preview-text-mode",
                                if active { "Page View" } else { "Text View" },
                                icon(if active { "layers" } else { "file_text" })
                                    .size(px(14.))
                                    .text_color(if active {
                                        rgb(palette().accent).into()
                                    } else {
                                        tint(palette().foreground, 0xc0)
                                    }),
                            )
                            .size(px(30.))
                            .when(active, |s| s.bg(tint(palette().accent, 0x22)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(p) = &mut this.doc_preview {
                                    p.text_mode = !p.text_mode;
                                }
                                cx.notify();
                            })),
                        )
                    })
                    // Compact zoom pill (only shows %; Ctrl+±/0 or click to reset)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .rounded(r_sm())
                            .bg(rgb(palette().raised))
                            .child(
                                div()
                                    .id("preview-zoom-out")
                                    .px(px(6.))
                                    .py(px(4.))
                                    .cursor_pointer()
                                    .text_size(fs(12.))
                                    .hover(|s| s.text_color(rgb(palette().accent)))
                                    .child("−")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_preview_zoom(-0.15, None, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("preview-zoom-reset")
                                    .px(px(2.))
                                    .py(px(4.))
                                    .cursor_pointer()
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().muted))
                                    .hover(|s| s.text_color(rgb(palette().foreground)))
                                    .child(format!("{zoom_pct}%"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_preview_zoom(0.0, None, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("preview-zoom-in")
                                    .px(px(6.))
                                    .py(px(4.))
                                    .cursor_pointer()
                                    .text_size(fs(12.))
                                    .hover(|s| s.text_color(rgb(palette().accent)))
                                    .child("+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_preview_zoom(0.15, None, cx);
                                    })),
                            ),
                    )
                    .when_some(local_path, |s, path| {
                        s.child(
                            icon_button("preview-open-ext", "external", "Open in external app")
                                .size(px(30.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if std::process::Command::new("xdg-open")
                                        .arg(&path)
                                        .spawn()
                                        .is_err()
                                    {
                                        this.error = Some("Could not open file externally.".into());
                                        cx.notify();
                                    }
                                })),
                        )
                    })
                    .child(
                        icon_button("preview-save-file", "download", "Save to Downloads")
                            .size(px(30.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.resource(Arc::clone(&dl_topic), false, cx);
                            })),
                    ),
            );

        let body: AnyElement = if prev.loading && prev.loaded_pages == 0 && prev.office.is_none() {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .pt_12()
                .child(
                    div()
                        .px_5()
                        .py_4()
                        .rounded(r_md())
                        .bg(rgb(palette().raised))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            icon("refresh")
                                .size(px(16.))
                                .text_color(rgb(palette().accent))
                                .with_animation(
                                    "preview-spin",
                                    Animation::new(Duration::from_millis(850)).repeat(),
                                    |svg, t| {
                                        svg.with_transformation(Transformation::rotate(percentage(
                                            t,
                                        )))
                                    },
                                ),
                        )
                        .child(
                            div()
                                .text_size(fs(13.))
                                .text_color(rgb(palette().muted))
                                .child(format!("Opening {}…", prev.kind)),
                        ),
                )
                .into_any_element()
        } else if let Some(err) = &prev.error {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .pt_8()
                .child(
                    div()
                        .max_w(px(560.))
                        .p_5()
                        .rounded(r_md())
                        .bg(tint(palette().red, 0x18))
                        .border_1()
                        .border_color(tint(palette().red, 0x44))
                        .text_size(fs(13.))
                        .text_color(rgb(palette().red))
                        .child(err.clone()),
                )
                .into_any_element()
        } else if let Some(office_doc) = &prev.office {
            self.render_native_office(office_doc, prev, cx)
        } else if prev.text_mode {
            self.render_pdf_text_mode(prev, cx)
        } else {
            self.render_selectable_pdf_pages(prev, &topic.title, remaining_pages, page_count, total_pages, cx)
        };

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(body)
            .into_any_element()
    }

    fn render_selectable_pdf_pages(
        &self,
        prev: &crate::DocPreview,
        _doc_title: &str,
        remaining_pages: usize,
        page_count: usize,
        total_pages: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let load_more_bar = if !prev.loading && remaining_pages > 0 {
            let next_batch = remaining_pages.min(crate::preview::PAGE_CHUNK_SIZE);
            Some(
                div()
                    .flex_shrink_0()
                    .px_5()
                    .py_2()
                    .border_t_1()
                    .border_color(tint(palette().foreground, 0x10))
                    .bg(rgb(palette().panel))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(caption(format!(
                        "Showing {page_count} of {total_pages} pages ({remaining_pages} more available)"
                    )))
                    .child(
                        div()
                            .id("preview-load-next")
                            .px_3()
                            .py(px(5.))
                            .rounded(r_md())
                            .bg(tint(palette().accent, 0x22))
                            .hover(|s| s.bg(tint(palette().accent, 0x34)))
                            .cursor_pointer()
                            .text_size(fs(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette().accent))
                            .child(if prev.loading_more {
                                "Loading pages…".into()
                            } else {
                                format!("Load next {next_batch} pages")
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_more_preview_pages(false, cx);
                            })),
                    )
                    .when(remaining_pages > crate::preview::PAGE_CHUNK_SIZE, |s| {
                        s.child(
                            div()
                                .id("preview-load-all")
                                .px_3()
                                .py(px(5.))
                                .rounded(r_md())
                                .bg(rgb(palette().raised))
                                .hover(|s| s.bg(tint(palette().foreground, 0x16)))
                                .cursor_pointer()
                                .text_size(fs(12.))
                                .text_color(rgb(palette().foreground))
                                .child(format!("Load all {remaining_pages}"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.load_more_preview_pages(true, cx);
                                })),
                        )
                    }),
            )
        } else {
            None
        };

        let page_w = (820.0 * prev.zoom).clamp(480.0, 2050.0);
        let vp_w: f32 = prev.viewport_bounds.get().size.width.into();
        let content_w = (page_w + 48.0).max(vp_w);
        let q = self.query.trim().to_lowercase();
        let vp_bounds_cell = std::rc::Rc::clone(&prev.viewport_bounds);

        let mut pages_col = div()
            .flex_shrink_0()
            .w(px(content_w))
            .py_4()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(20.));

        for ix in 0..prev.loaded_pages {
            let layout = prev.page_layouts.get(ix);
            let aspect = layout.map(|l| l.aspect).unwrap_or(1.414);
            let page_h = page_w * aspect;
            let is_match = !q.is_empty()
                && prev
                    .page_texts
                    .get(ix)
                    .is_some_and(|t| t.to_lowercase().contains(&q));
            let bounds_map = std::rc::Rc::clone(&prev.page_bounds);
            let bounds_for_down = std::rc::Rc::clone(&prev.page_bounds);
            let bounds_for_move = std::rc::Rc::clone(&prev.page_bounds);
            let render_img = prev.page_images.get(&ix).cloned();

            let mut highlights = div().absolute().inset_0();
            if let Some(layout) = layout {
                if !q.is_empty() {
                    for w in &layout.words {
                        if w.text.to_lowercase().contains(&q) {
                            highlights = highlights.child(
                                div()
                                    .absolute()
                                    .left(px(w.x0 * page_w))
                                    .top(px(w.y0 * page_h))
                                    .w(px(((w.x1 - w.x0) * page_w).max(4.0)))
                                    .h(px(((w.y1 - w.y0) * page_h).max(10.0)))
                                    .rounded(px(2.))
                                    .bg(tint(palette().yellow, 0x66)),
                            );
                        }
                    }
                }
                if let Some((sel_page, a, b)) = prev.pdf_selection
                    && sel_page == ix
                {
                    let lo = a.min(b);
                    let hi = a.max(b).min(layout.words.len().saturating_sub(1));
                    for w in &layout.words[lo..=hi] {
                        highlights = highlights.child(
                            div()
                                .absolute()
                                .left(px(w.x0 * page_w))
                                .top(px(w.y0 * page_h))
                                .w(px(((w.x1 - w.x0) * page_w).max(4.0)))
                                .h(px(((w.y1 - w.y0) * page_h).max(10.0)))
                                .rounded(px(2.))
                                .bg(tint(palette().accent, 0x55)),
                        );
                    }
                }
            }

            pages_col = pages_col.child(
                div()
                    .id(("preview-page", ix))
                    .flex_shrink_0()
                    .relative()
                    .w(px(page_w))
                    .h(px(page_h))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .bg(rgb(0xffffff))
                    .shadow_md()
                    .when(is_match, |s| {
                        s.border_2().border_color(rgb(palette().accent))
                    })
                    .when(!is_match, |s| {
                        s.border_1().border_color(tint(palette().foreground, 0x16))
                    })
                    .cursor_text()
                    .when_some(render_img, |s, gpu_img| {
                        s.child(img(gpu_img).w(px(page_w)).h(px(page_h)))
                    })
                    .child(highlights)
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                bounds_map.borrow_mut().insert(ix, bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            let Some(b) = bounds_for_down.borrow().get(&ix).copied() else {
                                return;
                            };
                            let bw: f32 = b.size.width.into();
                            let bh: f32 = b.size.height.into();
                            if bw <= 1.0 || bh <= 1.0 {
                                return;
                            }
                            let mx: f32 = (ev.position.x - b.origin.x).into();
                            let my: f32 = (ev.position.y - b.origin.y).into();
                            let nx = (mx / bw).clamp(0.0, 1.0);
                            let ny = (my / bh).clamp(0.0, 1.0);

                            // Ctrl+Click (or single click on a PDF link) follows links & internal jumps.
                            let link_action = this
                                .doc_preview
                                .as_ref()
                                .and_then(|p| p.page_layouts.get(ix))
                                .and_then(|l| l.hit_link(nx, ny))
                                .map(|l| (l.dest_page, l.uri.clone()));
                            if ev.modifiers.control
                                && let Some((dest_page, uri)) = link_action
                            {
                                if let Some(target_page) = dest_page {
                                    this.scroll_pdf_to_page(target_page, cx);
                                } else if uri.starts_with("http://") || uri.starts_with("https://")
                                {
                                    this.open_url(&uri, cx);
                                }
                                return;
                            }

                            if let Some(prev) = &mut this.doc_preview
                                && let Some(layout) = prev.page_layouts.get(ix)
                                && let Some(word_ix) = layout.hit_word(nx, ny)
                            {
                                if ev.modifiers.shift
                                    && let Some((sp, anchor, _)) = prev.pdf_selection
                                    && sp == ix
                                {
                                    prev.pdf_selection = Some((ix, anchor, word_ix));
                                } else {
                                    prev.pdf_selection = Some((ix, word_ix, word_ix));
                                }
                                prev.pdf_dragging = true;
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                        let dragging = this
                            .doc_preview
                            .as_ref()
                            .is_some_and(|p| p.pdf_dragging);
                        if !dragging {
                            return;
                        }
                        let Some(b) = bounds_for_move.borrow().get(&ix).copied() else {
                            return;
                        };
                        let bw: f32 = b.size.width.into();
                        let bh: f32 = b.size.height.into();
                        if bw <= 1.0 || bh <= 1.0 {
                            return;
                        }
                        let mx: f32 = (ev.position.x - b.origin.x).into();
                        let my: f32 = (ev.position.y - b.origin.y).into();
                        let nx = (mx / bw).clamp(0.0, 1.0);
                        let ny = (my / bh).clamp(0.0, 1.0);
                        if let Some(prev) = &mut this.doc_preview
                            && let Some((sp, anchor, _)) = prev.pdf_selection
                            && sp == ix
                            && let Some(layout) = prev.page_layouts.get(ix)
                            && let Some(word_ix) = layout.hit_word(nx, ny)
                        {
                            prev.pdf_selection = Some((ix, anchor, word_ix));
                            cx.notify();
                        }
                    })),
            );
        }

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(rgb(palette().background))
            .flex()
            .flex_col()
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                if ev.modifiers.control {
                    cx.stop_propagation();
                    let dy: f32 = ev.delta.pixel_delta(px(20.)).y.into();
                    if dy.abs() > 0.5 {
                        this.adjust_preview_zoom(
                            if dy > 0.0 { 0.12 } else { -0.12 },
                            Some(ev.position),
                            cx,
                        );
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(p) = &mut this.doc_preview
                        && p.pdf_dragging
                    {
                        p.pdf_dragging = false;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("pdf-viewport")
                            .track_scroll(&prev.pdf_scroll)
                            .size_full()
                            .overflow_scroll()
                            .child(pages_col),
                    )
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                vp_bounds_cell.set(bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            .when_some(load_more_bar, |s, bar| s.child(bar))
            .into_any_element()
    }

    fn render_pdf_text_mode(
        &self,
        prev: &crate::DocPreview,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let q = self.query.trim().to_lowercase();
        let text_size = (14.5 * prev.zoom).clamp(12.0, 24.0);
        let mut col = div()
            .id("pdf-text-scroll")
            .track_scroll(&prev.office_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .items_center()
            .gap_4();

        for (ix, text) in prev.page_texts.iter().enumerate() {
            if !q.is_empty() && !text.to_lowercase().contains(&q) {
                continue;
            }
            let copy_text = text.clone();
            col = col.child(
                div()
                    .id(("pdf-text-page", ix))
                    .flex_shrink_0()
                    .w_full()
                    .max_w(px(780.))
                    .p_6()
                    .rounded(r_lg())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(tint(palette().foreground, 0x12))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(caption(format!("Page {}", ix + 1)))
                            .child(
                                div()
                                    .id(("pdf-text-copy", ix))
                                    .px_2()
                                    .py(px(3.))
                                    .rounded(r_sm())
                                    .bg(rgb(palette().raised))
                                    .hover(|s| s.text_color(rgb(palette().accent)))
                                    .cursor_pointer()
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().muted))
                                    .child("Copy page")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_text.clone(),
                                        ));
                                        this.status = format!("Copied page {} text", ix + 1);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .font_family(palette().font.clone())
                            .text_size(px(text_size))
                            .line_height(px(text_size * 1.6))
                            .text_color(rgb(palette().foreground))
                            .child(if text.is_empty() {
                                "(No selectable text on this page)".into()
                            } else {
                                text.clone()
                            }),
                    ),
            );
        }

        col.into_any_element()
    }

    fn render_native_office(
        &self,
        doc: &NativeOfficeDoc,
        prev: &crate::DocPreview,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let q = self.query.trim().to_lowercase();
        let zoom = prev.zoom;
        let selected = prev.selected_blocks;
        let is_selected = |ix: usize| -> bool {
            selected.is_some_and(|(a, b)| ix >= a.min(b) && ix <= a.max(b))
        };

        match doc {
            NativeOfficeDoc::Workbook(sheets) => {
                let active_ix = prev.active_sheet.min(sheets.len().saturating_sub(1));
                let mut tabs = div()
                    .flex_shrink_0()
                    .px_6()
                    .py_2()
                    .border_b_1()
                    .border_color(tint(palette().foreground, 0x10))
                    .flex()
                    .items_center()
                    .gap_2();
                for (s_ix, s) in sheets.iter().enumerate() {
                    let active = s_ix == active_ix;
                    tabs = tabs.child(
                        div()
                            .id(("sheet-tab", s_ix))
                            .px_3()
                            .py(px(5.))
                            .rounded(r_md())
                            .cursor_pointer()
                            .bg(if active {
                                tint(palette().accent, 0x24)
                            } else {
                                rgb(palette().raised)
                            })
                            .text_size(fs(12.))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if active {
                                palette().accent
                            } else {
                                palette().muted
                            }))
                            .child(s.name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(p) = &mut this.doc_preview {
                                    p.active_sheet = s_ix;
                                    p.selected_blocks = None;
                                }
                                cx.notify();
                            })),
                    );
                }

                let mut grid = div()
                    .id("office-sheet-scroll")
                    .track_scroll(&prev.office_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_1();

                if let Some(sheet) = sheets.get(active_ix) {
                    for (r_ix, row) in sheet.rows.iter().enumerate() {
                        if !q.is_empty()
                            && !row.iter().any(|c| c.to_lowercase().contains(&q))
                        {
                            continue;
                        }
                        let sel = is_selected(r_ix);
                        let mut row_el = div()
                            .id(("sheet-row", r_ix))
                            .flex_shrink_0()
                            .w_full()
                            .px_3()
                            .py_2()
                            .rounded(r_sm())
                            .bg(if sel {
                                tint(palette().accent, 0x24)
                            } else if r_ix == 0 {
                                rgb(palette().raised)
                            } else if r_ix % 2 == 0 {
                                tint(palette().foreground, 0x05)
                            } else {
                                rgba(0x00000000)
                            })
                            .border_b_1()
                            .border_color(tint(palette().foreground, 0x0c))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_3()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    if let Some(p) = &mut this.doc_preview {
                                        if ev.modifiers.shift
                                            && let Some((anchor, _)) = p.selected_blocks
                                        {
                                            p.selected_blocks = Some((anchor, r_ix));
                                        } else {
                                            p.selected_blocks = Some((r_ix, r_ix));
                                        }
                                        cx.notify();
                                    }
                                }),
                            );
                        for cell in row {
                            row_el = row_el.child(
                                div()
                                    .flex_1()
                                    .min_w(px(90.))
                                    .text_size(px(12.5 * zoom))
                                    .font_weight(if r_ix == 0 {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .truncate()
                                    .child(cell.clone()),
                            );
                        }
                        grid = grid.child(row_el);
                    }
                }

                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(tabs)
                    .child(grid)
                    .into_any_element()
            }
        }
    }
}
