use super::lecturer::input_field;
use crate::{
    RustZone,
    author_quiz::{QuestionEditor, QuestionGroup, QuestionType, QuizPane},
    theme::palette,
    ui::{
        button_icon, button_icon_accent, caption, divider_color, font_ui, icon, icon_button, r_md,
        rgb, tint,
    },
};
use rune::{Cursor, El, TextEdit, col, el, row, text, text_input};

#[derive(Clone, Copy)]
enum Scope {
    Question,
    Settings,
    Preview,
}
fn field(
    app: &RustZone,
    scope: Scope,
    key: impl Into<String>,
    label: &str,
    placeholder: &str,
    lines: usize,
) -> El {
    let p = palette();
    let key = key.into();
    let empty = TextEdit::default();
    let value = match scope {
        Scope::Question => app
            .lecturer
            .quiz
            .editor
            .as_ref()
            .and_then(|e| e.fields.get(&key)),
        Scope::Settings => app.lecturer.quiz.fields.get(&key),
        Scope::Preview => app.lecturer.quiz.preview_fields.get(&key),
    }
    .unwrap_or(&empty);
    let edit_key = key.clone();
    let mut input = text_input(value, font_ui(14.0, 400.0).lh(21.0))
        .key(format!("quiz-builder/field/{key}"))
        .label(if label.is_empty() { placeholder } else { label })
        .w_full()
        .color(rgb(p.foreground))
        .placeholder(placeholder, rgb(p.muted))
        .on_edit(move |s: &mut RustZone| match scope {
            Scope::Question => {
                if let Some(e) = &mut s.lecturer.quiz.editor {
                    e.fields.entry(edit_key.clone()).or_default()
                } else {
                    &mut s.lecturer.quiz.scratch
                }
            }
            Scope::Settings => s.lecturer.quiz.fields.entry(edit_key.clone()).or_default(),
            Scope::Preview => s
                .lecturer
                .quiz
                .preview_fields
                .entry(edit_key.clone())
                .or_default(),
        });
    if lines == 1 {
        input = input.single_line();
    } else {
        input = input.min_h(lines as f32 * 21.0);
    }
    let mut root = col()
        .key(format!("quiz-builder/field-wrap/{key}"))
        .w_full()
        .gap(6.0);
    if !label.is_empty() {
        root = root.child(caption(label));
    }
    root.child(
        el().w_full()
            .padding(10.0)
            .radius(r_md())
            .fill(rgb(p.panel))
            .border(1.0, divider_color())
            .child(input),
    )
}
fn setting_option(key: &'static str, value: &str, label: &str, active: bool) -> El {
    let p = palette();
    let value = value.to_owned();
    row()
        .key(format!("quiz-builder/option/{key}/{value}"))
        .role("button")
        .label(label)
        .w_full()
        .items_center()
        .justify_between()
        .padding(8.0)
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .fill(if active {
            tint(p.accent, 0x20)
        } else {
            rgb(p.panel)
        })
        .hover_fill(rgb(p.raised))
        .child(
            text(label)
                .font(font_ui(13.0, 400.0))
                .color(rgb(p.foreground)),
        )
        .child(if active {
            icon("check", 14.0, rgb(p.accent))
        } else {
            el().size(14.0, 14.0)
        })
        .on_press(move |s: &mut RustZone| {
            s.lecturer
                .quiz
                .fields
                .insert(key.into(), TextEdit::new(&value));
            s.lecturer.quiz.settings_open = None;
        })
}

fn chip(key: impl Into<String>, label: &str, name: &str, active: bool) -> El {
    let p = palette();
    button_icon(key, name, label)
        .fill(if active {
            tint(p.accent, 0x26)
        } else {
            rgb(p.panel)
        })
        .border(
            1.0,
            if active {
                tint(p.accent, 0x88)
            } else {
                divider_color()
            },
        )
}
fn check(key: impl Into<String>, label: &str, checked: bool) -> El {
    let p = palette();
    row()
        .key(key)
        .role("checkbox")
        .items_center()
        .gap(8.0)
        .cursor(Cursor::Pointer)
        .child(
            el().size(19.0, 19.0)
                .radius(4.0)
                .border(
                    1.0,
                    if checked {
                        rgb(p.accent)
                    } else {
                        divider_color()
                    },
                )
                .fill(if checked {
                    tint(p.accent, 0x28)
                } else {
                    rgb(p.panel)
                })
                .center()
                .child(if checked {
                    icon("check", 13.0, rgb(p.accent))
                } else {
                    el()
                }),
        )
        .child(
            text(label)
                .font(font_ui(12.5, 400.0))
                .color(rgb(p.foreground)),
        )
}
fn question_check(app: &RustZone, key: &str, label: &str) -> El {
    let selected = app
        .lecturer
        .quiz
        .editor
        .as_ref()
        .is_some_and(|e| e.checked.contains(key));
    let flag = key.to_owned();
    check(format!("quiz-builder/check/{key}"), label, selected).on_press(move |s: &mut RustZone| {
        if let Some(e) = &mut s.lecturer.quiz.editor
            && !e.checked.remove(&flag)
        {
            e.checked.insert(flag.clone());
        }
    })
}
fn section(label: &str) -> El {
    text(label)
        .font(font_ui(15.0, 600.0))
        .color(rgb(palette().foreground))
}
fn editor_action(group: &str, label: &str) -> El {
    let group = group.to_owned();
    button_icon(format!("quiz-builder/add-row/{group}"), "plus", label).on_press(
        move |s: &mut RustZone| {
            if let Some(e) = &mut s.lecturer.quiz.editor {
                e.add_row(&group);
            }
        },
    )
}

impl RustZone {
    pub fn author_quiz_view(&self, viewport_w: f32) -> El {
        let p = palette();
        let q = &self.lecturer.quiz;
        let mut tabs = row().key("quiz-builder/panes").w_full().gap(6.0).wrap();
        for (pane, label, name) in [
            (QuizPane::Details, "Details", "file_text"),
            (QuizPane::Questions, "Questions", "clipboard-check"),
            (QuizPane::Settings, "Settings", "settings"),
            (QuizPane::Preview, "Preview", "open"),
        ] {
            tabs = tabs.child(
                chip(
                    format!("quiz-builder/pane/{pane:?}"),
                    label,
                    name,
                    q.pane == pane,
                )
                .on_press(move |s: &mut RustZone| {
                    s.lecturer.quiz.pane = pane;
                    s.lecturer.quiz.settings_open = None;
                }),
            );
        }
        let content = match q.pane {
            QuizPane::Details => col()
                .w_full()
                .gap(18.0)
                .child(input_field(
                    "lecturer/title",
                    "Quiz title",
                    &self.lecturer.title,
                    "Untitled quiz",
                    false,
                    |s| &mut s.lecturer.title,
                ))
                .child(input_field(
                    "lecturer/body",
                    "Instructions",
                    &self.lecturer.body,
                    "Optional instructions for students",
                    true,
                    |s| &mut s.lecturer.body,
                ))
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(caption(format!(
                            "{} questions",
                            self.lecturer.questions.len()
                        )))
                        .child(
                            button_icon_accent(
                                "quiz-builder/go-questions",
                                "plus",
                                "Add questions",
                            )
                            .on_press(|s: &mut RustZone| {
                                s.lecturer.quiz.pane = QuizPane::Questions;
                                s.lecturer.quiz.picking = s.lecturer.quiz.editor.is_none();
                            }),
                        ),
                ),
            QuizPane::Settings => self.quiz_settings_panel(),
            QuizPane::Questions => self.quiz_questions_panel(viewport_w),
            QuizPane::Preview => {
                let mut list = col().w_full().gap(20.0);
                if self.lecturer.questions.is_empty() {
                    list = list.child(caption("Save a question to preview the quiz."));
                }
                for (i, question) in self.lecturer.questions.iter().enumerate() {
                    let editor = QuestionEditor::from_question(question, i);
                    list = list.child(
                        col()
                            .key(format!("quiz-builder/preview-saved/{i}"))
                            .w_full()
                            .padding(20.0)
                            .gap(14.0)
                            .radius(r_md())
                            .border(1.0, divider_color())
                            .child(section(&format!("Question {}", i + 1)))
                            .child(self.quiz_question_preview(&editor, &format!("saved/{i}"))),
                    );
                }
                list
            }
        };
        col()
            .key("quiz-builder")
            .w_full()
            .gap(20.0)
            .child(tabs)
            .child(content.key(format!("quiz-builder/body/{:?}", q.pane)))
            .child(el().h(1.0).fill(tint(p.foreground, 0x04)))
    }

    pub(super) fn author_due_controls(&self) -> El {
        let q = &self.lecturer.quiz;
        let date = q.get("due_date");
        let date_label = if date.is_empty() {
            "No due date".to_owned()
        } else {
            date.to_owned()
        };
        let clock = q.due_clock().unwrap_or_else(|_| "Set time".into());
        let time_label = if date.is_empty() {
            "Choose a date first"
        } else if clock.is_empty() {
            "17:00"
        } else {
            &clock
        };
        let date_panel = self.quiz_calendar();
        let time_panel = self.quiz_time_picker();
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .gap(14.0)
                    .wrap()
                    .child(self.quiz_setting_dropdown(
                        "due_date",
                        "Due date",
                        "calendar",
                        &date_label,
                        date_panel,
                        true,
                    ))
                    .child(self.quiz_setting_dropdown(
                        "due_time",
                        "Time (UTC)",
                        "clock",
                        time_label,
                        time_panel,
                        !date.is_empty(),
                    )),
            )
            .gap(12.)
            .child(field(
                self,
                Scope::Settings,
                "start",
                "Available from (UTC)",
                "2026-12-01T09:00:00Z",
                1,
            ))
            .child(field(
                self,
                Scope::Settings,
                "end",
                "Available until (UTC)",
                "2026-12-31T17:00:00Z",
                1,
            ))
            .child(field(
                self,
                Scope::Settings,
                "grade_item",
                "Gradebook item ID",
                "Unlinked",
                1,
            ))
    }

    fn quiz_settings_panel(&self) -> El {
        let q = &self.lecturer.quiz;
        let attempts = q.get("attempts");
        let attempts_label = match attempts {
            "" | "1" => "1 attempt".to_owned(),
            "unlimited" => "Unlimited".to_owned(),
            n => format!("{n} attempts"),
        };
        let limit = q.get("time_limit");
        let limit_label = if limit.is_empty() {
            "No limit".to_owned()
        } else {
            format!("{limit} minutes")
        };
        let mut attempts_panel = col().w_full().gap(3.0);
        for value in (1..=10)
            .map(|n| n.to_string())
            .chain(std::iter::once("unlimited".into()))
        {
            let label = if value == "unlimited" {
                "Unlimited".into()
            } else if value == "1" {
                "1 attempt".into()
            } else {
                format!("{value} attempts")
            };
            let active = attempts == value || (attempts.is_empty() && value == "1");
            attempts_panel =
                attempts_panel.child(setting_option("attempts", &value, &label, active));
        }
        let mut limits = col().w_full().gap(3.0);
        for (value, label) in [
            ("", "No limit"),
            ("15", "15 minutes"),
            ("30", "30 minutes"),
            ("45", "45 minutes"),
            ("60", "1 hour"),
            ("90", "1 hour 30 minutes"),
            ("120", "2 hours"),
        ] {
            limits = limits.child(setting_option("time_limit", value, label, limit == value));
        }
        limits = limits.child(caption("Custom minutes")).child(field(
            self,
            Scope::Settings,
            "time_limit",
            "",
            "Minutes",
            1,
        ));
        col()
            .w_full()
            .gap(24.0)
            .child(section("Availability"))
            .child(self.author_due_controls())
            .child(section("Attempts and timing"))
            .child(
                row()
                    .w_full()
                    .gap(14.0)
                    .wrap()
                    .child(self.quiz_setting_dropdown(
                        "attempts",
                        "Attempts",
                        "clipboard-check",
                        &attempts_label,
                        attempts_panel,
                        true,
                    ))
                    .child(self.quiz_setting_dropdown(
                        "time_limit",
                        "Time limit",
                        "clock",
                        &limit_label,
                        limits,
                        true,
                    )),
            )
            .child(
                check("quiz-builder/shuffle", "Shuffle question order", q.shuffle).on_press(
                    |s: &mut RustZone| s.lecturer.quiz.shuffle = !s.lecturer.quiz.shuffle,
                ),
            )
    }

    fn quiz_setting_dropdown(
        &self,
        key: &'static str,
        label: &str,
        name: &str,
        value: &str,
        panel: El,
        enabled: bool,
    ) -> El {
        let p = palette();
        let open = self.lecturer.quiz.settings_open == Some(key);
        let trigger = row()
            .key(format!("quiz-builder/picker/{key}"))
            .role("button")
            .label(label)
            .w_full()
            .items_center()
            .gap(10.0)
            .padding(12.0)
            .radius(r_md())
            .fill(rgb(p.panel))
            .border(
                1.0,
                if open {
                    tint(p.accent, 0x88)
                } else {
                    divider_color()
                },
            )
            .cursor(if enabled {
                Cursor::Pointer
            } else {
                Cursor::Default
            })
            .child(icon(
                name,
                17.0,
                rgb(if enabled { p.accent } else { p.muted }),
            ))
            .child(
                text(value)
                    .font(font_ui(14.0, 400.0))
                    .color(rgb(if enabled { p.foreground } else { p.muted }))
                    .grow(1.0),
            )
            .child(icon("chevron", 14.0, rgb(p.muted)).icon_rotation(if open {
                -std::f32::consts::FRAC_PI_2
            } else {
                std::f32::consts::FRAC_PI_2
            }))
            .on_press(move |s: &mut RustZone| {
                if enabled {
                    if key == "due_time" && !open {
                        s.lecturer.quiz.open_time_editor();
                    }
                    s.lecturer.quiz.settings_open = if open { None } else { Some(key) };
                }
            });
        let mut root = col()
            .key(format!("quiz-builder/picker-wrap/{key}"))
            .w(260.0)
            .grow(1.0)
            .min_w(230.0)
            .gap(8.0)
            .child(caption(label))
            .child(trigger);
        if open {
            root = root.child(
                el().key(format!("quiz-builder/picker-panel/{key}"))
                    .w_full()
                    .max_w(384.0)
                    .padding(12.0)
                    .radius(r_md())
                    .fill(rgb(p.panel))
                    .border(1.0, divider_color())
                    .child(panel),
            );
        }
        root
    }

    fn quiz_calendar(&self) -> El {
        let p = palette();
        let q = &self.lecturer.quiz;
        let today = crate::api::utc_iso(crate::api::now_unix_secs());
        let source = if q.get("due_date").is_empty() {
            &today
        } else {
            q.get("due_date")
        };
        let (year, month) = q.calendar_month.unwrap_or_else(|| {
            (
                source.get(..4).and_then(|v| v.parse().ok()).unwrap_or(2026),
                source
                    .get(5..7)
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(1)
                    .clamp(1, 12),
            )
        });
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let mut head = row().w_full().items_center().justify_between();
        head = head.child(
            icon_button(
                "quiz-builder/calendar/previous",
                "chevron-left",
                "Previous month",
            )
            .on_press(move |s: &mut RustZone| {
                s.lecturer.quiz.calendar_month = Some(if month == 1 {
                    (year - 1, 12)
                } else {
                    (year, month - 1)
                });
            }),
        );
        head = head.child(
            text(format!("{} {year}", months[(month - 1) as usize]))
                .font(font_ui(14.0, 600.0))
                .color(rgb(p.foreground)),
        );
        head = head.child(
            icon_button("quiz-builder/calendar/next", "chevron", "Next month").on_press(
                move |s: &mut RustZone| {
                    s.lecturer.quiz.calendar_month = Some(if month == 12 {
                        (year + 1, 1)
                    } else {
                        (year, month + 1)
                    });
                },
            ),
        );
        let mut calendar = col().w_full().max_w(360.0).gap(6.0).child(head);
        let mut weekdays = row().w_full().gap(3.0);
        for day in ["M", "T", "W", "T", "F", "S", "S"] {
            weekdays = weekdays.child(
                el().w(0.0)
                    .grow(1.0)
                    .h(28.0)
                    .items_center()
                    .justify_center()
                    .child(caption(day)),
            );
        }
        calendar = calendar.child(weekdays);
        for week in crate::author_quiz::calendar_days(year, month).chunks(7) {
            let mut days = row().w_full().gap(3.0);
            for day in week {
                let cell = if let Some(day) = day {
                    let date = format!("{year:04}-{month:02}-{day:02}");
                    let selected = q.get("due_date") == date;
                    let day = *day;
                    el().key(format!("quiz-builder/calendar/{date}"))
                        .role("button")
                        .label(&date)
                        .w(0.0)
                        .grow(1.0)
                        .h(34.0)
                        .items_center()
                        .justify_center()
                        .radius(6.0)
                        .fill(if selected {
                            tint(p.accent, 0x30)
                        } else {
                            rgb(p.panel)
                        })
                        .cursor(Cursor::Pointer)
                        .hover_fill(rgb(p.raised))
                        .child(
                            text(day.to_string())
                                .font(font_ui(13.0, 400.0))
                                .color(rgb(if selected { p.accent } else { p.foreground })),
                        )
                        .on_press(move |s: &mut RustZone| {
                            s.lecturer
                                .quiz
                                .fields
                                .insert("due_date".into(), TextEdit::new(&date));
                            s.lecturer.quiz.settings_open = None;
                        })
                } else {
                    el().w(0.0).grow(1.0).h(34.0)
                };
                days = days.child(cell);
            }
            calendar = calendar.child(days);
        }
        calendar.child(
            row()
                .w_full()
                .justify_between()
                .child(
                    button_icon("quiz-builder/calendar/today", "calendar", "Today").on_press(
                        move |s: &mut RustZone| {
                            s.lecturer
                                .quiz
                                .fields
                                .insert("due_date".into(), TextEdit::new(&today[..10]));
                            s.lecturer.quiz.calendar_month = None;
                            s.lecturer.quiz.settings_open = None;
                        },
                    ),
                )
                .child(
                    button_icon("quiz-builder/calendar/clear", "close", "Clear").on_press(
                        |s: &mut RustZone| {
                            s.lecturer.quiz.fields.remove("due_date");
                            s.lecturer.quiz.fields.remove("due_time");
                            s.lecturer.quiz.fields.remove("due_hour");
                            s.lecturer.quiz.fields.remove("due_minute");
                            s.lecturer.quiz.settings_open = None;
                        },
                    ),
                ),
        )
    }

    fn quiz_time_picker(&self) -> El {
        let p = palette();
        let q = &self.lecturer.quiz;
        let hour = self.quiz_time_part("due_hour", "Hour", "17");
        let minute = self.quiz_time_part("due_minute", "Minute", "00");
        let mut root = col()
            .w_full()
            .gap(14.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(caption("24-hour time"))
                    .child(caption("UTC")),
            )
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .gap(10.0)
                    .child(hour)
                    .child(text(":").font(font_ui(32.0, 500.0)).color(rgb(p.muted)))
                    .child(minute),
            );
        if let Err(error) = q.due_clock() {
            root = root.child(caption(error.to_string()));
        }
        root.child(
            button_icon("quiz-builder/time/done", "check", "Done")
                .fill(tint(p.accent, 0x26))
                .on_press(|s: &mut RustZone| {
                    if let Ok(value) = s.lecturer.quiz.due_clock() {
                        s.lecturer
                            .quiz
                            .fields
                            .insert("due_time".into(), TextEdit::new(&value));
                        s.lecturer.quiz.fields.remove("due_hour");
                        s.lecturer.quiz.fields.remove("due_minute");
                        s.lecturer.quiz.settings_open = None;
                    }
                }),
        )
    }

    fn quiz_time_part(&self, key: &'static str, label: &str, placeholder: &str) -> El {
        let p = palette();
        let empty = TextEdit::default();
        let value = self.lecturer.quiz.fields.get(key).unwrap_or(&empty);
        el().key(format!(
            "quiz-builder/time/{}",
            if key == "due_hour" { "hour" } else { "minute" }
        ))
        .w(90.0)
        .min_w(0.0)
        .padding(12.0)
        .radius(14.0)
        .fill(rgb(p.raised))
        .child(
            text_input(value, font_ui(32.0, 500.0).lh(40.0))
                .key(format!("quiz-builder/field/{key}"))
                .label(label)
                .single_line()
                .w_full()
                .color(rgb(p.foreground))
                .placeholder(placeholder, rgb(p.muted))
                .on_edit(move |s: &mut RustZone| {
                    s.lecturer.quiz.fields.entry(key.into()).or_default()
                }),
        )
    }

    fn quiz_questions_panel(&self, viewport_w: f32) -> El {
        let p = palette();
        let q = &self.lecturer.quiz;
        let mut list = col()
            .key("quiz-builder/question-list")
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(section(&format!("{}", self.lecturer.questions.len())))
                    .child(
                        icon_button("quiz-builder/add", "plus", "Add question").on_press(
                            |s: &mut RustZone| {
                                if s.commit_quiz_question().is_ok() {
                                    s.lecturer.quiz.picking = true;
                                }
                            },
                        ),
                    ),
            );
        for (i, question) in self.lecturer.questions.iter().enumerate() {
            let active = q.editor.as_ref().is_some_and(|e| e.editing == Some(i));
            list = list.child(
                col()
                    .key(format!("quiz-builder/question-card/{i}"))
                    .w_full()
                    .padding(10.0)
                    .gap(7.0)
                    .radius(r_md())
                    .fill(if active {
                        tint(p.accent, 0x18)
                    } else {
                        rgb(p.panel)
                    })
                    .border(
                        1.0,
                        if active {
                            tint(p.accent, 0x66)
                        } else {
                            divider_color()
                        },
                    )
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(icon(question.kind.icon(), 14.0, rgb(p.muted)))
                            .child(caption(format!("{}", i + 1)))
                            .child(
                                caption(question.kind.label())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .truncate(),
                            ),
                    )
                    .child(
                        text(&question.text)
                            .max_h(44.0)
                            .font(font_ui(13.0, 500.0))
                            .color(rgb(p.foreground))
                            .wrap()
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut RustZone| s.edit_quiz_question(i)),
                    )
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(4.0)
                            .child(caption(format!("{} pts", question.points)).grow(1.0))
                            .child(
                                icon_button(format!("quiz-builder/edit/{i}"), "open", "Edit")
                                    .on_press(move |s: &mut RustZone| s.edit_quiz_question(i)),
                            )
                            .child(
                                icon_button(format!("quiz-builder/up/{i}"), "arrow", "Move up")
                                    .on_press(move |s: &mut RustZone| s.move_quiz_question(i, -1)),
                            )
                            .child(
                                icon_button(
                                    format!("quiz-builder/down/{i}"),
                                    "download",
                                    "Move down",
                                )
                                .on_press(move |s: &mut RustZone| s.move_quiz_question(i, 1)),
                            )
                            .child(
                                icon_button(format!("quiz-builder/delete/{i}"), "trash", "Delete")
                                    .on_press(move |s: &mut RustZone| s.delete_quiz_question(i)),
                            ),
                    ),
            );
        }
        if self.lecturer.questions.is_empty() {
            list = list.child(col().w_full().py(24.0).center().child(icon(
                "clipboard-check",
                32.0,
                tint(p.muted, 0x66),
            )));
        }
        let editor = if q.picking || q.editor.is_none() {
            self.quiz_question_type_picker(viewport_w)
        } else {
            self.quiz_question_editor()
        };
        if viewport_w < 900.0 {
            col().w_full().gap(20.0).child(list).child(editor)
        } else {
            row()
                .w_full()
                .items_start()
                .gap(24.0)
                .child(list.w(250.0).shrink_by(0.0))
                .child(editor.w(0.0).grow(1.0).min_w(0.0))
        }
    }

    fn quiz_question_type_picker(&self, viewport_w: f32) -> El {
        let p = palette();
        let selected = self.lecturer.quiz.group;
        let mut groups = row().key("quiz-builder/groups").w_full().gap(6.0).wrap();
        for group in QuestionGroup::ALL {
            groups = groups.child(
                chip(
                    format!("quiz-builder/group/{group:?}"),
                    group.label(),
                    group.icon(),
                    group == selected,
                )
                .on_press(move |s: &mut RustZone| s.lecturer.quiz.group = group),
            );
        }
        let kinds: Vec<_> = QuestionType::ALL
            .into_iter()
            .filter(|k| k.group() == selected)
            .collect();
        let columns = if viewport_w < 650.0 {
            1
        } else if kinds.len() == 4 {
            2
        } else {
            kinds.len()
        };
        let mut root = col()
            .key("quiz-builder/types")
            .w_full()
            .gap(14.0)
            .child(groups);
        for chunk in kinds.chunks(columns) {
            let mut cards = row().w_full().gap(12.0);
            for kind in chunk {
                let kind = *kind;
                cards = cards.child(
                    col()
                        .key(format!("quiz-builder/type/{kind:?}"))
                        .role("button")
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .min_h(118.0)
                        .padding(16.0)
                        .center()
                        .gap(12.0)
                        .radius(r_md())
                        .fill(rgb(p.panel))
                        .border(1.0, divider_color())
                        .hover_fill(tint(p.accent, 0x16))
                        .cursor(Cursor::Pointer)
                        .help(kind.hint())
                        .on_press(move |s: &mut RustZone| s.start_quiz_question(kind))
                        .child(icon(kind.icon(), 30.0, rgb(p.accent)))
                        .child(
                            text(kind.label())
                                .font(font_ui(13.5, 500.0))
                                .color(rgb(p.foreground))
                                .wrap(),
                        ),
                );
            }
            root = root.child(cards);
        }
        let course = self.lecturer.course_id;
        root.child(
            row()
                .w_full()
                .items_center()
                .justify_end()
                .gap(6.0)
                .child(icon_button(
                    "quiz-builder/type-help",
                    "help",
                    "Likert is survey-only. Text and image blocks can be created in LearningZone.",
                ))
                .child(
                    icon_button(
                        "quiz-builder/info-blocks",
                        "external",
                        "Open LearningZone question tools",
                    )
                    .on_press(move |s: &mut RustZone| {
                        s.open_url(&format!(
                            "/d2l/lms/quizzing/admin/quizzes_manage.d2l?ou={course}"
                        ))
                    }),
                ),
        )
    }

    fn quiz_question_editor(&self) -> El {
        let p = palette();
        let q = &self.lecturer.quiz;
        let e = q.editor.as_ref().unwrap();
        let mut root = col()
            .key(format!(
                "quiz-builder/editor/{:?}/{:?}/{}/{}",
                e.kind, e.editing, q.preview, q.show_options
            ))
            .w_full()
            .gap(16.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(8.0)
                    .child(icon(e.kind.icon(), 20.0, rgb(p.accent)))
                    .child(section(e.kind.label()).grow(1.0))
                    .child(
                        chip(
                            "quiz-builder/preview-toggle",
                            if q.preview { "Edit" } else { "Preview" },
                            if q.preview { "file_text" } else { "open" },
                            q.preview,
                        )
                        .on_press(|s: &mut RustZone| {
                            s.lecturer.quiz.preview = !s.lecturer.quiz.preview
                        }),
                    ),
            );
        if q.preview {
            root = root.child(self.quiz_question_preview(e, "current"));
        } else {
            root = root.child(
                row()
                    .w_full()
                    .gap(14.0)
                    .items_start()
                    .child(
                        field(
                            self,
                            Scope::Question,
                            "text",
                            "Question",
                            "Write the question…",
                            3,
                        )
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(field(self, Scope::Question, "points", "Points", "1", 1).w(90.0)),
            );
            root = root.child(match e.kind {
                QuestionType::MultipleChoice | QuestionType::MultiSelect => {
                    self.quiz_choice_editor(e)
                }
                QuestionType::TrueFalse => self.quiz_true_false_editor(e),
                QuestionType::ShortAnswer | QuestionType::FillBlanks => self.quiz_blank_editor(e),
                QuestionType::MultiShortAnswer => self.quiz_multi_short_editor(e),
                QuestionType::Matching => self.quiz_matching_editor(e),
                QuestionType::Ordering => self.quiz_order_editor(e),
                QuestionType::WrittenResponse => self.quiz_written_editor(),
                QuestionType::Arithmetic | QuestionType::SignificantFigures => {
                    self.quiz_numeric_editor(e)
                }
            });
            root = root.child(
                row()
                    .w_full()
                    .gap(10.0)
                    .items_center()
                    .child(
                        button_icon("quiz-builder/options", "settings", "Options").on_press(
                            |s: &mut RustZone| {
                                s.lecturer.quiz.show_options = !s.lecturer.quiz.show_options
                            },
                        ),
                    )
                    .child(caption(if q.show_options {
                        "Hint, feedback and scoring"
                    } else {
                        ""
                    })),
            );
            if q.show_options {
                root = root
                    .child(
                        row()
                            .gap(18.0)
                            .wrap()
                            .child(question_check(self, "bonus", "Bonus question"))
                            .child(question_check(self, "mandatory", "Mandatory")),
                    )
                    .child(field(self, Scope::Question, "hint", "Hint", "Optional", 2))
                    .child(field(
                        self,
                        Scope::Question,
                        "feedback",
                        "General feedback",
                        "Optional",
                        2,
                    ));
            }
        }
        root.child(
            row()
                .w_full()
                .pt(8.0)
                .gap(8.0)
                .justify_end()
                .child(
                    button_icon("quiz-builder/cancel", "close", "Cancel").on_press(
                        |s: &mut RustZone| {
                            s.lecturer.quiz.editor = None;
                            s.lecturer.error = None;
                        },
                    ),
                )
                .child(
                    button_icon_accent("quiz-builder/save-question", "check", "Save question")
                        .on_press(|s: &mut RustZone| {
                            let _ = s.commit_quiz_question();
                        }),
                ),
        )
    }

    fn quiz_choice_editor(&self, e: &QuestionEditor) -> El {
        let p = palette();
        let mut root = col().w_full().gap(10.0).child(section("Answers"));
        for id in e.ids("answers") {
            let id = *id;
            let chosen = e.checked.contains(&format!("correct/{id}"));
            let mut answer = col()
                .key(format!("quiz-builder/answer/{id}"))
                .w_full()
                .gap(7.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .child(
                            check(format!("quiz-builder/correct/{id}"), "", chosen)
                                .help("Correct answer")
                                .on_press(move |s: &mut RustZone| {
                                    if let Some(e) = &mut s.lecturer.quiz.editor {
                                        let key = format!("correct/{id}");
                                        if e.kind == QuestionType::MultipleChoice {
                                            e.checked.retain(|k| !k.starts_with("correct/"));
                                            e.checked.insert(key);
                                        } else if !e.checked.remove(&key) {
                                            e.checked.insert(key);
                                        }
                                    }
                                }),
                        )
                        .child(
                            field(
                                self,
                                Scope::Question,
                                format!("row/{id}/text"),
                                "",
                                "Answer",
                                1,
                            )
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0),
                        )
                        .child(
                            icon_button(
                                format!("quiz-builder/remove/answers/{id}"),
                                "trash",
                                "Remove answer",
                            )
                            .on_press(move |s: &mut RustZone| {
                                if let Some(e) = &mut s.lecturer.quiz.editor {
                                    e.remove_row("answers", id);
                                }
                            }),
                        ),
                );
            if self.lecturer.quiz.show_options {
                answer = answer.child(field(
                    self,
                    Scope::Question,
                    format!("row/{id}/feedback"),
                    "Answer feedback",
                    "Optional",
                    2,
                ));
            }
            root = root.child(answer);
        }
        root = root
            .child(editor_action("answers", "Add answer"))
            .child(question_check(self, "shuffle", "Shuffle answers"));
        if e.kind == QuestionType::MultiSelect {
            root = root.child(self.quiz_grading_rule(
                e,
                &[
                    "All or nothing",
                    "Right minus wrong",
                    "Correct answers",
                    "Limit selections",
                ],
            ));
        }
        root.child(
            caption(if e.kind == QuestionType::MultipleChoice {
                "Select one correct answer."
            } else {
                "Select all correct answers."
            })
            .color(rgb(p.muted)),
        )
    }
    fn quiz_true_false_editor(&self, e: &QuestionEditor) -> El {
        let mut root = row().w_full().gap(12.0);
        for truth in [true, false] {
            root = root.child(
                chip(
                    format!("quiz-builder/truth/{truth}"),
                    if truth { "True" } else { "False" },
                    "check",
                    e.checked.contains("true") == truth,
                )
                .on_press(move |s: &mut RustZone| {
                    if let Some(e) = &mut s.lecturer.quiz.editor {
                        if truth {
                            e.checked.insert("true".into());
                        } else {
                            e.checked.remove("true");
                        }
                    }
                }),
            );
        }
        let mut out = col().gap(12.0).child(caption("Correct answer")).child(root);
        if self.lecturer.quiz.show_options {
            out = out
                .child(field(
                    self,
                    Scope::Question,
                    "true_feedback",
                    "Feedback for True",
                    "Optional",
                    2,
                ))
                .child(field(
                    self,
                    Scope::Question,
                    "false_feedback",
                    "Feedback for False",
                    "Optional",
                    2,
                ));
        }
        out
    }
    fn quiz_evaluation(&self) -> El {
        let e = self.lecturer.quiz.editor.as_ref().unwrap();
        let mut root = row().gap(6.0).wrap();
        for (n, label) in ["Ignore case", "Match case", "Regular expression"]
            .iter()
            .enumerate()
        {
            let value = n.to_string();
            let active = e.get("evaluation") == value;
            root = root.child(
                chip(
                    format!("quiz-builder/evaluation/{n}"),
                    label,
                    "check",
                    active,
                )
                .on_press(move |s: &mut RustZone| {
                    if let Some(e) = &mut s.lecturer.quiz.editor {
                        e.set("evaluation", &value);
                    }
                }),
            );
        }
        root
    }
    fn quiz_grading_rule(&self, e: &QuestionEditor, labels: &[&str]) -> El {
        let mut root = row().gap(6.0).wrap();
        for (n, label) in labels.iter().enumerate() {
            let value = n.to_string();
            root = root.child(
                chip(
                    format!("quiz-builder/grading/{n}"),
                    label,
                    "award",
                    e.get("grading") == value,
                )
                .on_press(move |s: &mut RustZone| {
                    if let Some(e) = &mut s.lecturer.quiz.editor {
                        e.set("grading", &value);
                    }
                }),
            );
        }
        col().gap(7.0).child(caption("Grading")).child(root)
    }
    fn quiz_accepted_rows(&self, e: &QuestionEditor, group: &str, credit: bool) -> El {
        let mut root = col().w_full().gap(8.0);
        for id in e.ids(group) {
            let id = *id;
            let group = group.to_owned();
            let mut line = row().w_full().items_center().gap(8.0).child(
                field(
                    self,
                    Scope::Question,
                    format!("row/{id}/text"),
                    "",
                    "Accepted answer",
                    1,
                )
                .w(0.0)
                .grow(1.0)
                .min_w(0.0),
            );
            if credit {
                line = line.child(
                    field(
                        self,
                        Scope::Question,
                        format!("row/{id}/weight"),
                        "Credit %",
                        "100",
                        1,
                    )
                    .w(90.0),
                );
            }
            root = root.child(
                line.child(
                    icon_button(
                        format!("quiz-builder/remove/{group}/{id}"),
                        "trash",
                        "Remove answer",
                    )
                    .on_press(move |s: &mut RustZone| {
                        if let Some(e) = &mut s.lecturer.quiz.editor {
                            e.remove_row(&group, id);
                        }
                    }),
                ),
            );
        }
        root.child(editor_action(group, "Add accepted answer"))
    }
    fn quiz_blank_editor(&self, e: &QuestionEditor) -> El {
        let fill = e.kind == QuestionType::FillBlanks;
        let mut root = col().w_full().gap(16.0);
        if fill {
            root = root.child(
                button_icon("quiz-builder/insert-blank", "plus", "Insert blank").on_press(
                    |s: &mut RustZone| {
                        if let Some(e) = &mut s.lecturer.quiz.editor {
                            e.add_blank();
                        }
                    },
                ),
            );
        }
        root = root.child(self.quiz_evaluation());
        for (i, id) in e.ids("blanks").iter().enumerate() {
            let id = *id;
            root = root.child(
                col()
                    .key(format!("quiz-builder/blank/{id}"))
                    .w_full()
                    .padding(14.0)
                    .gap(10.0)
                    .radius(r_md())
                    .border(1.0, divider_color())
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(section(&format!(
                                "{} {}",
                                if fill { "Blank" } else { "Response box" },
                                i + 1
                            )))
                            .child(
                                icon_button(
                                    format!("quiz-builder/remove-blank/{id}"),
                                    "trash",
                                    "Remove blank",
                                )
                                .on_press(
                                    move |s: &mut RustZone| {
                                        if let Some(e) = &mut s.lecturer.quiz.editor {
                                            e.remove_blank(id);
                                        }
                                    },
                                ),
                            ),
                    )
                    .child(self.quiz_accepted_rows(e, &format!("accepted/{id}"), fill)),
            );
        }
        if !fill {
            root = root
                .child(
                    button_icon("quiz-builder/add-blank", "plus", "Add response box").on_press(
                        |s: &mut RustZone| {
                            if let Some(e) = &mut s.lecturer.quiz.editor {
                                e.add_blank();
                            }
                        },
                    ),
                )
                .child(self.quiz_grading_rule(e, &["Equal credit", "All or nothing"]));
        }
        root
    }
    fn quiz_multi_short_editor(&self, e: &QuestionEditor) -> El {
        col()
            .w_full()
            .gap(14.0)
            .child(field(self, Scope::Question, "boxes", "Response boxes", "2", 1).max_w(160.0))
            .child(self.quiz_evaluation())
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(section("Accepted answers"))
                    .child(
                        button_icon("quiz-builder/equal-credit", "sort", "Equal credit").on_press(
                            |s: &mut RustZone| {
                                if let Some(e) = &mut s.lecturer.quiz.editor {
                                    let boxes = e
                                        .get("boxes")
                                        .trim()
                                        .parse::<usize>()
                                        .unwrap_or(2)
                                        .clamp(1, 50);
                                    for id in e.ids("accepted").to_vec() {
                                        e.set(
                                            format!("row/{id}/weight"),
                                            (100.0 / boxes as f64).to_string(),
                                        );
                                    }
                                }
                            },
                        ),
                    ),
            )
            .child(self.quiz_accepted_rows(e, "accepted", true))
    }
    fn quiz_matching_editor(&self, e: &QuestionEditor) -> El {
        let mut root = col().w_full().gap(10.0).child(section("Matching pairs"));
        for id in e.ids("pairs") {
            let id = *id;
            root = root.child(
                row()
                    .key(format!("quiz-builder/pair/{id}"))
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(
                        field(
                            self,
                            Scope::Question,
                            format!("row/{id}/prompt"),
                            "Prompt",
                            "Prompt",
                            1,
                        )
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        el().key(format!("quiz-builder/pair-link/{id}"))
                            .pt(22.0)
                            .child(
                                el().size(28.0, 28.0)
                                    .radius(14.0)
                                    .fill(tint(palette().accent, 0x12))
                                    .items_center()
                                    .justify_center()
                                    .child(icon("link", 14.0, tint(palette().accent, 0xAA))),
                            ),
                    )
                    .child(
                        field(
                            self,
                            Scope::Question,
                            format!("row/{id}/answer"),
                            "Match",
                            "Correct match",
                            1,
                        )
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        icon_button(
                            format!("quiz-builder/remove/pairs/{id}"),
                            "trash",
                            "Remove pair",
                        )
                        .on_press(move |s: &mut RustZone| {
                            if let Some(e) = &mut s.lecturer.quiz.editor {
                                e.remove_row("pairs", id);
                            }
                        }),
                    ),
            );
        }
        root.child(editor_action("pairs", "Add pair")).child(
            self.quiz_grading_rule(e, &["Equal credit", "All or nothing", "Right minus wrong"]),
        )
    }
    fn quiz_order_editor(&self, e: &QuestionEditor) -> El {
        let mut root = col().w_full().gap(10.0).child(section("Correct order"));
        for (index, id) in e.ids("items").iter().enumerate() {
            let id = *id;
            root = root.child(
                row()
                    .key(format!("quiz-builder/order/{id}"))
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(caption(format!("{}", index + 1)))
                    .child(
                        field(
                            self,
                            Scope::Question,
                            format!("row/{id}/text"),
                            "",
                            "Item",
                            1,
                        )
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        icon_button(format!("quiz-builder/order-up/{id}"), "arrow", "Move up")
                            .on_press(move |s: &mut RustZone| {
                                if let Some(e) = &mut s.lecturer.quiz.editor
                                    && let Some(items) = e.groups.get_mut("items")
                                    && index > 0
                                {
                                    items.swap(index, index - 1);
                                }
                            }),
                    )
                    .child(
                        icon_button(
                            format!("quiz-builder/order-down/{id}"),
                            "download",
                            "Move down",
                        )
                        .on_press(move |s: &mut RustZone| {
                            if let Some(e) = &mut s.lecturer.quiz.editor
                                && let Some(items) = e.groups.get_mut("items")
                                && index + 1 < items.len()
                            {
                                items.swap(index, index + 1);
                            }
                        }),
                    )
                    .child(
                        icon_button(
                            format!("quiz-builder/remove/items/{id}"),
                            "trash",
                            "Remove item",
                        )
                        .on_press(move |s: &mut RustZone| {
                            if let Some(e) = &mut s.lecturer.quiz.editor {
                                e.remove_row("items", id);
                            }
                        }),
                    ),
            );
        }
        root.child(editor_action("items", "Add item")).child(
            self.quiz_grading_rule(e, &["Equal credit", "All or nothing", "Right minus wrong"]),
        )
    }
    fn quiz_written_editor(&self) -> El {
        col()
            .w_full()
            .gap(14.0)
            .child(caption("Written responses require manual grading."))
            .child(field(
                self,
                Scope::Question,
                "answer_key",
                "Answer key",
                "Visible only to lecturers",
                4,
            ))
            .child(field(
                self,
                Scope::Question,
                "initial",
                "Starting text",
                "Optional text for students",
                2,
            ))
            .child(question_check(
                self,
                "student_editor",
                "Enable rich text answers",
            ))
            .child(question_check(self, "attachments", "Allow attachments"))
    }
    fn quiz_numeric_editor(&self, e: &QuestionEditor) -> El {
        let sig = e.kind == QuestionType::SignificantFigures;
        let mut root = col()
            .w_full()
            .gap(16.0)
            .child(field(
                self,
                Scope::Question,
                "formula",
                "Answer formula",
                "e.g. {a} + {b}",
                1,
            ))
            .child(section("Variables"));
        for id in e.ids("variables") {
            let id = *id;
            let mut line = row().w_full().gap(8.0).wrap().items_center();
            for (key, label, width) in [
                ("name", "Name", 110.0),
                ("min", "Minimum", 100.0),
                ("max", "Maximum", 100.0),
                ("step", "Step", 80.0),
            ] {
                line = line.child(
                    field(
                        self,
                        Scope::Question,
                        format!("row/{id}/{key}"),
                        label,
                        "",
                        1,
                    )
                    .w(width),
                );
            }
            if !sig {
                line = line.child(
                    field(
                        self,
                        Scope::Question,
                        format!("row/{id}/decimals"),
                        "Decimals",
                        "0",
                        1,
                    )
                    .w(80.0),
                );
            }
            root = root.child(
                col()
                    .key(format!("quiz-builder/variable/{id}"))
                    .w_full()
                    .padding(12.0)
                    .gap(8.0)
                    .radius(r_md())
                    .border(1.0, divider_color())
                    .child(
                        line.child(
                            icon_button(
                                format!("quiz-builder/remove/variables/{id}"),
                                "trash",
                                "Remove variable",
                            )
                            .on_press(move |s: &mut RustZone| {
                                if let Some(e) = &mut s.lecturer.quiz.editor {
                                    e.remove_row("variables", id);
                                }
                            }),
                        ),
                    ),
            );
        }
        root = root
            .child(editor_action("variables", "Add variable"))
            .child(
                row()
                    .w_full()
                    .gap(14.0)
                    .child(
                        field(
                            self,
                            Scope::Question,
                            if sig { "sig_figs" } else { "precision" },
                            if sig {
                                "Significant figures"
                            } else {
                                "Decimal places"
                            },
                            if sig { "3" } else { "2" },
                            1,
                        )
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        field(self, Scope::Question, "tolerance", "Tolerance", "0", 1)
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            );
        let mut tolerance = row().gap(6.0).wrap();
        let labels = if sig {
            vec!["Absolute", "Percent", "Half least significant figure"]
        } else {
            vec!["Absolute", "Percent"]
        };
        for (n, label) in labels.iter().enumerate() {
            let value = n.to_string();
            tolerance = tolerance.child(
                chip(
                    format!("quiz-builder/tolerance/{n}"),
                    label,
                    "check",
                    e.get("tolerance_type") == value,
                )
                .on_press(move |s: &mut RustZone| {
                    if let Some(e) = &mut s.lecturer.quiz.editor {
                        e.set("tolerance_type", &value);
                    }
                }),
            );
        }
        root = root.child(tolerance);
        if sig {
            root = root.child(
                field(
                    self,
                    Scope::Question,
                    "sig_worth",
                    "Significant figures credit (%)",
                    "20",
                    1,
                )
                .max_w(220.0),
            );
        } else {
            root = root.child(question_check(
                self,
                "enforce_precision",
                "Require exact decimal places",
            ));
        }
        root = root
            .child(
                row()
                    .w_full()
                    .gap(14.0)
                    .child(
                        field(
                            self,
                            Scope::Question,
                            "units",
                            "Units",
                            "Optional, e.g. m/s",
                            1,
                        )
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        field(
                            self,
                            Scope::Question,
                            "units_worth",
                            "Units credit (%)",
                            "0",
                            1,
                        )
                        .w(150.0),
                    ),
            )
            .child(question_check(
                self,
                "attachments",
                "Allow working attachments",
            ));
        root
    }

    fn quiz_question_preview(&self, e: &QuestionEditor, prefix: &str) -> El {
        let p = palette();
        let prompt = if e.get("text").is_empty() {
            "Question text"
        } else {
            e.get("text")
        };
        let mut root = col()
            .key(format!("quiz-builder/student-preview/{prefix}"))
            .w_full()
            .padding(20.0)
            .gap(14.0)
            .radius(r_md())
            .fill(rgb(p.panel))
            .border(1.0, divider_color())
            .child(
                text(prompt.replace("[blank]", "________"))
                    .font(font_ui(15.0, 500.0))
                    .color(rgb(p.foreground))
                    .wrap(),
            );
        match e.kind {
            QuestionType::MultipleChoice | QuestionType::MultiSelect => {
                for id in e.ids("answers") {
                    let key = format!("{prefix}/choice/{id}");
                    let active = self.lecturer.quiz.preview_checked.contains(&key);
                    let kind = e.kind;
                    root = root.child(
                        check(
                            format!("quiz-builder/preview/{key}"),
                            if e.get(&format!("row/{id}/text")).is_empty() {
                                "Answer"
                            } else {
                                e.get(&format!("row/{id}/text"))
                            },
                            active,
                        )
                        .on_press(move |s: &mut RustZone| {
                            if kind == QuestionType::MultipleChoice {
                                s.lecturer
                                    .quiz
                                    .preview_checked
                                    .retain(|k| !k.starts_with(key.rsplit_once('/').unwrap().0));
                            }
                            if !s.lecturer.quiz.preview_checked.remove(&key) {
                                s.lecturer.quiz.preview_checked.insert(key.clone());
                            }
                        }),
                    );
                }
            }
            QuestionType::TrueFalse => {
                for truth in ["True", "False"] {
                    let key = format!("{prefix}/{truth}");
                    let active = self.lecturer.quiz.preview_checked.contains(&key);
                    root = root.child(
                        check(format!("quiz-builder/preview/{key}"), truth, active).on_press(
                            move |s: &mut RustZone| {
                                let prefix = key.rsplit_once('/').unwrap().0.to_owned();
                                s.lecturer
                                    .quiz
                                    .preview_checked
                                    .retain(|k| !k.starts_with(&prefix));
                                s.lecturer.quiz.preview_checked.insert(key.clone());
                            },
                        ),
                    );
                }
            }
            QuestionType::Matching => {
                for (i, id) in e.ids("pairs").iter().enumerate() {
                    root = root.child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .items_center()
                            .child(
                                caption(e.get(&format!("row/{id}/prompt")))
                                    .w(0.0)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .wrap(),
                            )
                            .child(
                                field(
                                    self,
                                    Scope::Preview,
                                    format!("{prefix}/match/{i}"),
                                    "",
                                    "Choose a match",
                                    1,
                                )
                                .w(0.0)
                                .grow(1.0)
                                .min_w(0.0),
                            ),
                    );
                }
                for id in e.ids("pairs") {
                    root = root.child(caption(e.get(&format!("row/{id}/answer"))));
                }
            }
            QuestionType::Ordering => {
                for (i, id) in e.ids("items").iter().rev().enumerate() {
                    root = root.child(
                        row()
                            .w_full()
                            .gap(10.0)
                            .items_center()
                            .child(caption(e.get(&format!("row/{id}/text"))).grow(1.0).wrap())
                            .child(
                                field(
                                    self,
                                    Scope::Preview,
                                    format!("{prefix}/order/{i}"),
                                    "",
                                    "Position",
                                    1,
                                )
                                .w(90.0),
                            ),
                    );
                }
            }
            QuestionType::FillBlanks | QuestionType::ShortAnswer => {
                for (i, _) in e.ids("blanks").iter().enumerate() {
                    root = root.child(field(
                        self,
                        Scope::Preview,
                        format!("{prefix}/blank/{i}"),
                        &format!("Answer {}", i + 1),
                        "Your answer",
                        1,
                    ));
                }
            }
            QuestionType::MultiShortAnswer => {
                for i in 0..e.get("boxes").parse::<usize>().unwrap_or(2).clamp(1, 50) {
                    root = root.child(field(
                        self,
                        Scope::Preview,
                        format!("{prefix}/answer/{i}"),
                        "",
                        "Your answer",
                        1,
                    ));
                }
            }
            QuestionType::WrittenResponse => {
                root = root.child(field(
                    self,
                    Scope::Preview,
                    format!("{prefix}/written"),
                    "Response",
                    if e.get("initial").is_empty() {
                        "Write your answer…"
                    } else {
                        e.get("initial")
                    },
                    5,
                ));
            }
            QuestionType::Arithmetic | QuestionType::SignificantFigures => {
                root = root.child(field(
                    self,
                    Scope::Preview,
                    format!("{prefix}/number"),
                    "Answer",
                    "Numerical answer",
                    1,
                ));
                if !e.get("units").is_empty() {
                    root = root.child(field(
                        self,
                        Scope::Preview,
                        format!("{prefix}/units"),
                        "Units",
                        "Units",
                        1,
                    ));
                }
            }
        }
        root
    }
}
