//! Courses dashboard view: year filters, continue-reading strip, and responsive animated course cards.
use crate::{
    RustZone,
    api::Course,
    cache::CourseViewMode,
    motion,
    theme::palette,
    ui::{
        button, button_accent, caption, card_shadow, contrast_text, divider_subtle, font_ui, icon,
        pill, r_lg, r_md, r_pill, r_sm, rgb, scroll_spec, tint,
    },
    views::kind_icon_and_color,
};
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, spacer, text};

impl RustZone {
    fn course_card(&self, course: &Course) -> El {
        let p = palette();
        let id = course.id;
        let pinned = self.state.is_course_pinned(id);
        let toc = self.content_cache.get(&id);
        let (done, total) = toc.map_or((0, 0), |t| t.completion());
        let unread_news = self
            .news_cache
            .get(&id)
            .map_or(0, |ns| {
                ns.iter()
                    .filter(|n| self.new_announcements.contains(&n.id))
                    .count()
            });
        let img = self.images.get(&id).and_then(|path| self.cached_image(path));
        let course_open = course.clone();

        // Banner artwork or clean geometric gradient fallback
        let banner = if let Some(image) = img.filter(|i| i.size().is_some()) {
            el().w_full()
                .h(108.0)
                .clip_rounded(r_md())
                .pixels_fit(image.pixels(), SurfaceFit::Fill)
        } else {
            let accent_hue = match id % 5 {
                0 => p.accent,
                1 => p.blue,
                2 => p.purple,
                3 => p.green,
                _ => p.yellow,
            };
            row()
                .w_full()
                .h(108.0)
                .px(16.0)
                .py(14.0)
                .items_end()
                .justify_between()
                .fill(tint(accent_hue, 0x22))
                .border_sides([0.0, 0.0, 1.0, 0.0], tint(accent_hue, 0x30))
                .child(
                    el().size(38.0, 38.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(tint(accent_hue, 0x32))
                        .center()
                        .child(icon("book", 19.0, rgb(accent_hue))),
                )
                .child(pill(course.code.clone(), accent_hue))
        };

        let pin_btn = motion::interactive(
            el().key(format!("course/{id}/pin"))
                .role("button")
                .label(if pinned { "Unpin course" } else { "Pin course" })
                .help(if pinned { "Unpin course" } else { "Pin course" })
                .size(28.0, 28.0)
                .center()
                .radius(r_sm())
                .continuous_corners()
                .fill(if pinned {
                    tint(p.yellow, 0x26)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(tint(p.foreground, 0x18))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut RustZone| {
                    s.state.toggle_pin_course(id);
                    s.state.save();
                    s.rebuild_visible_courses();
                })
                .child(icon(
                    if pinned { "star_filled" } else { "star" },
                    14.0,
                    if pinned { rgb(p.yellow) } else { rgb(p.muted) },
                )),
        );

        let mut meta = row().items_center().gap(8.0);
        if total > 0 {
            meta = meta.child(caption(format!("{done}/{total} items")));
        } else {
            meta = meta.child(caption("Course"));
        }
        if unread_news > 0 {
            meta = meta.child(pill(format!("{unread_news} new"), p.accent));
        }

        let mut progress_bar = el().h(0.0);
        if total > 0 {
            let pct = (done as f32 / total as f32).clamp(0.0, 1.0);
            progress_bar = el()
                .w_full()
                .h(3.0)
                .radius(2.0)
                .fill(tint(p.foreground, 0x14))
                .child(
                    el().h(3.0)
                        .w_frac(pct)
                        .radius(2.0)
                        .fill(rgb(p.accent))
                        .motion(motion::SMOOTH),
                );
        }

        motion::interactive_card(
            col()
                .key(format!("course-card/{id}"))
                .w(284.0)
                .radius(r_lg())
                .continuous_corners()
                .clip_rounded(r_lg())
                .fill(rgb(p.panel))
                .border(1.0, tint(p.foreground, 0x16))
                .hover_fill(rgb(p.raised))
                .hover_border(tint(p.accent, 0x66))
                .box_shadow(card_shadow())
                .motion(motion::SNAPPY)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut RustZone| s.open_course(course_open.clone()))
                .child(banner)
                .child(
                    col()
                        .w_full()
                        .padding(14.0)
                        .gap(8.0)
                        .child(
                            row()
                                .w_full()
                                .items_start()
                                .justify_between()
                                .gap(8.0)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .gap(3.0)
                                        .child(
                                            text(course.title())
                                                .font(font_ui(13.5, 600.0))
                                                .color(rgb(p.foreground))
                                                .max_lines(2),
                                        )
                                        .child(
                                            text(course.label())
                                                .font(font_ui(11.5, 400.0))
                                                .color(rgb(p.muted))
                                                .truncate(),
                                        ),
                                )
                                .child(pin_btn),
                        )
                        .child(meta)
                        .child(progress_bar),
                ),
        )
    }

    fn course_list_row(&self, course: &Course) -> El {
        let p = palette();
        let id = course.id;
        let pinned = self.state.is_course_pinned(id);
        let (done, total) = self
            .content_cache
            .get(&id)
            .map_or((0, 0), |t| t.completion());
        let course_open = course.clone();

        motion::interactive(
            row()
                .key(format!("course-row/{id}"))
                .w_full()
                .px(14.0)
                .py(11.0)
                .items_center()
                .justify_between()
                .gap(12.0)
                .radius(r_md())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, divider_subtle())
                .hover_fill(rgb(p.raised))
                .hover_border(tint(p.accent, 0x55))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut RustZone| s.open_course(course_open.clone()))
                .child(
                    row()
                        .items_center()
                        .gap(12.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            el().size(32.0, 32.0)
                                .radius(r_sm())
                                .continuous_corners()
                                .fill(tint(p.accent, 0x22))
                                .center()
                                .child(icon("book", 16.0, rgb(p.accent))),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(course.title())
                                        .font(font_ui(13.5, 600.0))
                                        .color(rgb(p.foreground))
                                        .truncate(),
                                )
                                .child(
                                    text(course.label())
                                        .font(font_ui(11.5, 400.0))
                                        .color(rgb(p.muted))
                                        .truncate(),
                                ),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap(10.0)
                        .child(if total > 0 {
                            caption(format!("{done}/{total}"))
                        } else {
                            el()
                        })
                        .child(if pinned {
                            icon("star_filled", 14.0, rgb(p.yellow))
                        } else {
                            el()
                        })
                        .child(icon("chevron", 14.0, rgb(p.muted))),
                ),
        )
    }

    pub fn dashboard(&self) -> El {
        let p = palette();

        // Collect distinct academic years
        let mut years: Vec<u32> = self.courses.iter().filter_map(Course::year).collect();
        years.sort_unstable();
        years.dedup();
        years.reverse();

        let mut year_bar = row().items_center().gap(6.0);
        let all_active = self.year.is_none();
        year_bar = year_bar.child(motion::interactive(
            el().key("year/all")
                .px(10.0)
                .py(5.0)
                .radius(r_pill())
                .continuous_corners()
                .fill(if all_active {
                    rgb(p.accent)
                } else {
                    rgb(p.panel)
                })
                .border(
                    1.0,
                    if all_active {
                        rgb(p.accent)
                    } else {
                        tint(p.foreground, 0x16)
                    },
                )
                .hover_fill(if all_active {
                    rgb(p.accent)
                } else {
                    tint(p.foreground, 0x14)
                })
                .motion(motion::SNAPPY)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut RustZone| {
                    s.year = None;
                    s.rebuild_visible_courses();
                })
                .child(
                    text("All years")
                        .font(font_ui(12.0, if all_active { 600.0 } else { 500.0 }))
                        .color(if all_active {
                            contrast_text(p.accent)
                        } else {
                            rgb(p.muted)
                        }),
                ),
        ));
        for y in years {
            let active = self.year == Some(y);
            year_bar = year_bar.child(motion::interactive(
                el().key(format!("year/{y}"))
                    .px(10.0)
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
                    .hover_fill(if active {
                        rgb(p.accent)
                    } else {
                        tint(p.foreground, 0x14)
                    })
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| {
                        s.year = Some(y);
                        s.rebuild_visible_courses();
                    })
                    .child(
                        text(format!("{y}"))
                            .font(font_ui(12.0, if active { 600.0 } else { 500.0 }))
                            .color(if active {
                                contrast_text(p.accent)
                            } else {
                                rgb(p.muted)
                            }),
                    ),
            ));
        }

        let sort_btn = button(
            "courses/sort",
            format!("Sort: {}", self.state.course_sort.label()),
        )
        .on_press(|s: &mut RustZone| {
            s.state.course_sort = s.state.course_sort.next();
            s.state.save();
            s.rebuild_visible_courses();
        });

        let view_toggle = button(
            "courses/view-mode",
            match self.state.course_view_mode {
                CourseViewMode::Grid => "Grid",
                CourseViewMode::List => "List",
            },
        )
        .on_press(|s: &mut RustZone| {
            s.state.course_view_mode = match s.state.course_view_mode {
                CourseViewMode::Grid => CourseViewMode::List,
                CourseViewMode::List => CourseViewMode::Grid,
            };
            s.state.save();
        });

        let toolbar = row()
            .w_full()
            .items_center()
            .justify_between()
            .gap(12.0)
            .child(
                col()
                    .gap(3.0)
                    .child(
                        text("My Courses")
                            .font(font_ui(22.0, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(caption(format!(
                        "{} enrolled courses",
                        self.visible_courses_cache.len()
                    ))),
            )
            .child(
                row()
                    .items_center()
                    .gap(8.0)
                    .child(year_bar)
                    .child(sort_btn)
                    .child(view_toggle),
            );

        let mut content = col()
            .w_full()
            .px(28.0)
            .py(24.0)
            .gap(22.0)
            .child(toolbar);

        // Continue reading / recent topics strip
        if !self.state.recent_topics.is_empty() {
            let mut recent_row = row().w_full().gap(10.0).flex_wrap();
            for item in self.state.recent_topics.iter().take(4) {
                let (ic, color) = kind_icon_and_color(&item.kind);
                let cid = item.course_id;
                let tid = item.topic_id;
                recent_row = recent_row.child(motion::interactive_card(
                    row()
                        .key(format!("recent/{cid}/{tid}"))
                        .w(260.0)
                        .px(12.0)
                        .py(10.0)
                        .items_center()
                        .gap(10.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(rgb(p.panel))
                        .border(1.0, tint(p.foreground, 0x16))
                        .hover_fill(rgb(p.raised))
                        .hover_border(tint(color, 0x66))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.jump_to_topic(cid, tid))
                        .child(
                            el().size(30.0, 30.0)
                                .radius(r_sm())
                                .continuous_corners()
                                .fill(tint(color, 0x22))
                                .center()
                                .child(icon(ic, 15.0, rgb(color))),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(item.title.as_str())
                                        .font(font_ui(12.5, 500.0))
                                        .color(rgb(p.foreground))
                                        .truncate(),
                                )
                                .child(
                                    text(item.course_title.as_str())
                                        .font(font_ui(11.0, 400.0))
                                        .color(rgb(p.muted))
                                        .truncate(),
                                ),
                        ),
                ));
            }
            content = content.child(
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        text("Continue where you left off")
                            .font(font_ui(12.0, 600.0))
                            .color(rgb(p.muted)),
                    )
                    .child(recent_row),
            );
        }

        // Error or empty state
        if self.visible_courses_cache.is_empty() {
            if self.loading {
                content = content.child(
                    col()
                        .w_full()
                        .py(60.0)
                        .center()
                        .gap(10.0)
                        .child(
                            text("Loading your LearningZone courses…")
                                .font(font_ui(14.0, 500.0))
                                .color(rgb(p.muted)),
                        ),
                );
            } else {
                let err_text = self.error.clone().unwrap_or_else(|| {
                    "No courses found. Sign in to DMU LearningZone to load your modules.".into()
                });
                content = content.child(
                    col()
                        .w_full()
                        .py(60.0)
                        .center()
                        .gap(14.0)
                        .child(icon("lock", 28.0, rgb(p.muted)))
                        .child(
                            text(err_text)
                                .font(font_ui(13.5, 400.0))
                                .color(rgb(p.muted))
                                .wrap(),
                        )
                        .child(
                            row()
                                .gap(10.0)
                                .child(
                                    button_accent("courses/sign-in", "Sign in with Browser")
                                        .on_press(|s: &mut RustZone| s.start_browser_login(false)),
                                )
                                .child(
                                    button("courses/paste-cookie", "Paste Session Cookie")
                                        .on_press(|s: &mut RustZone| s.cookie_modal = true),
                                ),
                        ),
                );
            }
        } else {
            let list_el = match self.state.course_view_mode {
                CourseViewMode::Grid => {
                    let mut grid = row().w_full().gap(16.0).flex_wrap();
                    for c in &self.visible_courses_cache {
                        grid = grid.child(self.course_card(c));
                    }
                    grid
                }
                CourseViewMode::List => {
                    let mut stack = col().w_full().gap(8.0);
                    for c in &self.visible_courses_cache {
                        stack = stack.child(self.course_list_row(c));
                    }
                    stack
                }
            };
            content = content.child(list_el);
        }

        content = content.child(spacer().h(24.0));

        col()
            .key("scroll/courses")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(scroll_spec())
            .child(content)
    }
}
