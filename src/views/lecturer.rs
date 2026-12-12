use crate::{
    RustZone,
    lecturer::Kind,
    lecturer_manage::ManageTab,
    theme::palette,
    ui::{
        button_icon, button_icon_accent, caption, divider_color, font_ui, icon, icon_button, r_md,
        rgb, scroll_spec, tint,
    },
};
use rune::{El, TextEdit, col, el, row, text, text_input};

pub(super) fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Lesson => "book",
        Kind::Module => "folder",
        Kind::Quiz => "clipboard-check",
        Kind::Assignment => "file_text",
        Kind::Announcement => "bell",
    }
}

pub(super) fn input_field(
    key: &str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    multiline: bool,
    access: fn(&mut RustZone) -> &mut TextEdit,
) -> El {
    let p = palette();
    let mut input = text_input(edit, font_ui(14.0, 400.0).lh(22.0))
        .key(key)
        .label(label)
        .w_full()
        .color(rgb(p.foreground))
        .placeholder(placeholder, rgb(p.muted))
        .on_edit(access);
    if multiline {
        input = input.min_h(if matches!(label, "Instructions" | "Description") {
            84.0
        } else {
            180.0
        });
    } else {
        input = input.single_line();
    }
    col()
        .key(format!("{key}/field"))
        .w_full()
        .gap(7.0)
        .child(caption(label))
        .child(
            el().w_full()
                .padding(12.0)
                .radius(r_md())
                .fill(rgb(p.panel))
                .border(1.0, divider_color())
                .child(input),
        )
}

impl RustZone {
    pub fn lecturer_page(&self, viewport_w: f32) -> El {
        if self.lecturer.manage.tab != ManageTab::Create {
            return self.lecturer_management_page(viewport_w);
        }
        let p = palette();
        let s = &self.lecturer;
        let contextual = self.course_tab == crate::CourseTab::Content;
        let mut content = col().w_full().gap(18.0);
        if let Some(error) = &s.error {
            content = content.child(
                text(error)
                    .font(font_ui(13.0, 400.0))
                    .color(rgb(p.red))
                    .wrap(),
            );
        }
        let mut footer = row()
            .w_full()
            .items_center()
            .justify_between()
            .gap(8.0)
            .child(
                if matches!(s.kind, Kind::Module | Kind::Lesson) && s.receipt.is_none() {
                    button_icon(
                        "lecturer/create-visibility",
                        if s.hidden { "eye-off" } else { "eye" },
                        if s.hidden { "Hidden" } else { "Visible" },
                    )
                    .help(if s.hidden {
                        "Hidden from students"
                    } else {
                        "Visible to students"
                    })
                    .on_press(|s: &mut RustZone| s.lecturer.hidden = !s.lecturer.hidden)
                } else {
                    caption(if s.dirty() { "Unsaved" } else { "Draft" })
                },
            );
        if s.publishing {
            return self.lecturer_page_frame(
                "Create",
                "plus",
                caption("Publishing…"),
                None,
                viewport_w,
            );
        }
        if let Some(receipt) = &s.receipt {
            let url = receipt.url.clone();
            if s.kind == Kind::Assignment {
                let id = receipt.id;
                let name = s.title.text.clone();
                content = content.child(button_icon("lecturer/brief", "paperclip", "Attach brief in Brightspace")
                    .on_press(move |s: &mut RustZone| s.brief_window(id, &name)));
            }
            content = content
                .child(icon(
                    if receipt.complete { "check" } else { "help" },
                    28.0,
                    rgb(p.accent),
                ))
                .child(caption(&receipt.message).wrap());
            footer = footer.child(
                row()
                    .gap(8.0)
                    .child(
                        button_icon("lecturer/new", "plus", "New")
                            .on_press(|s: &mut RustZone| s.lecturer.new_draft()),
                    )
                    .child(
                        button_icon_accent(
                            "lecturer/open-published",
                            "external",
                            "Open in LearningZone",
                        )
                        .on_press(move |s: &mut RustZone| s.open_url(&url)),
                    ),
            );
            return self.lecturer_page_frame("Create", "plus", content, Some(footer), viewport_w);
        }
        let mut types = row().w_full().gap(6.0).wrap();
        for kind in Kind::ALL {
            types = types.child(
                button_icon(
                    format!("lecturer/kind/{}", kind.label()),
                    kind_icon(kind),
                    kind.label(),
                )
                .fill(if kind == s.kind {
                    tint(p.accent, 0x28)
                } else {
                    rgb(p.panel)
                })
                .border(
                    1.0,
                    if kind == s.kind {
                        tint(p.accent, 0x88)
                    } else {
                        divider_color()
                    },
                )
                .on_press(move |s: &mut RustZone| {
                    if !matches!(kind, Kind::Module | Kind::Lesson | Kind::Announcement)
                        && !s.lecturer.resources.is_empty()
                    {
                        s.lecturer.error =
                            Some("Remove the attachments before switching to this type.".into());
                        return;
                    }
                    s.lecturer.kind = kind;
                    if !matches!(kind, Kind::Lesson | Kind::Module) {
                        s.lecturer.hidden = false;
                    }
                }),
            );
        }
        if !contextual {
            content = content.child(types).child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        text(format!("New {}", s.kind.label().to_lowercase()))
                            .font(font_ui(17.0, 600.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .child(
                                button_icon(
                                    "lecturer/drafts-toggle",
                                    "folder",
                                    format!("Drafts ({})", s.drafts.len()),
                                )
                                .on_press(|s: &mut RustZone| {
                                    s.lecturer.show_drafts = !s.lecturer.show_drafts
                                }),
                            )
                            .child(
                                icon_button("lecturer/new", "plus", "New draft")
                                    .on_press(|s: &mut RustZone| s.lecturer.new_draft()),
                            ),
                    ),
            );
        }
        if s.show_drafts {
            let mut drafts = col().key("lecturer/drafts-list").w_full().gap(6.0);
            if s.drafts.is_empty() {
                drafts = drafts.child(caption("No drafts yet"));
            }
            for (i, d) in s.drafts.iter().enumerate() {
                drafts = drafts.child(
                    button_icon(format!("lecturer/draft/{i}"), kind_icon(d.kind), &d.title)
                        .on_press(move |s: &mut RustZone| {
                            s.lecturer.edit(i);
                            s.lecturer.show_drafts = false;
                        }),
                );
            }
            content = content.child(drafts);
        }
        if s.kind == Kind::Quiz {
            content = content.child(self.author_quiz_view(viewport_w));
            if s.loaded {
                footer = footer.child(
                    row()
                        .gap(8.0)
                        .child(
                            button_icon("lecturer/save", "save", "Save draft")
                                .on_press(|s: &mut RustZone| s.save_lecturer_draft()),
                        )
                        .child(
                            button_icon_accent("lecturer/publish", "upload", "Publish")
                                .on_press(|s: &mut RustZone| s.publish_lecturer_item()),
                        ),
                );
            }
            return self.lecturer_page_frame("Create", "plus", content, Some(footer), viewport_w);
        }
        if matches!(s.kind, Kind::Lesson | Kind::Module) {
            let toc = self.content_cache.get(&s.course_id).or(self.toc.as_ref());
            let selected = toc
                .and_then(|t| {
                    s.module_id
                        .and_then(|id| t.modules.iter().find_map(|m| m.find(id)))
                })
                .map(|m| m.title.as_str())
                .unwrap_or(if s.kind == Kind::Module {
                    "Course root"
                } else {
                    "Choose a module"
                });
            content = content.child(
                col()
                    .key("lecturer/module-picker")
                    .w_full()
                    .gap(7.0)
                    .child(caption(if s.kind == Kind::Module {
                        "Parent module"
                    } else {
                        "Module"
                    }))
                    .child(
                        button_icon("lecturer/modules-toggle", "folder", selected)
                            .child(el().grow(1.0))
                            .child(icon("chevron", 13.0, rgb(p.muted)).icon_rotation(
                                if s.show_modules {
                                    -std::f32::consts::FRAC_PI_2
                                } else {
                                    std::f32::consts::FRAC_PI_2
                                },
                            ))
                            .on_press(|s: &mut RustZone| {
                                s.lecturer.show_modules = !s.lecturer.show_modules
                            }),
                    ),
            );
            if s.show_modules {
                if s.kind == Kind::Module {
                    content = content.child(
                        button_icon("lecturer/module-root", "layers", "Course root").on_press(
                            |s: &mut RustZone| {
                                s.lecturer.module_id = None;
                                s.lecturer.show_modules = false;
                            },
                        ),
                    );
                }
                content = content.child(if let Some(toc) = toc {
                    module_choices(&toc.modules, s.module_id)
                } else {
                    caption("Loading modules…")
                });
            }
        }
        content = content
            .child(input_field(
                "lecturer/title",
                "Title",
                &s.title,
                "Untitled",
                false,
                |s| &mut s.lecturer.title,
            ))
            .child(input_field(
                "lecturer/body",
                match s.kind {
                    Kind::Module => "Description",
                    Kind::Assignment | Kind::Quiz => "Instructions",
                    Kind::Announcement => "Message",
                    _ => "Content",
                },
                &s.body,
                match s.kind {
                    Kind::Lesson => "Write your lesson…",
                    Kind::Module => "Add a description…",
                    Kind::Quiz => "Add quiz instructions…",
                    Kind::Assignment => "Describe the assignment…",
                    Kind::Announcement => "Write your announcement…",
                },
                true,
                |s| &mut s.lecturer.body,
            ));
        if s.kind == Kind::Assignment {
            content = content.child(self.author_due_controls()).child(
                input_field("lecturer/points", "Points", &s.points, "100", false, |s| {
                    &mut s.lecturer.points
                })
                .max_w(160.0),
            );
        }
        if matches!(s.kind, Kind::Lesson | Kind::Module | Kind::Announcement) {
            content = content.child(self.composer_resource_panel());
        }
        if s.loaded {
            footer = footer.child(
                row()
                    .gap(8.0)
                    .child(
                        button_icon("lecturer/save", "save", "Save draft")
                            .on_press(|s: &mut RustZone| s.save_lecturer_draft()),
                    )
                    .child(
                        button_icon_accent(
                            "lecturer/publish",
                            if s.hidden { "eye-off" } else { "upload" },
                            if s.hidden { "Create hidden" } else { "Publish" },
                        )
                        .on_press(|s: &mut RustZone| s.publish_lecturer_item()),
                    ),
            );
        }
        self.lecturer_page_frame("Create", "plus", content, Some(footer), viewport_w)
    }

    pub(super) fn attachment_drop_zone(&self, key: &str) -> El {
        let p = palette();
        row()
            .key(key)
            .role("button")
            .label("Add attachments")
            .w_full()
            .items_center()
            .gap(12.0)
            .padding(14.0)
            .radius(r_md())
            .cursor(rune::Cursor::Pointer)
            .fill(tint(
                p.accent,
                if self.lecturer.attachment_hover {
                    0x20
                } else {
                    0x08
                },
            ))
            .border(
                1.0,
                tint(
                    p.accent,
                    if self.lecturer.attachment_hover {
                        0x88
                    } else {
                        0x30
                    },
                ),
            )
            .child(icon("paperclip", 22.0, rgb(p.accent)))
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text("Add files")
                            .font(font_ui(14.0, 500.0))
                            .color(rgb(p.foreground)),
                    )
                    .child(caption("Drop here or Ctrl+V")),
            )
            .on_press_tx(|s: &mut RustZone, tx: &mut rune::Tx| s.choose_lecturer_attachments(tx))
    }

    fn composer_resource_panel(&self) -> El {
        let p = palette();
        let mut panel = col()
            .key("lecturer/resources")
            .w_full()
            .gap(8.0)
            .child(self.attachment_drop_zone("lecturer/resource-drop"));
        for (index, path) in self.lecturer.resources.iter().enumerate() {
            panel = panel.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(8.0)
                    .child(icon("file", 15.0, rgb(p.muted)))
                    .child(
                        caption(path.file_name().unwrap_or_default().to_string_lossy())
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(
                        icon_button(
                            format!("lecturer/resource-remove/{index}"),
                            "close",
                            "Remove attachment",
                        )
                        .on_press(move |s: &mut RustZone| {
                            if !s.lecturer.publishing && index < s.lecturer.resources.len() {
                                s.lecturer.resources.remove(index);
                            }
                        }),
                    ),
            );
        }
        panel
    }

    pub(super) fn lecturer_page_frame(
        &self,
        title: &str,
        name: &str,
        content: El,
        footer: Option<El>,
        viewport_w: f32,
    ) -> El {
        let p = palette();
        let in_content = self.course_tab == crate::CourseTab::Content;
        let composing = in_content
            && self.lecturer.content_mode == crate::lecturer::ContentMode::Create
            && self.lecturer.receipt.is_none();
        let label = if composing {
            format!("New {}", self.lecturer.kind.label().to_lowercase())
        } else {
            title.to_owned()
        };
        let mut heading = row()
            .key("lecturer/heading")
            .w_full()
            .items_center()
            .gap(10.0);
        if in_content {
            heading = heading.child(
                icon_button("content/editor/back", "back", "Back to content")
                    .on_press(|s: &mut RustZone| s.return_to_content()),
            );
            if viewport_w >= 720.0 {
                heading =
                    heading
                        .child(caption("Content"))
                        .child(icon("chevron", 12.0, rgb(p.muted)));
            }
        } else {
            heading = heading.child(icon(name, 20.0, rgb(p.accent)));
        }
        heading = heading.child(
            text(label)
                .font(font_ui(20.0, 600.0))
                .color(rgb(p.foreground))
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
        if composing {
            heading = heading.child(
                icon_button("lecturer/drafts-toggle", "folder", "Saved drafts")
                    .on_press(|s: &mut RustZone| s.lecturer.show_drafts = !s.lecturer.show_drafts),
            );
        }
        #[cfg(debug_assertions)]
        let heading = if self.lecturer_ui {
            heading.child(crate::ui::pill("UI preview", p.muted))
        } else {
            heading
        };
        let heading = if self.course_tab == crate::CourseTab::Teaching(ManageTab::Marking) {
            if self.lecturer.manage.selected_entry.is_some() {
                self.marking_student_toolbar(viewport_w)
            } else {
                self.marking_list_toolbar(viewport_w)
            }
        } else {
            heading
        };
        let mut page = col()
            .key(format!("lecturer/page/{:?}", self.lecturer.manage.tab))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .px(if viewport_w < 720.0 { 14.0 } else { 28.0 })
            .pt(20.0)
            .pb(if viewport_w < 660.0 { 140.0 } else { 88.0 })
            .child(col().w_full().pb(16.0).child(heading))
            .child(
                col()
                    .key("scroll/lecturer")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(scroll_spec())
                    .child(content),
            );
        if let Some(footer) = footer {
            page = page.child(
                col()
                    .key("lecturer/footer")
                    .w_full()
                    .pt(14.0)
                    .mt(12.0)
                    .border_sides([1.0, 0.0, 0.0, 0.0], divider_color())
                    .child(footer),
            );
        }
        page
    }
}

fn module_choices(modules: &[crate::api::Module], selected: Option<u64>) -> El {
    let mut choices = col().key("lecturer/module-options").w_full().gap(4.0);
    for module in modules {
        let id = module.module_id;
        choices = choices
            .child(
                button_icon(
                    format!("lecturer/module/{id}"),
                    if selected == Some(id) {
                        "check"
                    } else {
                        "folder"
                    },
                    &module.title,
                )
                .on_press(move |s: &mut RustZone| {
                    s.lecturer.module_id = Some(id);
                    s.lecturer.show_modules = false;
                }),
            )
            .child(module_choices(&module.modules, selected));
    }
    choices
}
