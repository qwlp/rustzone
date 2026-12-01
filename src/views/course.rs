#[allow(unused_imports)]
use crate::{
    CourseTab, PaletteItem, RustZone, View,
    api::{Course, Module, format_iso_short},
    cache::{CourseViewMode, ResourceViewMode},
    scroll,
    theme::palette,
    ui::{
        Hint, button, caption, divider_color, fs, icon, icon_button, icon_control, pill, r_lg,
        r_md, r_pill, r_sm, tint,
    },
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

    pub(super) fn resource_display_title(&self, row: &crate::ResourceRow) -> String {
        let title = row.title.as_ref();
        title
            .split_once('_')
            .filter(|(prefix, _)| {
                prefix.chars().any(|c| c.is_ascii_digit())
                    && self
                        .course
                        .as_ref()
                        .is_some_and(|course| course.label().starts_with(prefix))
            })
            .map(|(_, title)| title)
            .unwrap_or(title)
            .replace('_', " ")
    }

    pub fn resource_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.resource_file_row(index, row, false, cx)
    }

    pub fn resource_compact_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.resource_file_row(index, row, true, cx)
    }

    fn resource_file_row(
        &self,
        index: usize,
        row: &crate::ResourceRow,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let topic = &row.topic;
        let chosen = topic.clone();
        let download = topic.clone();
        let id = topic.topic_id;
        let course_id = self.course.as_ref().map(|course| course.id).unwrap_or(0);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let pinned = self.state.is_topic_pinned(course_id, id);
        let saving = self.downloading.contains(&id);
        let (file_icon, file_color) = topic_icon_and_color(topic, &row.kind);
        let readable_title = self.resource_display_title(row);
        let modified = topic
            .last_modified_date
            .as_deref()
            .map(format_iso_short)
            .unwrap_or_default();
        let details = format!(
            "{}\n{}{}",
            row.title,
            row.folder,
            if modified.is_empty() {
                String::new()
            } else {
                format!("\nModified {modified}")
            }
        );
        let kind = match row.kind.as_ref() {
            "ASSIGNMENT" => "Assignment",
            "LINK" => "Link",
            "HTML" | "HTM" => "Page",
            other => other,
        };
        let mut actions = div()
            .flex_shrink_0()
            .w(px(68.))
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .when(!selected && !pinned && !saving, |actions| {
                actions
                    .invisible()
                    .group_hover("file-row", |style| style.visible())
            })
            .child(
                icon_control(
                    ("pin-topic", id),
                    if pinned { "Unpin · P" } else { "Pin · P" },
                    icon(if pinned { "star_filled" } else { "star" })
                        .size(px(14.))
                        .text_color(rgb(if pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .size(px(30.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_topic(course_id, id);
                    this.rebuild_rows_preserving_location();
                    cx.notify();
                })),
            );
        if topic.file() {
            actions = actions.child(
                icon_control(
                    ("save", id),
                    if row.is_cached {
                        "Saved offline · Download again"
                    } else {
                        "Save offline · D"
                    },
                    icon("download")
                        .size(px(15.))
                        .text_color(rgb(palette().muted)),
                )
                .size(px(30.))
                .when(topic.is_locked || saving, |action| action.opacity(0.4))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.resource(download.clone(), false, cx);
                })),
            );
        }
        div()
            .id(("resource", id))
            .group("file-row")
            .w_full()
            .h(px(if compact { 34. } else { 46. }))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .when(selected, |row| row.bg(tint(palette().accent, 0x16)))
            .when(!topic.is_locked, |row| row.cursor_pointer())
            .hover(|row| row.bg(tint(palette().foreground, 0x08)))
            .tooltip(move |_, cx| cx.new(|_| Hint(details.clone().into())).into())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_index = index;
                this.keyboard_nav = false;
                this.resource(chosen.clone(), true, cx);
            }))
            .child(
                icon(file_icon)
                    .size(px(if compact { 19. } else { 23. }))
                    .text_color(rgb(file_color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(fs(13.))
                    .text_color(rgb(if topic.is_locked {
                        palette().muted
                    } else {
                        palette().foreground
                    }))
                    .truncate()
                    .child(readable_title),
            )
            .child(
                div()
                    .w(fs(90.))
                    .flex_shrink_0()
                    .text_size(fs(11.))
                    .text_color(rgb(if saving {
                        palette().accent
                    } else {
                        palette().muted
                    }))
                    .child(if saving {
                        "Saving…".to_owned()
                    } else {
                        kind.to_owned()
                    }),
            )
            .when(
                self.state.resource_sort == crate::cache::ResourceSort::Modified
                    && self.viewport_width >= 1100.,
                |row| {
                    row.child(
                        div()
                            .w(fs(100.))
                            .flex_shrink_0()
                            .text_size(fs(11.))
                            .text_color(rgb(palette().muted))
                            .child(modified.chars().take(10).collect::<String>()),
                    )
                },
            )
            .child(actions)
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
        let course_id = self.course.as_ref().map(|course| course.id).unwrap_or(0);
        let pinned = self.state.is_topic_pinned(course_id, id);
        let selected = self.keyboard_nav && index == self.selected_index && !self.searching;
        let saving = self.downloading.contains(&id);
        let (file_icon, file_color) = topic_icon_and_color(topic, &row.kind);
        let title = self.resource_display_title(row);
        let details = format!("{}\n{}", row.title, row.folder);
        let kind = match row.kind.as_ref() {
            "ASSIGNMENT" => "Assignment",
            "LINK" => "Link",
            "HTML" | "HTM" => "Page",
            other => other,
        }
        .to_owned();
        let mut actions = div()
            .flex()
            .items_center()
            .gap_1()
            .when(!selected && !pinned && !saving, |actions| {
                actions
                    .invisible()
                    .group_hover("file-tile", |style| style.visible())
            })
            .child(
                icon_control(
                    ("pin-card", id),
                    if pinned { "Unpin · P" } else { "Pin · P" },
                    icon(if pinned { "star_filled" } else { "star" })
                        .size(px(14.))
                        .text_color(rgb(if pinned {
                            palette().accent
                        } else {
                            palette().muted
                        })),
                )
                .size(px(28.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.toggle_pin_topic(course_id, id);
                    this.rebuild_rows_preserving_location();
                    cx.notify();
                })),
            );
        if topic.file() {
            actions = actions.child(
                icon_control(
                    ("save-card", id),
                    if row.is_cached {
                        "Saved offline · Download again"
                    } else {
                        "Save offline · D"
                    },
                    icon("download")
                        .size(px(15.))
                        .text_color(rgb(palette().muted)),
                )
                .size(px(28.))
                .when(topic.is_locked || saving, |action| action.opacity(0.4))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.resource(download.clone(), false, cx);
                })),
            );
        }
        div()
            .id(("resource-card", id))
            .group("file-tile")
            .flex_1()
            .min_w_0()
            .h(px(84.) + fs(20.) * 3. + fs(16.))
            .p_4()
            .border_b_1()
            .border_color(tint(palette().foreground, 0x18))
            .when(selected, |tile| tile.bg(tint(palette().accent, 0x12)))
            .hover(|tile| tile.bg(tint(palette().foreground, 0x08)))
            .when(!topic.is_locked, |tile| tile.cursor_pointer())
            .tooltip(move |_, cx| cx.new(|_| Hint(details.clone().into())).into())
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
                    .h(px(32.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(file_icon).size(px(26.)).text_color(rgb(file_color)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(fs(11.))
                            .text_color(rgb(file_color))
                            .truncate()
                            .child(if saving { "Saving…".to_owned() } else { kind }),
                    )
                    .child(actions),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .h(fs(20.) * 3.)
                    .flex_shrink_0()
                    .text_size(fs(13.))
                    .line_height(fs(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_normal()
                    .line_clamp(3)
                    .child(title),
            )
            .child(
                div()
                    .h(fs(16.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(fs(11.))
                            .text_color(rgb(palette().muted))
                            .truncate()
                            .child(row.folder.clone()),
                    )
                    .when(row.is_cached, |footer| {
                        footer.child(
                            icon_control(
                                ("cached-card", id),
                                "Saved offline",
                                icon("check").size(px(13.)).text_color(rgb(palette().green)),
                            )
                            .size(px(18.)),
                        )
                    }),
            )
            .into_any_element()
    }

    pub fn course_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let course = self.course.as_ref().unwrap();
        let course_id = course.id;
        let show_tree = self.course_tab == CourseTab::Content && self.state.sidebar_open
            && self.state.content_view_mode != crate::cache::ContentViewMode::Tree;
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
            .map(|toc| toc.completion())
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
                let cols = (((files_w - 56.) + 16.) / (f32::from(fs(280.)) + 16.)).floor().clamp(1., 5.) as usize;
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
                                    let mut grid_row = div().w_full().pt_3().flex().gap_4();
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

                let mut res_view_switcher = div().flex().items_center().gap_1();
                for (mode, name, hint) in [
                    (ResourceViewMode::List, "list", "List view"),
                    (ResourceViewMode::Compact, "compact", "Compact view"),
                    (ResourceViewMode::Grid, "grid", "Grid view"),
                ] {
                    let active = view_mode == mode;
                    res_view_switcher = res_view_switcher.child(
                        icon_control(("res-view", mode as usize), hint,
                            icon(name).size(px(17.)).text_color(rgb(if active { palette().accent } else { palette().muted })))
                            .size(px(32.)).when(active, |control| control.bg(tint(palette().accent, 0x18)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.resource_view_mode = mode;
                                this.state.save();
                                this.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            }))
                    );
                }

                let filter_bar = if self.resource_filters_open && self.available_kinds.len() > 1 {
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
                        let (ico, col) = if k == "OFFLINE" { ("check", palette().green) } else { kind_icon_and_color(&k) };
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
                                .child(icon(ico).size(px(14.)).text_color(rgb(col)))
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
                                    .child(caption(format!("{} items", self.rows.len()))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(crate::ui::button_icon("res-type-filter", "filter", self.resource_filter.as_deref().unwrap_or("All types").to_owned())
                                        .px_3().py(px(6.))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.resource_filters_open = !this.resource_filters_open;
                                            cx.notify();
                                        })))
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
                                            .child(icon("sort").size(px(15.)).text_color(rgb(palette().muted)))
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
                                                .child(icon("download").size(px(15.)).text_color(rgb(palette().accent)))
                                                .child("Save all")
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
            .min_h_0()
            .when(!show_tree && (self.course_tab != CourseTab::Content || self.state.content_view_mode != crate::cache::ContentViewMode::Tree),
                |s| s.max_w(px(1560.)).mx_auto())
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
                    panel.opacity(0.6 + t * 0.4)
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
    pub(super) fn course_content_overview(&self, cx: &mut Context<Self>) -> AnyElement {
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
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pb_3()
                .border_b_1()
                .border_color(divider_color())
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
                .flex_shrink_0()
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
                                .text_size(fs(size))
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
                let is_done = topic.is_completed();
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
                    .when_some(desc_col, |s, d| s.child(d.flex_1()))
                    .child(right_col.w(px(440.)).flex_shrink_0()),
            );
        } else {
            if let Some(d) = desc_col {
                page = page.child(d.w_full().max_w(px(820.)).flex_shrink_0());
            }
            if has_right {
                page = page.child(right_col.max_w(px(820.)).flex_shrink_0());
            }
        }

        self.smooth_surface(scroll::Area::Feed, page, cx)
            .into_any_element()
    }

    /// Course posts with a plain announcements and deadlines sidebar.
    fn course_activity_view(&self, course_id: u64, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query.to_lowercase();
        let posts: Vec<_> = self
            .activity_cache
            .get(&course_id)
            .into_iter()
            .flatten()
            .filter(|post| {
                query.is_empty()
                    || post.author.to_lowercase().contains(&query)
                    || post.text.to_lowercase().contains(&query)
                    || post
                        .attachments
                        .iter()
                        .any(|file| file.name.to_lowercase().contains(&query))
            })
            .collect();
        let news: Vec<_> = self
            .news_cache
            .get(&course_id)
            .into_iter()
            .flatten()
            .filter(|item| {
                query.is_empty()
                    || item.title.to_lowercase().contains(&query)
                    || item.body.text.to_lowercase().contains(&query)
            })
            .collect();
        let deadlines = self
            .deadlines_cache
            .get(&course_id)
            .cloned()
            .unwrap_or_default();
        let has_side = !news.is_empty() || !deadlines.is_empty();
        let wide = self.viewport_width >= 1180.;
        let divider = tint(palette().foreground, 0x28);
        let section_heading = |name: &'static str, label: &'static str| {
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_2()
                .text_size(fs(14.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(palette().foreground))
                .pb_3()
                .border_b_2()
                .border_color(tint(palette().accent, 0x70))
                .child(icon(name).size(px(14.)).text_color(rgb(palette().muted)))
                .child(label)
        };
        let mut feed = div().flex_1().min_w_0().flex().flex_col().gap_6();
        if posts.is_empty() {
            feed = feed.child(caption(if self.loading {
                "Loading posts…"
            } else {
                "No posts to show."
            }));
        } else {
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
                feed = feed.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            icon("calendar")
                                .size(px(13.))
                                .text_color(rgb(palette().accent)),
                        )
                        .child(
                            div()
                                .text_size(fs(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(palette().accent))
                                .child(day.to_owned()),
                        )
                        .child(div().flex_1().h(px(1.)).bg(divider)),
                );
                previous_day = day.to_owned();
            }
            let initials = post
                .author
                .split_whitespace()
                .filter_map(|word| word.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase();
            let avatar =
                if let Some(path) = post.author_image.as_ref().filter(|path| path.is_file()) {
                    div()
                        .size(px(44.))
                        .flex_shrink_0()
                        .rounded(r_pill())
                        .overflow_hidden()
                        .child(img(path.clone()).size_full().object_fit(ObjectFit::Cover))
                } else {
                    div()
                        .size(px(44.))
                        .flex_shrink_0()
                        .rounded(r_pill())
                        .bg(tint(palette().accent, 0x28))
                        .text_color(rgb(palette().accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(fs(14.))
                        .font_weight(FontWeight::BOLD)
                        .child(initials)
                };
            let read_title = format!("{} · {}", post.author, date);
            let read_html = post.html.clone();
            let read_url = format!("/d2l/home/{course_id}");
            let text = if post.html.trim().is_empty() {
                post.text.clone()
            } else {
                crate::api::strip_html_plain(&post.html)
            };
            let mut entry = div()
                .id(("activity-post", ix))
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_4()
                .pb_6()
                .border_b_1()
                .border_color(divider)
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_3()
                        .py_2()
                        .child(avatar)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(fs(15.))
                                        .font_weight(FontWeight::BOLD)
                                        .whitespace_normal()
                                        .child(post.author.clone()),
                                )
                                .child(caption(
                                    date.split_once(' ')
                                        .map(|(_, time)| time)
                                        .unwrap_or(&date)
                                        .to_owned(),
                                )),
                        ),
                );
            for paragraph in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
                entry = entry.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .pl(px(60.))
                        .text_size(fs(13.))
                        .line_height(fs(22.))
                        .whitespace_normal()
                        .child(paragraph.to_owned()),
                );
            }
            if !post.attachments.is_empty() {
                let mut files = div()
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .pl(px(60.))
                    .gap_1();
                for (aix, attachment) in post.attachments.iter().enumerate() {
                    let (name, color) = kind_icon_and_color(&attachment.kind);
                    let attachment = attachment.clone();
                    files = files.child(
                        div()
                            .id(("post-att", ix * 100 + aix))
                            .w_full()
                            .min_w_0()
                            .flex_shrink_0()
                            .flex()
                            .items_start()
                            .gap_3()
                            .px_3()
                            .py_3()
                            .bg(tint(palette().accent, 0x12))
                            .rounded(r_md())
                            .cursor_pointer()
                            .hover(|style| style.bg(tint(palette().accent, 0x20)))
                            .tooltip(|_, cx| cx.new(|_| Hint("Open attachment".into())).into())
                            .child(icon(name).size(px(17.)).mt(px(2.)).text_color(rgb(color)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(fs(13.))
                                    .line_height(fs(20.))
                                    .whitespace_normal()
                                    .child(attachment.name.clone()),
                            )
                            .child(
                                icon("open")
                                    .size(px(15.))
                                    .mt(px(2.))
                                    .text_color(rgb(palette().accent)),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_activity_attachment(attachment.clone(), cx);
                            })),
                    );
                }
                entry = entry.child(files);
            }
            entry = entry.child(
                div()
                    .flex_shrink_0()
                    .pl(px(60.))
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .id(("read-post", ix))
                            .flex()
                            .items_center()
                            .gap_2()
                            .py_1()
                            .text_size(fs(11.))
                            .text_color(rgb(palette().muted))
                            .cursor_pointer()
                            .hover(|style| style.text_color(rgb(palette().foreground)))
                            .child(icon("book").size(px(14.)).text_color(rgb(palette().muted)))
                            .child("Read post")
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
            feed = feed.child(entry);
        }

        let mut sidebar = div().min_w_0().flex().flex_col().gap_6();
        if !deadlines.is_empty() {
            let mut dates = div()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_4()
                .child(section_heading("calendar", "Deadlines"));
            for (ix, deadline) in deadlines.into_iter().enumerate() {
                let is_assignment = deadline.kind == crate::api::DeadlineKind::Assignment;
                let urgency = deadline.urgency(crate::api::now_unix_secs());
                let due_color = match urgency {
                    crate::api::DeadlineUrgency::Overdue => palette().red,
                    crate::api::DeadlineUrgency::DueSoon => palette().yellow,
                    crate::api::DeadlineUrgency::ThisWeek => palette().accent,
                    _ => palette().muted,
                };
                let due = deadline
                    .due_date
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_else(|| "No due date".into());
                dates = dates.child(
                    div()
                        .id(("course-dl", ix))
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .flex()
                        .items_start()
                        .gap_3()
                        .py_3()
                        .cursor_pointer()
                        .hover(|style| style.bg(tint(palette().foreground, 0x08)))
                        .child(
                            icon(if is_assignment { "award" } else { "clock" })
                                .size(px(16.))
                                .mt(px(2.))
                                .text_color(rgb(due_color)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(fs(13.))
                                        .line_height(fs(21.))
                                        .whitespace_normal()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(deadline.title.clone()),
                                )
                                .child(caption(due).text_color(rgb(due_color))),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if is_assignment {
                                this.open_assignment(course_id, deadline.id, None, cx);
                            } else {
                                this.open_url(&deadline.url, cx);
                            }
                        })),
                );
            }
            sidebar = sidebar.child(dates);
        }
        if !news.is_empty() {
            let mut announcements = div()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_4()
                .child(section_heading("bell", "Announcements"));
            for item in news {
                let title = item.title.clone();
                let html = if item.body.html.is_empty() {
                    format!("<p>{}</p>", item.body.text)
                } else {
                    item.body.html.clone()
                };
                let url = format!("/d2l/lms/news/main.d2l?ou={course_id}");
                let body = if item.body.text.trim().is_empty() {
                    crate::api::strip_html_plain(&item.body.html)
                } else {
                    item.body.text.clone()
                };
                let date = item
                    .start_date
                    .as_deref()
                    .map(format_iso_short)
                    .unwrap_or_default();
                announcements = announcements.child(
                    div()
                        .id(("course-news", item.id))
                        .w_full()
                        .min_w_0()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .pb_4()
                        .border_b_1()
                        .border_color(divider)
                        .cursor_pointer()
                        .hover(|style| style.bg(tint(palette().foreground, 0x08)))
                        .tooltip(|_, cx| cx.new(|_| Hint("Read announcement".into())).into())
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(fs(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .whitespace_normal()
                                        .child(item.title.clone()),
                                )
                                .child(
                                    icon("open")
                                        .size(px(14.))
                                        .mt(px(2.))
                                        .text_color(rgb(palette().muted)),
                                ),
                        )
                        .child(caption(date))
                        .when(!body.trim().is_empty(), |section| {
                            section.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_size(fs(12.))
                                    .line_height(fs(20.))
                                    .whitespace_normal()
                                    .text_color(tint(palette().foreground, 0xc0))
                                    .child(body),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.read_announcement(title.clone(), html.clone(), url.clone(), cx);
                        })),
                );
            }
            sidebar = sidebar.child(announcements);
        }
        let layout = if wide && has_side {
            div()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .flex()
                .items_start()
                .gap_8()
                .pb_10()
                .child(feed)
                .child(sidebar.w(fs(240.)).flex_shrink_0().pl_6())
        } else {
            div()
                .w_full()
                .max_w(px(880.))
                .min_w_0()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_8()
                .pb_10()
                .child(feed.flex_shrink_0())
                .when(has_side, |layout| {
                    layout.child(sidebar.w_full().flex_shrink_0())
                })
        };
        let list = div()
            .id("course-activity-scroll")
            .track_scroll(&self.feed_scroll)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pr_2()
            .child(layout);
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
