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
use gpui::{div, img, prelude::*, px, rgb, *};
#[allow(unused_imports)]
use std::{sync::Arc, time::Duration};

impl RustZone {
    pub fn module_rows(
        &self,
        module: &Module,
        depth: usize,
        rows: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        let id = module.module_id;
        let expanded = self.expanded.contains(&id);
        let active = self.module == Some(id)
            && self.course_tab == CourseTab::Content
            && self.reader.is_none()
            && self.doc_preview.is_none()
            && self.assignment.is_none();
        let active_topic_id = self
            .reader
            .as_ref()
            .map(|r| r.topic.topic_id)
            .or_else(|| self.doc_preview.as_ref().map(|p| p.topic.topic_id))
            .or_else(|| {
                self.assignment
                    .as_ref()
                    .and_then(|a| a.topic.as_ref())
                    .map(|t| t.topic_id)
            });
        let title: SharedString = module.title.clone().into();
        let has_children = !module.topics.is_empty() || !module.modules.is_empty();
        let mut row = div()
            .id(("module", id))
            .h(px(36.))
            .pl(px(8. + depth as f32 * 14.))
            .pr_2()
            .mb(px(2.))
            .rounded(r_md())
            .flex()
            .items_center()
            .gap_2()
            .text_size(fs(12.))
            .font_weight(if active || depth == 0 {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .cursor_pointer()
            .when(active, |s| {
                s.bg(tint(palette().accent, 0x20))
                    .text_color(rgb(palette().accent))
            })
            .hover(|s| {
                if active {
                    s.bg(tint(palette().accent, 0x2a))
                } else {
                    s.bg(tint(palette().foreground, 0x0d))
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| this.select_module(Some(id), cx)));

        if has_children {
            row = row.child(
                icon_control(
                    ("expand", id),
                    "Expand or collapse",
                    icon("chevron")
                        .size(px(11.))
                        .text_color(rgb(palette().muted))
                        .with_transformation(Transformation::rotate(percentage(if expanded {
                            0.25
                        } else {
                            0.
                        }))),
                )
                .size(px(18.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.expanded.remove(&id) {
                        this.expanded.insert(id);
                    }
                    cx.notify();
                })),
            );
        } else {
            row = row.child(div().w(px(18.)));
        }

        row = row.child(
            icon(if module.is_locked {
                "lock"
            } else if expanded || active {
                "folder_open"
            } else {
                "folder"
            })
            .size(px(14.))
            .text_color(rgb(if active {
                palette().accent
            } else {
                palette().muted
            })),
        );

        rows.push(
            row.child(div().flex_1().min_w_0().truncate().child(title))
                .child(caption(module.count().to_string()))
                .into_any_element(),
        );

        if expanded {
            for topic in &module.topics {
                let t = Arc::new(topic.clone());
                let kind = topic.kind();
                let (ico, col) = topic_icon_and_color(topic, &kind);
                let is_open = active_topic_id == Some(topic.topic_id);
                let is_cached = self.cached_topics.contains(&topic.topic_id);
                rows.push(
                    div()
                        .id(("tree-topic", topic.topic_id))
                        .min_h(px(32.))
                        .pl(px(28. + depth as f32 * 14.))
                        .pr_2()
                        .py(px(4.))
                        .mb(px(1.))
                        .rounded(r_sm())
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(fs(12.))
                        .cursor_pointer()
                        .when(is_open, |s| {
                            s.bg(tint(palette().accent, 0x20))
                                .text_color(rgb(palette().accent))
                                .font_weight(FontWeight::MEDIUM)
                        })
                        .when(!is_open, |s| s.text_color(rgb(palette().foreground)))
                        .hover(|s| {
                            if is_open {
                                s.bg(tint(palette().accent, 0x2a))
                            } else {
                                s.bg(tint(palette().foreground, 0x0d))
                            }
                        })
                        .child(icon(ico).size(px(13.)).text_color(rgb(col)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(topic.title.clone()),
                        )
                        .when(is_cached, |s| {
                            s.child(
                                icon("check")
                                    .size(px(11.))
                                    .text_color(rgb(palette().green)),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.module = Some(id);
                            this.course_tab = CourseTab::Content;
                            this.resource(Arc::clone(&t), true, cx);
                        }))
                        .into_any_element(),
                );
            }
            for child in &module.modules {
                self.module_rows(child, depth + 1, rows, cx);
            }
        }
    }

    pub fn resource_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let file = topic.file();
        let is_downloading = self.downloading.contains(&id);
        let is_cached = row.is_cached;
        let is_pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let full_title = row.title.clone();
        let (icon_name, icon_color) = topic_icon_and_color(topic, &row.kind);
        let modified = topic
            .last_modified_date
            .as_deref()
            .map(format_iso_short)
            .filter(|s| !s.is_empty());

        crate::motion::control(div()
            .id(("resource", id))
            .w_full()
            .h(px(62.))
            .px_3()
            .my(px(2.))
            .rounded(r_md())
            .flex()
            .items_center()
            .gap_3()
            .when(selected, |s| s.bg(tint(palette().accent, 0x1c)))
            .when(!topic.is_locked, |s| s.cursor_pointer())
            .hover(|s| s.bg(rgb(palette().raised)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(
                div()
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded(r_sm())
                    .bg(tint(icon_color, 0x20))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(icon_name).size(px(17.)).text_color(rgb(icon_color))),
            )
            .child(
                div()
                    .id(("resource-title", id))
                    .tooltip(move |_, cx| cx.new(|_| Hint(full_title.clone())).into())
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(fs(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(row.title.clone()),
                            )
                            .when(is_downloading, |s| {
                                s.child(pill("SAVING…", palette().accent))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(pill(row.kind.clone(), icon_color))
                            .child(
                                icon("folder")
                                    .size(px(11.))
                                    .text_color(rgb(palette().muted)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().muted))
                                    .truncate()
                                    .child(row.folder.clone()),
                            )
                            .when_some(modified, |s, date| s.child(caption(date))),
                    ),
            )
            .child(
                icon_control(
                    ("pin-topic", id),
                    if is_pinned { "Unpin · P" } else { "Pin resource · P" },
                    icon(if is_pinned { "star_filled" } else { "star" })
                        .size(px(15.))
                        .text_color(rgb(if is_pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_topic(course_id, id);
                    this.rebuild_rows();
                    cx.notify();
                })),
            )
            .when(file, |s| {
                s.child(
                    icon_control(
                        ("save", id),
                        if is_cached {
                            "Saved offline · Click to re-download"
                        } else {
                            "Save offline · D"
                        },
                        icon(if is_cached { "check" } else { "download" })
                            .size(px(16.))
                            .text_color(rgb(if is_cached {
                                palette().green
                            } else {
                                palette().muted
                            })),
                    )
                    .when(topic.is_locked || is_downloading, |s| s.opacity(0.4))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.resource(download.clone(), false, cx);
                    })),
                )
            })
            .when(!file, |s| {
                s.child(
                    div()
                        .size(px(36.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icon(if topic.is_locked { "lock" } else { "external" })
                                .size(px(15.))
                                .text_color(rgb(palette().muted)),
                        ),
                )
            })
            )
            .into_any_element()
    }

    pub fn resource_compact_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let file = topic.file();
        let is_downloading = self.downloading.contains(&id);
        let is_cached = row.is_cached;
        let is_pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let (icon_name, icon_color) = topic_icon_and_color(topic, &row.kind);

        crate::motion::control(div()
            .id(("resource-compact", id))
            .w_full()
            .h(px(44.))
            .px_3()
            .my(px(1.))
            .rounded(r_md())
            .flex()
            .items_center()
            .gap_3()
            .when(selected, |s| s.bg(tint(palette().accent, 0x1c)))
            .when(!topic.is_locked, |s| s.cursor_pointer())
            .hover(|s| s.bg(rgb(palette().raised)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(
                div()
                    .size(px(28.))
                    .flex_shrink_0()
                    .rounded(r_sm())
                    .bg(tint(icon_color, 0x1e))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(icon_name).size(px(15.)).text_color(rgb(icon_color))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(fs(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .w(px(160.))
                    .text_size(fs(12.))
                    .text_color(rgb(palette().muted))
                    .truncate()
                    .child(row.folder.clone()),
            )
            .child(pill(row.kind.clone(), icon_color))
            .child(
                icon_control(
                    ("pin-compact", id),
                    if is_pinned { "Unpin · P" } else { "Pin · P" },
                    icon(if is_pinned { "star_filled" } else { "star" })
                        .size(px(13.))
                        .text_color(rgb(if is_pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .size(px(28.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_topic(course_id, id);
                    this.rebuild_rows();
                    cx.notify();
                })),
            )
            .when(file, |s| {
                s.child(
                    icon_control(
                        ("save-compact", id),
                        if is_cached {
                            "Saved offline · Click to re-download"
                        } else {
                            "Save offline · D"
                        },
                        icon(if is_cached { "check" } else { "download" })
                            .size(px(14.))
                            .text_color(rgb(if is_cached {
                                palette().green
                            } else {
                                palette().muted
                            })),
                    )
                    .size(px(28.))
                    .when(topic.is_locked || is_downloading, |s| s.opacity(0.4))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.resource(download.clone(), false, cx);
                    })),
                )
            })
            .when(!file, |s| {
                s.child(
                    div()
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icon("external")
                                .size(px(13.))
                                .text_color(rgb(palette().muted)),
                        ),
                )
            })
            )
            .into_any_element()
    }

    pub fn resource_card(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let file = topic.file();
        let is_downloading = self.downloading.contains(&id);
        let is_cached = row.is_cached;
        let is_pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let (icon_name, icon_color) = topic_icon_and_color(topic, &row.kind);

        crate::motion::control(div()
            .id(("resource-card", id))
            .flex_1()
            .min_w_0()
            .h(px(140.))
            .p_4()
            .rounded(r_lg())
            .bg(rgb(palette().raised))
            .border_1()
            .border_color(if selected {
                tint(palette().accent, 0xcc)
            } else {
                tint(palette().foreground, 0x10)
            })
            .hover(|s| {
                s.border_color(tint(palette().accent, 0x99))
                    .bg(tint(palette().foreground, 0x10))
            })
            .when(!topic.is_locked, |s| s.cursor_pointer())
            .flex()
            .flex_col()
            .gap_2()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(34.))
                                    .rounded(r_sm())
                                    .bg(tint(icon_color, 0x20))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(icon_name).size(px(17.)).text_color(rgb(icon_color))),
                            )
                            .child(pill(row.kind.clone(), icon_color)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                icon_control(
                                    ("pin-card", id),
                                    if is_pinned { "Unpin" } else { "Pin" },
                                    icon(if is_pinned { "star_filled" } else { "star" })
                                        .size(px(14.))
                                        .text_color(rgb(if is_pinned {
                                            palette().accent
                                        } else {
                                            palette().muted
                                        })),
                                )
                                .size(px(28.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.state.toggle_pin_topic(course_id, id);
                                    this.rebuild_rows();
                                    cx.notify();
                                })),
                            )
                            .when(file, |s| {
                                s.child(
                                    icon_control(
                                        ("save-card", id),
                                        if is_cached {
                                            "Saved offline · Click to re-download"
                                        } else {
                                            "Save offline"
                                        },
                                        icon(if is_cached { "check" } else { "download" })
                                            .size(px(14.))
                                            .text_color(rgb(if is_cached {
                                                palette().green
                                            } else {
                                                palette().muted
                                            })),
                                    )
                                    .size(px(28.))
                                    .when(topic.is_locked || is_downloading, |s| s.opacity(0.4))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.resource(download.clone(), false, cx);
                                    })),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .text_size(fs(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(fs(19.))
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        icon("folder")
                            .size(px(11.))
                            .text_color(rgb(palette().muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(fs(11.))
                            .text_color(rgb(palette().muted))
                            .truncate()
                            .child(row.folder.clone()),
                    ),
            )
            )
            .into_any_element()
    }

    pub fn course_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let course = self.course.as_ref().unwrap();
        let course_id = course.id;
        let show_tree = self.course_tab == CourseTab::Content && self.state.sidebar_open;
        let sidebar_width = self.state.sidebar_width.clamp(180., 520.);
        let mut nodes = vec![];
        if show_tree && let Some(toc) = &self.toc {
            for module in &toc.modules {
                self.module_rows(module, 0, &mut nodes, cx);
            }
        }
        let (done_topics, total_topics) = self
            .toc
            .as_ref()
            .map(|toc| {
                let ids = toc.all_topic_ids();
                let done = ids
                    .iter()
                    .filter(|id| self.state.is_topic_completed(**id))
                    .count();
                (done, ids.len())
            })
            .unwrap_or((0, 0));
        let progress_pct = if total_topics > 0 {
            (done_topics as f32 / total_topics as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sync_state = self
            .course_sync
            .as_ref()
            .filter(|s| s.course_id == course_id)
            .cloned();

        let tree = div()
            .h_full()
            .flex_shrink_0()
            .flex()
            .child(
                div()
                    .w(px(sidebar_width))
                    .h_full()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .bg(rgb(palette().sidebar))
                    .when(total_topics > 0, |s| {
                        let bar_w = (sidebar_width - 32.0).max(80.0);
                        s.child(
                            div()
                                .flex_shrink_0()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(tint(palette().foreground, 0x0e))
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(caption(format!(
                                            "{done_topics} / {total_topics} completed"
                                        )))
                                        .when(done_topics < total_topics, |s| {
                                            s.child(
                                                div()
                                                    .id("sidebar-next-unread")
                                                    .cursor_pointer()
                                                    .text_size(fs(11.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(palette().accent))
                                                    .hover(|s| s.underline())
                                                    .child("Next unread →")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.jump_next_unread(cx);
                                                    })),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(4.))
                                        .rounded(r_pill())
                                        .bg(tint(palette().foreground, 0x16))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(px(bar_w * progress_pct))
                                                .bg(rgb(palette().green))
                                                .with_animation(
                                                    ("progress-enter", done_topics),
                                                    crate::motion::entrance(),
                                                    move |bar, t| bar.w(px(bar_w * progress_pct * t)),
                                                ),
                                        ),
                                ),
                        )
                    })
                    .child(
                        self.smooth_surface(
                            scroll::Area::Modules,
                            div()
                                .id("module-tree")
                                .track_scroll(&self.module_scroll)
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p_3()
                                .children(nodes),
                            cx,
                        ),
                    ),
            )
            .child(
                div()
                    .id("sidebar-resize-handle")
                    .w(px(5.))
                    .h_full()
                    .flex_shrink_0()
                    .cursor_col_resize()
                    .bg(if self.resizing_sidebar {
                        tint(palette().accent, 0x66)
                    } else {
                        tint(palette().foreground, 0x0e)
                    })
                    .hover(|s| s.bg(tint(palette().accent, 0x55)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                            if event.click_count >= 2 {
                                this.state.sidebar_width = 272.0;
                                this.state.save();
                                this.resizing_sidebar = false;
                            } else {
                                this.resizing_sidebar = true;
                            }
                            cx.notify();
                        }),
                    ),
            );

        if self.reader.is_some() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(show_tree, |s| s.child(tree))
                .child(self.reader_view(cx))
                .into_any_element();
        }
        if self.doc_preview.is_some() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(show_tree, |s| s.child(tree))
                .child(self.doc_preview_view(cx))
                .into_any_element();
        }
        if self.assignment.is_some() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(show_tree, |s| s.child(tree))
                .child(self.assignment_view(cx))
                .into_any_element();
        }
        let title = if let Some(id) = self.module
            && let Some(toc) = &self.toc
            && let Some(module) = toc.modules.iter().find_map(|m| m.find(id))
        {
            module.title.clone()
        } else {
            "All files".to_owned()
        };
        let online = format!("/d2l/le/content/{}/Home", course.id);
        let activity_count = self.activity_cache.get(&course_id).map(|v| v.len()).unwrap_or(0)
            + self.news_cache.get(&course_id).map(|v| v.len()).unwrap_or(0);
        let activity_badge = (activity_count > 0).then_some(activity_count);
        let grades_count = self.grades_cache.get(&course_id).map(|v| v.len());
        let file_count = self.toc.as_ref().map(|t| {
            fn count_files(m: &Module) -> usize {
                m.topics
                    .iter()
                    .filter(|t| !matches!(t.kind().as_str(), "HTML" | "HTM"))
                    .count()
                    + m.modules.iter().map(count_files).sum::<usize>()
            }
            t.modules.iter().map(count_files).sum::<usize>()
        });

        let tab_btn = |id: &'static str,
                       ico: &'static str,
                       label: &'static str,
                       count: Option<usize>,
                       active: bool| {
            div()
                .id(id)
                .px_3()
                .pb_2()
                .pt_1()
                .border_b_2()
                .border_color(if active {
                    rgb(palette().accent).into()
                } else {
                    rgba(0x00000000)
                })
                .text_color(rgb(if active {
                    palette().foreground
                } else {
                    palette().muted
                }))
                .text_size(fs(13.))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .cursor_pointer()
                .hover(|s| s.text_color(rgb(palette().foreground)))
                .flex()
                .items_center()
                .gap_2()
                .child(icon(ico).size(px(14.)).text_color(rgb(if active {
                    palette().accent
                } else {
                    palette().muted
                })))
                .child(label)
                .when_some(count, |s, n| {
                    s.child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(r_pill())
                            .bg(if active {
                                tint(palette().accent, 0x24)
                            } else {
                                tint(palette().foreground, 0x10)
                            })
                            .font_family(palette().font.clone())
                            .text_size(fs(10.))
                            .text_color(rgb(if active {
                                palette().accent
                            } else {
                                palette().muted
                            }))
                            .child(n.to_string()),
                    )
                })
        };

        let tab_bar = div()
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(tint(palette().foreground, 0x12))
            .mb_5()
            .child(
                tab_btn(
                    "tab-content",
                    "book",
                    "Content",
                    None,
                    self.course_tab == CourseTab::Content,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Content, cx);
                })),
            )
            .child(
                tab_btn(
                    "tab-activity",
                    "bell",
                    "Activity Feed",
                    activity_badge,
                    self.course_tab == CourseTab::Activity,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Activity, cx);
                })),
            )
            .child(
                tab_btn(
                    "tab-files",
                    "layers",
                    "All Files",
                    file_count,
                    self.course_tab == CourseTab::Files,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Files, cx);
                })),
            )
            .child(
                tab_btn(
                    "tab-grades",
                    "award",
                    "Grades",
                    grades_count,
                    self.course_tab == CourseTab::Grades,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_course_tab(CourseTab::Grades, cx);
                })),
            );

        let body_content: AnyElement = match self.course_tab {
            CourseTab::Content => self.course_content_pane(cx),
            CourseTab::Activity => self.course_activity_view(course_id, cx),
            CourseTab::Files => {
                let downloadable_count = self
                    .rows
                    .iter()
                    .filter(|r| !r.topic.is_locked && r.topic.file())
                    .count();
                let view_mode = self.state.resource_view_mode;
                let sort_mode = self.state.resource_sort;
                let files_w = self.viewport_width.min(1560.0);
                let cols = (((files_w - 56.0) + 12.0) / 340.0).floor().clamp(2.0, 5.0) as usize;
                let item_count = match view_mode {
                    ResourceViewMode::Grid => self.rows.len().div_ceil(cols),
                    ResourceViewMode::List | ResourceViewMode::Compact => self.rows.len(),
                };
                let list = uniform_list(
                    match view_mode {
                        ResourceViewMode::List => "resources-list",
                        ResourceViewMode::Compact => "resources-compact",
                        ResourceViewMode::Grid => "resources-grid",
                    },
                    item_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        this.visible_rows = range.len();
                        match view_mode {
                            ResourceViewMode::List => range
                                .filter_map(|ix| {
                                    this.rows.get(ix).map(|row| this.resource_row(ix, row, cx))
                                })
                                .collect::<Vec<_>>(),
                            ResourceViewMode::Compact => range
                                .filter_map(|ix| {
                                    this.rows
                                        .get(ix)
                                        .map(|row| this.resource_compact_row(ix, row, cx))
                                })
                                .collect::<Vec<_>>(),
                            ResourceViewMode::Grid => range
                                .map(|row_ix| {
                                    let start = row_ix * cols;
                                    let mut grid_row = div().w_full().pt_3().flex().gap_3();
                                    for col in 0..cols {
                                        let ix = start + col;
                                        if let Some(r) = this.rows.get(ix) {
                                            grid_row = grid_row.child(this.resource_card(ix, r, cx));
                                        } else {
                                            grid_row = grid_row.child(div().flex_1().min_w_0());
                                        }
                                    }
                                    grid_row.into_any_element()
                                })
                                .collect::<Vec<_>>(),
                        }
                    }),
                )
                .flex_1()
                .min_h_0()
                .w_full()
                .track_scroll(self.resource_scroll.clone());

                let res_view_switcher = div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .p(px(3.))
                    .rounded(r_md())
                    .bg(rgb(palette().raised))
                    .child(
                        div()
                            .id("res-view-list")
                            .px_2()
                            .py(px(5.))
                            .rounded(r_sm())
                            .cursor_pointer()
                            .bg(if view_mode == ResourceViewMode::List {
                                tint(palette().accent, 0x24)
                            } else {
                                tint(palette().foreground, 0x00)
                            })
                            .tooltip(|_, cx| cx.new(|_| Hint("List view".into())).into())
                            .child(icon("list").size(px(14.)).text_color(rgb(
                                if view_mode == ResourceViewMode::List {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.resource_view_mode = ResourceViewMode::List;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("res-view-compact")
                            .px_2()
                            .py(px(5.))
                            .rounded(r_sm())
                            .cursor_pointer()
                            .bg(if view_mode == ResourceViewMode::Compact {
                                tint(palette().accent, 0x24)
                            } else {
                                tint(palette().foreground, 0x00)
                            })
                            .tooltip(|_, cx| cx.new(|_| Hint("Compact view".into())).into())
                            .child(icon("compact").size(px(14.)).text_color(rgb(
                                if view_mode == ResourceViewMode::Compact {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.resource_view_mode = ResourceViewMode::Compact;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("res-view-grid")
                            .px_2()
                            .py(px(5.))
                            .rounded(r_sm())
                            .cursor_pointer()
                            .bg(if view_mode == ResourceViewMode::Grid {
                                tint(palette().accent, 0x24)
                            } else {
                                tint(palette().foreground, 0x00)
                            })
                            .tooltip(|_, cx| cx.new(|_| Hint("Grid view".into())).into())
                            .child(icon("grid").size(px(14.)).text_color(rgb(
                                if view_mode == ResourceViewMode::Grid {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.resource_view_mode = ResourceViewMode::Grid;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    );

                let filter_bar = if self.available_kinds.len() > 1 {
                    let mut bar = div().flex().items_center().gap_2().py_3().flex_wrap();
                    let all_active = self.resource_filter.is_none();
                    bar = bar.child(
                        div()
                            .id("filter-all")
                            .px_3()
                            .py(px(5.))
                            .rounded(r_pill())
                            .bg(if all_active {
                                tint(palette().accent, 0x26)
                            } else {
                                tint(palette().foreground, 0x0a)
                            })
                            .text_size(fs(11.))
                            .font_weight(if all_active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(rgb(if all_active {
                                palette().accent
                            } else {
                                palette().muted
                            }))
                            .cursor_pointer()
                            .hover(|s| s.bg(tint(palette().foreground, 0x14)))
                            .child(if self.hidden_html_count > 0 {
                                "Files"
                            } else {
                                "All"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.resource_filter = None;
                                this.rebuild_rows();
                                cx.notify();
                            })),
                    );
                    for (ix, kind) in self.available_kinds.iter().enumerate() {
                        let k = kind.clone();
                        let active = self.resource_filter.as_deref() == Some(k.as_str());
                        let (ico, col) = if k == "OFFLINE" {
                            ("check", palette().green)
                        } else {
                            kind_icon_and_color(&k)
                        };
                        let chip_label = if k == "HTML" && self.hidden_html_count > 0 {
                            format!("Pages ({})", self.hidden_html_count)
                        } else if k == "HTML" {
                            "Pages".to_owned()
                        } else {
                            k.clone()
                        };
                        bar = bar.child(
                            div()
                                .id(("filter-kind", ix))
                                .px_3()
                                .py(px(5.))
                                .rounded(r_pill())
                                .bg(if active {
                                    tint(col, 0x28)
                                } else {
                                    tint(palette().foreground, 0x0a)
                                })
                                .font_family(palette().font.clone())
                                .text_size(fs(11.))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(rgb(if active { col } else { palette().muted }))
                                .cursor_pointer()
                                .hover(|s| s.bg(tint(col, 0x1e)))
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(icon(ico).size(px(12.)).text_color(rgb(col)))
                                .child(chip_label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.resource_filter.as_deref() == Some(k.as_str()) {
                                        this.resource_filter = None;
                                    } else {
                                        this.resource_filter = Some(k.clone());
                                    }
                                    this.rebuild_rows();
                                    cx.notify();
                                })),
                        );
                    }
                    Some(bar)
                } else {
                    None
                };

                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .pb_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        icon("folder_open")
                                            .size(px(16.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child(
                                        div()
                                            .text_size(fs(15.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(pill(self.rows.len().to_string(), palette().muted)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("res-sort-btn")
                                            .px_3()
                                            .py(px(6.))
                                            .rounded(r_pill())
                                            .bg(rgb(palette().raised))
                                            .hover(|s| {
                                                s.bg(tint(palette().foreground, 0x16))
                                                    .text_color(rgb(palette().foreground))
                                            })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_size(fs(12.))
                                            .text_color(rgb(palette().muted))
                                            .tooltip(|_, cx| {
                                                cx.new(|_| Hint("Cycle resource sort order".into()))
                                                    .into()
                                            })
                                            .child(
                                                icon("sort")
                                                    .size(px(13.))
                                                    .text_color(rgb(palette().accent)),
                                            )
                                            .child(sort_mode.label())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.resource_sort =
                                                    this.state.resource_sort.next();
                                                this.state.save();
                                                this.rebuild_rows();
                                                cx.notify();
                                            })),
                                    )
                                    .child(res_view_switcher)
                                    .when(downloadable_count > 0 && self.client.is_some(), |s| {
                                        s.child(
                                            div()
                                                .id("download-module")
                                                .px_3()
                                                .py(px(6.))
                                                .rounded(r_pill())
                                                .bg(tint(palette().accent, 0x22))
                                                .hover(|s| s.bg(tint(palette().accent, 0x32)))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .text_size(fs(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(palette().accent))
                                                .child(
                                                    icon("download")
                                                        .size(px(13.))
                                                        .text_color(rgb(palette().accent)),
                                                )
                                                .child(format!("Save all ({downloadable_count})"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.download_visible_resources(cx);
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .when_some(filter_bar, |s, bar| s.child(bar))
                    .when(
                        self.rows.is_empty() && !self.loading && self.error.is_none(),
                        |s| s.child(div().py_8().child(caption("No resources found"))),
                    )
                    .child(self.smooth_surface(scroll::Area::Resources, list, cx))
                    .into_any_element()
            }
            CourseTab::Grades => self.course_grades_list(course_id, cx),
        };

        let panel = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(!show_tree, |s| s.max_w(px(1560.)).mx_auto())
            .flex()
            .flex_col()
            .px_7()
            .pt_6()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_4()
                    .mb_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .text_size(fs(24.))
                                            .font_weight(FontWeight::BOLD)
                                            .child(course.title().to_owned()),
                                    )
                                    .child(pill(course.label().to_owned(), palette().muted)),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(if let Some(sync) = sync_state {
                                div()
                                    .id("course-sync-cancel")
                                    .px_3()
                                    .py(px(6.))
                                    .rounded(r_md())
                                    .bg(tint(palette().yellow, 0x22))
                                    .hover(|s| s.bg(tint(palette().red, 0x28)))
                                    .cursor_pointer()
                                    .text_size(fs(12.))
                                    .text_color(rgb(palette().yellow))
                                    .child(format!(
                                        "Syncing {}/{} · Cancel",
                                        sync.completed, sync.total
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_course_offline_sync(cx);
                                    }))
                            } else {
                                div()
                                    .id("course-sync-offline")
                                    .px_3()
                                    .py(px(6.))
                                    .rounded(r_md())
                                    .bg(tint(palette().accent, 0x1e))
                                    .hover(|s| s.bg(tint(palette().accent, 0x30)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(fs(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(palette().accent))
                                    .child(
                                        icon("download")
                                            .size(px(13.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child("Sync Offline")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start_course_offline_sync(cx);
                                    }))
                            })
                            .child(
                                icon_control(
                                    "course-online",
                                    "Open course in LearningZone",
                                    icon("external")
                                        .size(px(14.))
                                        .text_color(tint(palette().foreground, 0xc8)),
                                )
                                .size(px(32.))
                                .rounded(r_md())
                                .bg(rgb(palette().raised))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_url(&online, cx);
                                })),
                            ),
                    ),
            )
            .child(tab_bar)
            .child(body_content)
            .with_animation(
                ("content-enter", self.navigation),
                Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
                |panel, t| {
                    panel
                        .opacity(0.6 + t * 0.4)
                        .relative()
                        .top(px((1. - t) * 5.))
                },
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .when(show_tree, |s| s.child(tree))
            .child(panel)
            .into_any_element()
    }

    /// Default Brightspace Lessons view: displays the selected module's rich overview HTML
    /// (including banner images, headings, bullet points) followed by clickable sub-modules & items.
    fn course_content_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(toc) = &self.toc else {
            return div()
                .py_8()
                .child(caption(if self.loading {
                    "Loading course content…"
                } else {
                    "No content available."
                }))
                .into_any_element();
        };
        let module = self
            .module
            .and_then(|id| toc.modules.iter().find_map(|m| m.find(id)))
            .or_else(|| toc.modules.first());
        let Some(module) = module else {
            return div()
                .py_8()
                .child(caption("No modules found for this course."))
                .into_any_element();
        };
        let mod_id = module.module_id;
        let mut page = div()
            .id("course-content-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_5()
            .pb_8()
            .pr_2();

        // Module heading + quick jump to first topic
        let first_topic = module.topics.first().cloned().map(Arc::new);
        page = page.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pb_3()
                .border_b_1()
                .border_color(tint(palette().foreground, 0x10))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_size(fs(20.))
                                .font_weight(FontWeight::BOLD)
                                .child(module.title.clone()),
                        )
                        .child(pill(format!("{} items", module.count()), palette().muted)),
                )
                .when_some(first_topic, |s, t| {
                    s.child(
                        div()
                            .id(("start-module", mod_id))
                            .px_3()
                            .py(px(6.))
                            .rounded(r_md())
                            .bg(tint(palette().accent, 0x22))
                            .hover(|s| s.bg(tint(palette().accent, 0x32)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(fs(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette().accent))
                            .child("Start")
                            .child(icon("arrow").size(px(13.)).text_color(rgb(palette().accent)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.resource(Arc::clone(&t), true, cx);
                            })),
                    )
                }),
        );

        // Build left (description) and right (sub-sections + items) columns so wide screens
        // show the module overview and its files side-by-side instead of leaving empty void.
        let mut desc_col = None;
        if let Some(doc) = self.module_desc_cache.get(&mod_id) {
            let mut col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3();
            for block in &doc.blocks {
                match block {
                    crate::reader::Block::Heading { level, text } => {
                        let line: String = text.iter().map(|s| s.text.as_str()).collect();
                        let size = match level {
                            1 => 20.,
                            2 => 17.,
                            _ => 15.,
                        };
                        col = col.child(
                            div()
                                .flex_shrink_0()
                                .pt_2()
                                .text_size(px(size))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(line),
                        );
                    }
                    crate::reader::Block::Paragraph(spans) => {
                        let line: String = spans.iter().map(|s| s.text.as_str()).collect();
                        if !line.trim().is_empty() {
                            col = col.child(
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
                        col = col.child(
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
                    crate::reader::Block::Image { url, alt } => {
                        if let Some(path) = self.page_images.get(url) {
                            col = col.child(
                                div()
                                    .flex_shrink_0()
                                    .max_w(px(540.))
                                    .rounded(r_lg())
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(tint(palette().foreground, 0x14))
                                    .max_h(px(220.))
                                    .child(
                                        img(Arc::<std::path::Path>::from(path.as_path()))
                                            .w_full()
                                            .max_h(px(220.))
                                            .object_fit(ObjectFit::Cover),
                                    ),
                            );
                        } else if !alt.is_empty() {
                            col = col.child(caption(alt.clone()));
                        }
                    }
                    _ => {}
                }
            }
            desc_col = Some(col);
        }

        let mut right_col = div().flex().flex_col().gap_5();
        let has_right = !module.modules.is_empty() || !module.topics.is_empty();

        // Sub-modules grid (if any)
        if !module.modules.is_empty() {
            let mut sub_col = div().flex_shrink_0().flex().flex_col().gap_2();
            sub_col = sub_col.child(caption("Sub-sections"));
            for sub in &module.modules {
                let sub_id = sub.module_id;
                sub_col = sub_col.child(
                    div()
                        .id(("submod-card", sub_id))
                        .flex_shrink_0()
                        .px_4()
                        .py_3()
                        .rounded(r_md())
                        .bg(rgb(palette().raised))
                        .border_1()
                        .border_color(tint(palette().foreground, 0x10))
                        .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .size(px(32.))
                                        .flex_shrink_0()
                                        .rounded(r_sm())
                                        .bg(tint(palette().accent, 0x1e))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            icon("folder_open")
                                                .size(px(16.))
                                                .text_color(rgb(palette().accent)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(fs(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(sub.title.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(caption(format!("{} items", sub.count())))
                                .child(
                                    icon("chevron")
                                        .size(px(14.))
                                        .text_color(rgb(palette().muted)),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_module(Some(sub_id), cx);
                        })),
                );
            }
            right_col = right_col.child(sub_col);
        }

        // Topics inside this module
        if !module.topics.is_empty() {
            let mut items_col = div().flex_shrink_0().flex().flex_col().gap_1();
            items_col = items_col.child(div().mb_1().child(caption("Items in this section")));
            for topic in &module.topics {
                let t = Arc::new(topic.clone());
                let dl = Arc::clone(&t);
                let tid = topic.topic_id;
                let kind = topic.kind();
                let (ico, col_hex) = topic_icon_and_color(topic, &kind);
                let is_cached = self.cached_topics.contains(&tid);
                let is_done = self.state.is_topic_completed(tid);
                let is_new = self.new_topics.contains(&tid);
                items_col = items_col.child(
                    div()
                        .id(("mod-topic", tid))
                        .flex_shrink_0()
                        .px_3()
                        .py(px(10.))
                        .rounded(r_md())
                        .hover(|s| s.bg(rgb(palette().raised)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .id(("mod-done", tid))
                                .size(px(20.))
                                .flex_shrink_0()
                                .rounded(r_pill())
                                .border_1()
                                .border_color(if is_done {
                                    rgb(palette().green)
                                } else {
                                    tint(palette().foreground, 0x26)
                                })
                                .bg(if is_done {
                                    tint(palette().green, 0x24)
                                } else {
                                    rgba(0x00000000)
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(is_done, |s| {
                                    s.child(
                                        icon("check")
                                            .size(px(11.))
                                            .text_color(rgb(palette().green)),
                                    )
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.state.toggle_topic_completed(tid);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .size(px(32.))
                                .flex_shrink_0()
                                .rounded(r_sm())
                                .bg(tint(col_hex, 0x1e))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(ico).size(px(15.)).text_color(rgb(col_hex))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(fs(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(topic.title.clone()),
                        )
                        .when(is_new, |s| s.child(pill("NEW", palette().green)))
                        .child(pill(kind, col_hex))
                        .when(topic.file(), |s| {
                            s.child(
                                icon_control(
                                    ("mod-save", topic.topic_id),
                                    if is_cached {
                                        "Saved offline"
                                    } else {
                                        "Save offline"
                                    },
                                    icon(if is_cached { "check" } else { "download" })
                                        .size(px(14.))
                                        .text_color(rgb(if is_cached {
                                            palette().green
                                        } else {
                                            palette().muted
                                        })),
                                )
                                .size(px(30.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.resource(Arc::clone(&dl), false, cx);
                                })),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.resource(Arc::clone(&t), true, cx);
                        })),
                );
            }
            right_col = right_col.child(items_col);
        }

        let avail_w = self.viewport_width
            - if self.state.sidebar_open {
                self.state.sidebar_width
            } else {
                0.0
            };
        let two_col = avail_w >= 1120.0 && desc_col.is_some() && has_right;
        if two_col {
            page = page.child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap_8()
                    .when_some(desc_col, |s, d| s.child(d))
                    .child(right_col.w(px(440.)).flex_shrink_0()),
            );
        } else {
            if let Some(d) = desc_col {
                page = page.child(d.max_w(px(820.)).flex_shrink_0());
            }
            if has_right {
                page = page.child(right_col.max_w(px(820.)).flex_shrink_0());
            }
        }

        self.smooth_surface(scroll::Area::Feed, page, cx)
            .into_any_element()
    }

    /// Native Brightspace Assignment view: instructions, submission details, past submissions,
    /// and direct file upload + comment submission.

    fn course_activity_view(&self, course_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let posts = self
            .activity_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default();
        let filtered_posts: Vec<_> = posts
            .into_iter()
            .filter(|p| {
                query.is_empty()
                    || p.author.to_lowercase().contains(&query)
                    || p.text.to_lowercase().contains(&query)
                    || p.attachments
                        .iter()
                        .any(|a| a.name.to_lowercase().contains(&query))
            })
            .collect();
        let news = self.news_cache.get(&course_id).cloned().unwrap_or_default();
        let filtered_news: Vec<_> = news
            .into_iter()
            .filter(|n| {
                query.is_empty()
                    || n.title.to_lowercase().contains(&query)
                    || n.body.text.to_lowercase().contains(&query)
            })
            .collect();

        let course_deadlines = self
            .deadlines_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default();
        let wide = self.viewport_width >= 1180.0;

        let mut posts_col = div().flex_1().min_w_0().flex().flex_col().gap_4();
        let mut side_col = div().flex().flex_col().gap_4();
        let has_side = !filtered_news.is_empty() || !course_deadlines.is_empty();

        if filtered_posts.is_empty() && filtered_news.is_empty() && course_deadlines.is_empty() {
            posts_col = posts_col.child(div().flex_shrink_0().py_8().child(caption(
                if self.loading {
                    "Loading Activity Feed…"
                } else {
                    "No Activity Feed posts or announcements for this course yet."
                },
            )));
        }

        if !filtered_posts.is_empty() {
            posts_col = posts_col.child(
                div()
                    .flex_shrink_0()
                    .text_size(fs(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette().muted))
                    .child("Latest Posts"),
            );
            for (ix, post) in filtered_posts.into_iter().enumerate() {
                let date = post
                    .published
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_default();
                let initials: String = post
                    .author
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                let read_title = format!("{} · {}", post.author, date);
                let read_html = post.html.clone();
                let read_url = format!("/d2l/home/{course_id}");
                let paragraphs: Vec<String> = crate::api::strip_html_plain(&post.html)
                    .split("\n\n")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();

                let mut card = div()
                    .id(("activity-post", ix))
                    .flex_shrink_0()
                    .p_5()
                    .rounded(r_lg())
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(tint(palette().foreground, 0x12))
                    .flex()
                    .flex_col()
                    .gap_4()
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
                                    .gap_3()
                                    .child(
                                        div()
                                            .size(px(34.))
                                            .flex_shrink_0()
                                            .rounded(r_sm())
                                            .bg(tint(palette().accent, 0x24))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(fs(12.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(palette().accent))
                                            .child(if initials.is_empty() {
                                                "AF".into()
                                            } else {
                                                initials
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_size(fs(13.))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(post.author.clone()),
                                                    )
                                                    .child(pill("POST", palette().blue)),
                                            )
                                            .child(caption(date)),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("read-post", ix))
                                    .px_2()
                                    .py(px(4.))
                                    .rounded(r_sm())
                                    .hover(|s| s.bg(tint(palette().foreground, 0x12)))
                                    .cursor_pointer()
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().muted))
                                    .child("Reader")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.read_announcement(
                                            read_title.clone(),
                                            read_html.clone(),
                                            read_url.clone(),
                                            cx,
                                        );
                                    })),
                            ),
                    );

                if !paragraphs.is_empty() {
                    let mut body_col = div().flex_shrink_0().flex().flex_col().gap_2();
                    for p in paragraphs {
                        body_col = body_col.child(
                            div()
                                .flex_shrink_0()
                                .text_size(fs(13.))
                                .line_height(fs(21.))
                                .text_color(rgb(palette().foreground))
                                .child(p),
                        );
                    }
                    card = card.child(body_col);
                }

                if !post.attachments.is_empty() {
                    let mut atts_col = div().flex_shrink_0().flex().flex_col().gap_2();
                    for (aix, att) in post.attachments.into_iter().enumerate() {
                        let (ico, col_hex) = kind_icon_and_color(&att.kind);
                        let att_clone = att.clone();
                        atts_col = atts_col.child(
                            div()
                                .id(("post-att", ix * 100 + aix))
                                .flex_shrink_0()
                                .px_3()
                                .py(px(10.))
                                .rounded(r_md())
                                .bg(rgb(palette().panel))
                                .border_1()
                                .border_color(tint(palette().foreground, 0x14))
                                .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .size(px(32.))
                                                .flex_shrink_0()
                                                .rounded(r_sm())
                                                .bg(tint(col_hex, 0x20))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    icon(ico)
                                                        .size(px(15.))
                                                        .text_color(rgb(col_hex)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(fs(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .truncate()
                                                .child(att.name.clone()),
                                        )
                                        .child(pill(att.kind.clone(), col_hex)),
                                )
                                .child(
                                    icon("arrow")
                                        .size(px(14.))
                                        .text_color(rgb(palette().accent)),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_activity_attachment(att_clone.clone(), cx);
                                })),
                        );
                    }
                    card = card.child(atts_col);
                }

                posts_col = posts_col.child(card);
            }
        }

        if !filtered_news.is_empty() {
            side_col = side_col.child(
                div()
                    .flex_shrink_0()
                    .text_size(fs(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette().muted))
                    .child("Announcements"),
            );
            for item in filtered_news {
                let title = item.title.clone();
                let html = if !item.body.html.is_empty() {
                    item.body.html.clone()
                } else {
                    format!("<p>{}</p>", item.body.text)
                };
                let url = format!("/d2l/lms/news/main.d2l?ou={course_id}");
                let trimmed = item.body.text.trim().replace(['\r', '\n'], " ");
                let cleaned = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
                let preview = if cleaned.len() > 220 {
                    let cut = cleaned
                        .char_indices()
                        .take_while(|(i, _)| *i <= 220)
                        .last()
                        .map(|(i, _)| i)
                        .unwrap_or(220);
                    let slice = &cleaned[..cut];
                    let word_end = slice.rfind(' ').unwrap_or(cut);
                    format!("{}…", slice[..word_end].trim_end())
                } else {
                    cleaned
                };
                let date = item
                    .start_date
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_default();
                side_col = side_col.child(
                    div()
                        .id(("course-news", item.id))
                        .flex_shrink_0()
                        .p_5()
                        .rounded(r_lg())
                        .bg(rgb(palette().raised))
                        .border_1()
                        .border_color(tint(palette().foreground, 0x10))
                        .cursor_pointer()
                        .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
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
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(fs(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(item.title.clone()),
                                )
                                .child(caption(date)),
                        )
                        .when(!preview.is_empty(), |s| {
                            s.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(fs(13.))
                                    .line_height(fs(20.))
                                    .text_color(rgb(palette().muted))
                                    .child(preview),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.read_announcement(title.clone(), html.clone(), url.clone(), cx);
                        })),
                );
            }
        }

        if !course_deadlines.is_empty() {
            side_col = side_col.child(
                div()
                    .flex_shrink_0()
                    .pt_2()
                    .text_size(fs(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette().muted))
                    .child("Deadlines"),
            );
            for (dix, dl) in course_deadlines.into_iter().enumerate() {
                let dl_id = dl.id;
                let dl_url = dl.url.clone();
                let is_assign = dl.kind == crate::api::DeadlineKind::Assignment;
                let due = dl
                    .due_date
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_else(|| "No due date".into());
                side_col = side_col.child(
                    div()
                        .id(("course-dl", dix))
                        .flex_shrink_0()
                        .p_4()
                        .rounded(r_md())
                        .bg(rgb(palette().raised))
                        .border_1()
                        .border_color(tint(palette().foreground, 0x10))
                        .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .text_size(fs(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(dl.title),
                                )
                                .child(caption(due)),
                        )
                        .child(pill(
                            dl.kind.label(),
                            if is_assign {
                                palette().accent
                            } else {
                                palette().yellow
                            },
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if is_assign {
                                this.open_assignment(course_id, dl_id, None, cx);
                            } else {
                                this.open_url(&dl_url, cx);
                            }
                        })),
                );
            }
        }

        let body_layout = if wide && has_side {
            div()
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_start()
                .gap_6()
                .pb_10()
                .child(posts_col)
                .child(side_col.w(px(440.)).flex_shrink_0())
        } else {
            div()
                .w_full()
                .max_w(px(820.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_5()
                .pb_10()
                .child(posts_col.flex_shrink_0())
                .when(has_side, |s| s.child(side_col.flex_shrink_0()))
        };

        let list = div()
            .id("course-activity-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pr_2()
            .child(body_layout);

        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

    fn course_grades_list(&self, course_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let grades = self.grades_cache.get(&course_id).cloned().unwrap_or_default();
        let filtered: Vec<_> = grades
            .into_iter()
            .filter(|g| {
                query.is_empty() || g.grade_object_name.to_lowercase().contains(&query)
            })
            .collect();
        let mut list = div()
            .id("course-grades-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .pb_6();
        let ratios: Vec<f64> = filtered.iter().filter_map(|g| g.ratio()).collect();
        let avg_ratio = if ratios.is_empty() {
            None
        } else {
            Some(ratios.iter().sum::<f64>() / ratios.len() as f64)
        };
        if let Some(avg) = avg_ratio {
            let pct = (avg * 100.0).round() as u32;
            let bar_col = if avg >= 0.7 {
                palette().green
            } else if avg >= 0.4 {
                palette().yellow
            } else {
                palette().red
            };
            list = list.child(
                div()
                    .p_4()
                    .mb_2()
                    .rounded(r_md())
                    .bg(rgb(palette().raised))
                    .border_1()
                    .border_color(tint(bar_col, 0x44))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(fs(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Course Grade Summary"),
                            )
                            .child(caption(format!(
                                "{} of {} items scored",
                                ratios.len(),
                                filtered.len()
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(120.))
                                    .h(px(8.))
                                    .rounded(r_pill())
                                    .bg(tint(palette().foreground, 0x16))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(120.0 * (avg as f32).clamp(0.0, 1.0)))
                                            .bg(rgb(bar_col)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(fs(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(bar_col))
                                    .child(format!("{pct}%")),
                            ),
                    ),
            );
        }
        if filtered.is_empty() {
            list = list.child(div().py_8().child(caption(if self.loading {
                "Loading grades…"
            } else {
                "No grades published for this course yet."
            })));
        }
        for (ix, grade) in filtered.iter().enumerate() {
            let score = grade.display_score();
            let ratio = grade.ratio();
            let score_color = match ratio {
                Some(r) if r >= 0.7 => palette().green,
                Some(r) if r >= 0.4 => palette().yellow,
                Some(_) => palette().red,
                None => palette().foreground,
            };
            let comment = grade
                .comments
                .as_ref()
                .map(|c| c.text.trim())
                .filter(|t| !t.is_empty())
                .map(str::to_owned);
            list = list.child(
                div()
                    .id(("grade-row", ix))
                    .p_4()
                    .rounded(r_md())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(fs(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(grade.grade_object_name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(fs(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(score_color))
                                    .child(score),
                            ),
                    )
                    .when_some(comment, |s, text| {
                        s.child(
                            div()
                                .text_size(fs(12.))
                                .text_color(rgb(palette().muted))
                                .child(text),
                        )
                    }),
            );
        }
        self.smooth_surface(scroll::Area::Feed, list, cx)
            .into_any_element()
    }

}
