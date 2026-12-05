//! Animated frosted-backdrop modals: Command Palette, Settings, Sign-in/Cookie, Note Editor, Lightbox, and Help.
use crate::{
    NoteEditor, PaletteAction, PaletteItem, RustZone, View, cache, motion, platform,
    theme::palette,
    ui::{
        button, button_accent, button_icon, caption, contrast_text, divider_color, divider_subtle,
        font_mono, font_ui, h_divider, icon, icon_button, kbd, modal_shadow, pill, r_lg, r_md,
        r_pill, r_sm, rgb, scroll_spec, tint,
    },
};
use rune::{Color, Cursor, El, SurfaceFit, col, el, row, text, text_input};

fn modal_backdrop(key: &str, dismiss: impl Fn(&mut RustZone) + 'static, card: El) -> El {
    el().key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(Color::BLACK.alpha(0.52))
        .backdrop_blur(8.0)
        .transition(motion::backdrop_transition())
        .transition_motion(motion::SNAPPY, motion::SNAPPY)
        .modal(true, dismiss)
        .child(card)
}

impl RustZone {
    pub fn palette_results(&self) -> Vec<PaletteItem> {
        let q = self.palette_query().trim().to_lowercase();
        let mut items = Vec::new();

        let builtins = [
            ("Courses", "View all enrolled modules", "View", PaletteAction::View(View::Courses)),
            ("Deadlines", "Upcoming assignments & quizzes", "View", PaletteAction::View(View::Deadlines)),
            ("Announcements", "Course news feed", "View", PaletteAction::View(View::Announcements)),
            ("Grades", "All grades overview", "View", PaletteAction::View(View::Grades)),
            ("Refresh data", "Sync courses & content now", "Action", PaletteAction::Refresh),
            ("Sign in with Browser", "Open DMU SSO sign-in popup", "Auth", PaletteAction::BrowserLogin),
            ("Paste Session Cookie", "Manually update session cookie", "Auth", PaletteAction::CookieModal),
            ("Settings", "Themes, font size, keyring, cache", "App", PaletteAction::Settings),
        ];
        for (title, sub, badge, action) in builtins {
            if q.is_empty()
                || title.to_lowercase().contains(&q)
                || sub.to_lowercase().contains(&q)
            {
                items.push(PaletteItem {
                    title: title.into(),
                    subtitle: sub.into(),
                    badge: badge.into(),
                    action,
                });
            }
        }

        for c in &self.courses {
            if q.is_empty()
                || c.title().to_lowercase().contains(&q)
                || c.label().to_lowercase().contains(&q)
            {
                items.push(PaletteItem {
                    title: c.title().to_owned(),
                    subtitle: c.label().to_owned(),
                    badge: "Course".into(),
                    action: PaletteAction::Course(c.id),
                });
            }
        }

        if !q.is_empty() {
            for (cid, toc) in &self.content_cache {
                let cname = self
                    .courses
                    .iter()
                    .find(|c| c.id == *cid)
                    .map(|c| c.title().to_owned())
                    .unwrap_or_default();
                for m in &toc.modules {
                    for t in &m.topics {
                        if t.title.to_lowercase().contains(&q) {
                            items.push(PaletteItem {
                                title: t.title.clone(),
                                subtitle: format!("{cname} / {}", m.title),
                                badge: t.kind(),
                                action: PaletteAction::Topic(*cid, t.topic_id),
                            });
                            if items.len() >= 40 {
                                return items;
                            }
                        }
                    }
                }
            }
        }
        items
    }

    pub fn palette_modal(&self) -> El {
        let p = palette();
        let results = self.palette_results();
        let selected = self.palette_selected.min(results.len().saturating_sub(1));

        let mut list = col().w_full().padding(8.0).gap(4.0);
        if results.is_empty() {
            list = list.child(
                col()
                    .w_full()
                    .py(32.0)
                    .center()
                    .child(caption("No matching commands or topics")),
            );
        } else {
            for (ix, item) in results.iter().enumerate() {
                let active = ix == selected;
                let act = item.action.clone();
                list = list.child(motion::interactive(
                    row()
                        .key(format!("pal/item/{ix}"))
                        .w_full()
                        .px(12.0)
                        .py(9.0)
                        .items_center()
                        .justify_between()
                        .gap(10.0)
                        .radius(r_sm())
                        .continuous_corners()
                        .fill(if active {
                            tint(p.accent, 0x26)
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(tint(p.foreground, 0x12))
                        .motion(motion::SNAPPY)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut RustZone| s.run_palette_action(act.clone()))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(
                                    text(item.title.as_str())
                                        .font(font_ui(13.0, if active { 600.0 } else { 500.0 }))
                                        .color(rgb(p.foreground))
                                        .truncate(),
                                )
                                .child(caption(item.subtitle.clone())),
                        )
                        .child(pill(item.badge.clone(), if active { p.accent } else { p.muted })),
                ));
            }
        }

        let card = col()
            .key("modal/palette-card")
            .w(580.0)
            .h(480.0)
            .radius(r_lg())
            .continuous_corners()
            .clip_rounded(r_lg())
            .fill(rgb(p.panel))
            .border(1.0, tint(p.foreground, 0x22))
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                row()
                    .w_full()
                    .px(16.0)
                    .py(13.0)
                    .items_center()
                    .gap(10.0)
                    .child(icon("search", 16.0, rgb(p.accent)))
                    .child(
                        text_input(&self.palette_edit, font_ui(14.5, 400.0))
                            .key("palette/input")
                            .label("Command palette search")
                            .single_line()
                            .grow(1.0)
                            .color(rgb(p.foreground))
                            .placeholder("Jump to course, topic, or command…", rgb(p.muted))
                            .on_edit(|s: &mut RustZone| &mut s.palette_edit),
                    )
                    .child(kbd("Esc")),
            )
            .child(h_divider())
            .child(
                col()
                    .key("scroll/palette")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(scroll_spec())
                    .child(list),
            );

        modal_backdrop("modal/palette", |s| s.palette_open = false, card)
    }

    pub fn settings_modal(&self) -> El {
        let p = palette();

        // Theme swatches
        let mut themes_row = row().w_full().gap(8.0).flex_wrap();
        let auto_active = self.state.theme_override.is_none();
        themes_row = themes_row.child(motion::interactive(
            el().key("theme/auto")
                .px(11.0)
                .py(7.0)
                .radius(r_sm())
                .continuous_corners()
                .fill(if auto_active { rgb(p.accent) } else { rgb(p.raised) })
                .border(1.0, if auto_active { rgb(p.accent) } else { divider_subtle() })
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut RustZone| s.set_theme_override(None))
                .child(
                    text("System / Omarchy")
                        .font(font_ui(12.0, 600.0))
                        .color(if auto_active {
                            contrast_text(p.accent)
                        } else {
                            rgb(p.foreground)
                        }),
                ),
        ));
        for entry in &self.available_themes {
            let active = self.state.theme_override.as_deref() == Some(entry.name.as_str());
            let name = entry.name.clone();
            themes_row = themes_row.child(motion::interactive(
                row()
                    .key(format!("theme/{}", entry.name))
                    .px(10.0)
                    .py(6.5)
                    .items_center()
                    .gap(7.0)
                    .radius(r_sm())
                    .continuous_corners()
                    .fill(if active { tint(p.accent, 0x26) } else { rgb(p.raised) })
                    .border(1.0, if active { rgb(p.accent) } else { divider_subtle() })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.set_theme_override(Some(name.clone())))
                    .child(
                        el().size(12.0, 12.0)
                            .radius(6.0)
                            .fill(rgb(entry.accent))
                            .border(1.0, rgb(entry.foreground)),
                    )
                    .child(
                        text(entry.name.as_str())
                            .font(font_ui(12.0, 500.0))
                            .color(rgb(p.foreground)),
                    ),
            ));
        }

        let body = col()
            .w_full()
            .padding(20.0)
            .gap(18.0)
            // Appearance
            .child(
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        text("Appearance")
                            .font(font_ui(13.5, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(themes_row)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(caption(format!(
                                "Interface font size: {:.0} px",
                                palette().font_size
                            )))
                            .child(
                                row()
                                    .gap(6.0)
                                    .child(
                                        button("settings/font-minus", "−")
                                            .on_press(|s: &mut RustZone| s.adjust_ui_font_size(-1.0)),
                                    )
                                    .child(
                                        button("settings/font-reset", "Reset")
                                            .on_press(|s: &mut RustZone| s.reset_ui_font_size()),
                                    )
                                    .child(
                                        button("settings/font-plus", "+")
                                            .on_press(|s: &mut RustZone| s.adjust_ui_font_size(1.0)),
                                    ),
                            ),
                    ),
            )
            .child(h_divider())
            // DMU Keyring Credentials
            .child(
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .items_center()
                            .justify_between()
                            .child(
                                text("DMU Auto Sign-in (System Keyring)")
                                    .font(font_ui(13.5, 700.0))
                                    .color(rgb(p.foreground)),
                            )
                            .child(pill(
                                if self.has_saved_credentials {
                                    "Saved"
                                } else {
                                    "Not saved"
                                },
                                if self.has_saved_credentials {
                                    p.green
                                } else {
                                    p.muted
                                },
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(
                                el().grow(1.0)
                                    .px(10.0)
                                    .py(8.0)
                                    .radius(r_sm())
                                    .fill(rgb(p.background))
                                    .border(1.0, divider_color())
                                    .child(
                                        text_input(&self.cred_username_edit, font_ui(13.0, 400.0))
                                            .key("settings/username")
                                            .label("DMU username")
                                            .single_line()
                                            .w_full()
                                            .color(rgb(p.foreground))
                                            .placeholder("DMU username (e.g. p1234567)", rgb(p.muted))
                                            .on_edit(|s: &mut RustZone| &mut s.cred_username_edit),
                                    ),
                            )
                            .child(
                                el().grow(1.0)
                                    .px(10.0)
                                    .py(8.0)
                                    .radius(r_sm())
                                    .fill(rgb(p.background))
                                    .border(1.0, divider_color())
                                    .child(
                                        text_input(&self.cred_password_edit, font_ui(13.0, 400.0))
                                            .key("settings/password")
                                            .label("DMU password")
                                            .single_line()
                                            .secure()
                                            .w_full()
                                            .color(rgb(p.foreground))
                                            .placeholder("Password", rgb(p.muted))
                                            .on_edit(|s: &mut RustZone| &mut s.cred_password_edit),
                                    ),
                            ),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .child(
                                button_accent("settings/save-creds", "Save credentials")
                                    .on_press(|s: &mut RustZone| s.save_dmu_credentials()),
                            )
                            .child(
                                button("settings/clear-creds", "Clear")
                                    .on_press(|s: &mut RustZone| s.clear_dmu_credentials()),
                            )
                            .child(
                                button("settings/browser-login", "Sign in via browser")
                                    .on_press(|s: &mut RustZone| s.start_browser_login(false)),
                            ),
                    ),
            )
            .child(h_divider())
            // Cache stats
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        col()
                            .gap(2.0)
                            .child(
                                text("Preview & Download Cache")
                                    .font(font_ui(13.5, 700.0))
                                    .color(rgb(p.foreground)),
                            )
                            .child(
                                row()
                                    .items_center()
                                    .gap(12.0)
                                    .child(
                                        row()
                                            .items_center()
                                            .gap(5.0)
                                            .child(icon("layers", 12.0, rgb(p.muted)))
                                            .child(caption(cache::format_bytes(
                                                self.cache_stats.previews_bytes,
                                            ))),
                                    )
                                    .child(
                                        row()
                                            .items_center()
                                            .gap(5.0)
                                            .child(icon("download", 12.0, rgb(p.muted)))
                                            .child(caption(cache::format_bytes(
                                                self.cache_stats.downloads_bytes,
                                            ))),
                                    ),
                            ),
                    )
                    .child(
                        button_icon("settings/clear-cache", "trash", "Clear previews")
                            .on_press(|s: &mut RustZone| s.clear_preview_cache()),
                    ),
            );

        let card = col()
            .key("modal/settings-card")
            .w(640.0)
            .h(560.0)
            .radius(r_lg())
            .continuous_corners()
            .clip_rounded(r_lg())
            .fill(rgb(p.panel))
            .border(1.0, tint(p.foreground, 0x22))
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                row()
                    .w_full()
                    .px(20.0)
                    .py(14.0)
                    .items_center()
                    .justify_between()
                    .child(
                        text("Settings")
                            .font(font_ui(16.0, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(
                        icon_button("settings/close", "close", "Close (Esc)")
                            .on_press(|s: &mut RustZone| s.settings_modal = false),
                    ),
            )
            .child(h_divider())
            .child(
                col()
                    .key("scroll/settings")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(scroll_spec())
                    .child(body),
            );

        modal_backdrop("modal/settings", |s| s.settings_modal = false, card)
    }

    pub fn cookie_modal(&self) -> El {
        let p = palette();
        let mut content = col()
            .w_full()
            .padding(20.0)
            .gap(14.0)
            .child(
                text("Sign in to DMU LearningZone with the browser popup, or paste a copied Cookie header from your clipboard.")
                    .font(font_ui(13.0, 400.0))
                    .color(rgb(p.muted))
                    .wrap(),
            )
            .child(
                row()
                    .gap(10.0)
                    .child(
                        button_accent("cookie/browser", "Sign in with Browser")
                            .on_press(|s: &mut RustZone| s.start_browser_login(false)),
                    )
                    .child(
                        button_icon("cookie/paste", "clipboard", "Paste Cookie from Clipboard")
                            .on_press(|s: &mut RustZone| s.paste_cookie_from_clipboard()),
                    ),
            );

        if let Some(err) = &self.cookie_modal_error {
            content = content.child(
                col()
                    .w_full()
                    .padding(10.0)
                    .radius(r_sm())
                    .fill(tint(p.red, 0x22))
                    .border(1.0, tint(p.red, 0x55))
                    .child(
                        text(err.as_str())
                            .w_full()
                            .font(font_ui(12.5, 500.0))
                            .color(rgb(p.red))
                            .wrap(),
                    ),
            );
        }

        let card = col()
            .key("modal/cookie-card")
            .w(500.0)
            .radius(r_lg())
            .continuous_corners()
            .fill(rgb(p.panel))
            .border(1.0, tint(p.foreground, 0x22))
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                row()
                    .w_full()
                    .px(20.0)
                    .py(14.0)
                    .items_center()
                    .justify_between()
                    .child(
                        text("Sign in to LearningZone")
                            .font(font_ui(15.5, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(
                        icon_button("cookie/close", "close", "Close (Esc)")
                            .on_press(|s: &mut RustZone| s.cookie_modal = false),
                    ),
            )
            .child(h_divider())
            .child(content);

        modal_backdrop("modal/cookie", |s| s.cookie_modal = false, card)
    }

    pub fn note_modal(&self) -> El {
        let p = palette();
        let Some(editor) = &self.note_editor else {
            return el();
        };
        let words = NoteEditor::word_count(&self.note_edit);
        let lines = NoteEditor::line_count(&self.note_edit);
        let dirty = editor.is_dirty(&self.note_edit);

        let card = col()
            .key("modal/note-card")
            .w(680.0)
            .h(520.0)
            .radius(r_lg())
            .continuous_corners()
            .clip_rounded(r_lg())
            .fill(rgb(p.panel))
            .border(1.0, tint(p.foreground, 0x22))
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                row()
                    .w_full()
                    .px(20.0)
                    .py(14.0)
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(icon("file_text", 16.0, rgb(p.accent)))
                            .child(
                                text(editor.title.as_str())
                                    .font(font_ui(15.0, 700.0))
                                    .color(rgb(p.foreground))
                                    .truncate(),
                            )
                            .child(if dirty {
                                pill("Unsaved", p.yellow)
                            } else {
                                pill("Saved", p.green)
                            }),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .child(
                                button_accent("note/save", "Save").on_press(|s: &mut RustZone| {
                                    s.save_and_close_note_editor();
                                }),
                            )
                            .child(
                                icon_button("note/close", "close", "Save & Close (Esc)")
                                    .on_press(|s: &mut RustZone| s.save_and_close_note_editor()),
                            ),
                    ),
            )
            .child(h_divider())
            .child(
                col()
                    .key("scroll/note-editor")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(18.0)
                    .fill(rgb(p.background))
                    .scroll(scroll_spec())
                    .child(
                        text_input(&self.note_edit, font_mono(13.5, 400.0).lh(21.0))
                            .key("note/input")
                            .label("Topic notes")
                            .w_full()
                            .grow(1.0)
                            .color(rgb(p.foreground))
                            .placeholder("Write study notes for this topic…", rgb(p.muted))
                            .on_edit(|s: &mut RustZone| &mut s.note_edit),
                    ),
            )
            .child(h_divider())
            .child(
                row()
                    .w_full()
                    .px(18.0)
                    .py(10.0)
                    .items_center()
                    .justify_between()
                    .child(
                        row()
                            .items_center()
                            .gap(12.0)
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("type", 12.0, rgb(p.muted)))
                                    .child(caption(format!("{words}w"))),
                            )
                            .child(
                                row()
                                    .items_center()
                                    .gap(5.0)
                                    .child(icon("list", 12.0, rgb(p.muted)))
                                    .child(caption(format!("{lines}L"))),
                            ),
                    )
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .child(kbd(format!("{}S to save", platform::MOD_PREFIX)))
                            .child(
                                button("note/clear", "Clear").on_press(|s: &mut RustZone| {
                                    s.note_edit.clear();
                                }),
                            ),
                    ),
            );

        modal_backdrop("modal/note", |s| s.save_and_close_note_editor(), card)
    }

    pub fn image_lightbox(&self) -> Option<El> {
        let p = palette();
        let (path, alt) = self.lightbox_image.as_ref()?;
        let img = self.cached_image(path).filter(|i| i.size().is_some())?;
        let card = col()
            .key("modal/lightbox-card")
            .max_w(960.0)
            .max_h(680.0)
            .padding(16.0)
            .gap(10.0)
            .radius(r_lg())
            .continuous_corners()
            .fill(rgb(p.panel))
            .border(1.0, tint(p.foreground, 0x22))
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                el().size(880.0, 580.0)
                    .radius(r_md())
                    .clip_rounded(r_md())
                    .pixels_fit(img.pixels(), SurfaceFit::Fit),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(caption(alt.clone()))
                    .child(
                        button("lightbox/close", "Close")
                            .on_press(|s: &mut RustZone| s.lightbox_image = None),
                    ),
            );
        Some(modal_backdrop(
            "modal/lightbox",
            |s| s.lightbox_image = None,
            card,
        ))
    }

    pub fn help_modal(&self) -> El {
        let p = palette();
        let m = platform::MOD_PREFIX;
        let shortcuts = [
            (format!("{m}K"), "Open command palette"),
            ("/".into(), "Focus search filter"),
            ("1 – 4".into(), "Switch top-level view or course tab"),
            ("R".into(), "Refresh current data"),
            (format!("{m},"), "Open Settings"),
            (format!("{m}+ / {m}- / {m}0"), "Zoom PDF or adjust UI font size"),
            (format!("{m}S"), "Save topic note"),
            ("j / k".into(), "Next / previous quiz question"),
            ("1 – 9".into(), "Select quiz option"),
            ("f".into(), "Flag quiz question"),
            ("Esc / Backspace".into(), "Close modal, viewer, or return home"),
            ("?".into(), "Toggle this shortcuts panel"),
        ];

        let mut rows = col().w_full().padding(20.0).gap(10.0);
        for (keys, desc) in shortcuts {
            rows = rows.child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        text(desc)
                            .font(font_ui(13.0, 400.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(kbd(keys)),
            );
        }

        let card = col()
            .key("modal/help-card")
            .w(460.0)
            .radius(r_lg())
            .continuous_corners()
            .fill(rgb(p.panel))
            .border(1.0, tint(p.foreground, 0x22))
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                row()
                    .w_full()
                    .px(20.0)
                    .py(14.0)
                    .items_center()
                    .justify_between()
                    .child(
                        text("Keyboard Shortcuts")
                            .font(font_ui(15.5, 700.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(
                        icon_button("help/close", "close", "Close (Esc)")
                            .on_press(|s: &mut RustZone| s.help_open = false),
                    ),
            )
            .child(h_divider())
            .child(rows);

        let _ = r_pill;
        modal_backdrop("modal/help", |s| s.help_open = false, card)
    }
}
