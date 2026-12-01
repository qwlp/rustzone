#[allow(unused_imports)]
use crate::{
    CourseTab, PaletteItem, RustZone, View,
    api::{Course, Module, format_iso_short},
    cache::{CourseViewMode, ResourceViewMode},
    scroll,
    theme::palette,
    ui::{
        Hint, button, caption, divider_color, divider_subtle, fs, icon, icon_button, icon_control,
        pill, r_lg, r_md, r_pill, r_sm, tint,
    },
};
#[allow(unused_imports)]
use super::{kind_icon_and_color, topic_icon_and_color};
use gpui::{div, img, prelude::*, px, rgb, *};
#[allow(unused_imports)]
use std::{sync::Arc, time::Duration};

impl RustZone {
    pub fn settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let current_size = palette().font_size;
        let is_auto_size = self.state.ui_font_size.is_none();
        let is_auto_theme = self.state.theme_override.is_none();

        let mut theme_rows = div().flex().flex_col().gap_2();
        for (row_ix, chunk) in self.available_themes.chunks(3).enumerate() {
            let mut row = div().flex_shrink_0().flex().gap_2();
            for (col_ix, entry) in chunk.iter().enumerate() {
                let name = entry.name.clone();
                let active = self.state.theme_override.as_deref() == Some(name.as_str());
                row = row.child(
                    div()
                        .id(("theme-opt", row_ix * 3 + col_ix))
                        .flex_1()
                        .min_w_0()
                        .px_3()
                        .py(px(10.))
                        .rounded(r_md())
                        .bg(rgb(if active {
                            palette().raised
                        } else {
                            palette().panel
                        }))
                        .border_1()
                        .border_color(if active {
                            tint(palette().accent, 0xcc)
                        } else {
                            tint(palette().foreground, 0x12)
                        })
                        .hover(|s| s.border_color(tint(palette().accent, 0x99)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(20.))
                                .flex_shrink_0()
                                .rounded(r_sm())
                                .bg(rgb(entry.background))
                                .border_1()
                                .border_color(tint(entry.foreground, 0x33))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .size(px(8.))
                                        .rounded(px(99.))
                                        .bg(rgb(entry.accent)),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(fs(12.))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(if active {
                                    palette().accent
                                } else {
                                    palette().foreground
                                }))
                                .truncate()
                                .child(name.clone()),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_theme_override(Some(name.clone()), cx);
                        })),
                );
            }
            for _ in chunk.len()..3 {
                row = row.child(div().flex_1().min_w_0());
            }
            theme_rows = theme_rows.child(row);
        }

        div()
            .id("settings-backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0., 0., 0., 0.72))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_modal = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("settings-dialog")
                    .occlude()
                    .w(px(680.))
                    .max_h(px(760.))
                    .p_6()
                    .rounded(r_lg())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(divider_color())
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_shrink_0()
                            .pb_3()
                            .border_b_1()
                            .border_color(divider_color())
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        icon("settings")
                                            .size(px(18.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child(
                                        div()
                                            .text_size(fs(16.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Settings"),
                                    ),
                            )
                            .child(
                                icon_button("close-settings", "close", "Close · Esc").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.settings_modal = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    // Typography (UI Font Size + Reader Font)
                    .child(
                        div()
                            .flex_shrink_0()
                            .p_4()
                            .rounded(r_md())
                            .bg(rgb(palette().raised))
                            .border_1()
                            .border_color(divider_color())
                            .flex()
                            .flex_col()
                            .gap_3()
                            // UI Font Size
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(fs(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(crate::ui::label_icon("type", "UI Font Size")),
                                            )
                                            .child(caption(if is_auto_size {
                                                format!("{current_size:.0} px · Automatic")
                                            } else {
                                                format!("{current_size:.0} px · Custom override")
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .rounded(r_md())
                                                    .bg(rgb(palette().panel))
                                                    .border_1()
                                                    .border_color(divider_color())
                                                    .child(
                                                        crate::ui::icon_button(
                                                            "ui-font-dec",
                                                            "minus",
                                                            "Decrease UI font size",
                                                        )
                                                        .size(px(30.))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.adjust_ui_font_size(-1.0, cx);
                                                        })),
                                                    )
                                                    .child(
                                                        div()
                                                            .w(px(46.))
                                                            .flex()
                                                            .justify_center()
                                                            .text_size(fs(12.))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(format!("{current_size:.0}px")),
                                                    )
                                                    .child(
                                                        crate::ui::icon_button(
                                                            "ui-font-inc",
                                                            "plus",
                                                            "Increase UI font size",
                                                        )
                                                        .size(px(30.))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.adjust_ui_font_size(1.0, cx);
                                                        })),
                                                    ),
                                            )
                                            .when(!is_auto_size, |s| {
                                                s.child(
                                                    crate::ui::button_icon(
                                                        "ui-font-reset",
                                                        "refresh",
                                                        "Auto",
                                                    )
                                                    .px_3()
                                                    .py(px(5.))
                                                    .text_color(rgb(palette().accent))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.reset_ui_font_size(cx);
                                                    })),
                                                )
                                            }),
                                    ),
                            )
                            // Reader Font Size & Style
                            .child(
                                div()
                                    .pt_3()
                                    .border_t_1()
                                    .border_color(divider_subtle())
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(fs(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(crate::ui::label_icon("book", "Reader Font")),
                                            )
                                            .child(caption(format!(
                                                "{:.0} px · {}",
                                                self.state.reader_font_size,
                                                if self.state.reader_prose_font {
                                                    "Prose sans-serif"
                                                } else {
                                                    "Omarchy monospace"
                                                }
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .rounded(r_md())
                                                    .bg(rgb(palette().panel))
                                                    .border_1()
                                                    .border_color(divider_color())
                                                    .child(
                                                        crate::ui::icon_button(
                                                            "reader-sz-dec",
                                                            "minus",
                                                            "Decrease reader font size",
                                                        )
                                                        .size(px(30.))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.adjust_reader_zoom(-1.0, cx);
                                                        })),
                                                    )
                                                    .child(
                                                        div()
                                                            .w(px(46.))
                                                            .flex()
                                                            .justify_center()
                                                            .text_size(fs(12.))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(format!(
                                                                "{:.0}px",
                                                                self.state.reader_font_size
                                                            )),
                                                    )
                                                    .child(
                                                        crate::ui::icon_button(
                                                            "reader-sz-inc",
                                                            "plus",
                                                            "Increase reader font size",
                                                        )
                                                        .size(px(30.))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.adjust_reader_zoom(1.0, cx);
                                                        })),
                                                    ),
                                            )
                                            .child(
                                                button(
                                                    "reader-font-style",
                                                    if self.state.reader_prose_font {
                                                        "Prose"
                                                    } else {
                                                        "Mono"
                                                    },
                                                )
                                                .px_3()
                                                .py(px(5.))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.toggle_prose_font(cx);
                                                })),
                                            ),
                                    ),
                            ),
                    )
                    // Theme Override Picker
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_2()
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
                                            .child(crate::ui::label_icon("layers", "Theme")),
                                    )
                                    .child(
                                        div()
                                            .id("theme-auto")
                                            .px_3()
                                            .py(px(5.))
                                            .rounded(r_md())
                                            .border_1()
                                            .border_color(if is_auto_theme {
                                                tint(palette().accent, 0x66)
                                            } else {
                                                divider_color()
                                            })
                                            .bg(if is_auto_theme {
                                                tint(palette().accent, 0x20)
                                            } else {
                                                rgb(palette().raised)
                                            })
                                            .text_size(fs(11.))
                                            .font_weight(if is_auto_theme {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(rgb(if is_auto_theme {
                                                palette().accent
                                            } else {
                                                palette().muted
                                            }))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(tint(palette().accent, 0x24)))
                                            .child("Follow Omarchy (Auto)")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_theme_override(None, cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-themes-scroll")
                                    .track_scroll(&self.settings_scroll)
                                    .h(px(212.))
                                    .p_2()
                                    .rounded(r_md())
                                    .bg(rgb(palette().background))
                                    .border_1()
                                    .border_color(divider_color())
                                    .overflow_y_scroll()
                                    .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                    .child(theme_rows.flex_shrink_0()),
                            ),
                    )
                    // Notifications & Storage / Cache Manager
                    .child(
                        div()
                            .flex_shrink_0()
                            .p_4()
                            .rounded(r_md())
                            .bg(rgb(palette().raised))
                            .border_1()
                            .border_color(divider_color())
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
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
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(fs(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(crate::ui::label_icon("bell", "Desktop Notifications")),
                                            )
                                            .child(caption(
                                                if cfg!(target_os = "macos") {
                                                    "Send macOS notifications on new grades, slides, or posts"
                                                } else {
                                                    "Notify via notify-send on new grades, slides, or posts"
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("toggle-notifications")
                                            .flex_shrink_0()
                                            .px_3()
                                            .py(px(5.))
                                            .rounded(r_md())
                                            .cursor_pointer()
                                            .bg(if self.state.notifications_enabled {
                                                tint(palette().green, 0x24)
                                            } else {
                                                rgb(palette().raised)
                                            })
                                            .text_size(fs(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(if self.state.notifications_enabled {
                                                palette().green
                                            } else {
                                                palette().muted
                                            }))
                                            .child(if self.state.notifications_enabled {
                                                "Enabled"
                                            } else {
                                                "Off"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.notifications_enabled =
                                                    !this.state.notifications_enabled;
                                                this.state.save();
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .pt_3()
                                    .border_t_1()
                                    .border_color(divider_subtle())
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
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(fs(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(crate::ui::label_icon("archive", "Storage & Cache")),
                                            )
                                            .child(caption(format!(
                                                "Previews {} ({}) · Cache {} · Downloads {} ({})",
                                                crate::cache::format_bytes(
                                                    self.cache_stats.previews_bytes
                                                ),
                                                self.cache_stats.previews_count,
                                                crate::cache::format_bytes(
                                                    self.cache_stats.resources_bytes
                                                ),
                                                crate::cache::format_bytes(
                                                    self.cache_stats.downloads_bytes
                                                ),
                                                self.cache_stats.downloads_count,
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .id("clear-preview-cache")
                                            .flex_shrink_0()
                                            .px_3()
                                            .py(px(5.))
                                            .rounded(r_md())
                                            .bg(tint(palette().red, 0x1e))
                                            .hover(|s| s.bg(tint(palette().red, 0x30)))
                                            .cursor_pointer()
                                            .text_size(fs(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(palette().red))
                                            .child(crate::ui::label_icon("trash", "Clear previews"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_preview_cache(cx);
                                            })),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn cookie_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let has_profile = crate::auth::has_saved_profile();
        let keyring_ok = crate::auth::keyring_available();
        let masked_pass: String = "•".repeat(self.cred_password.chars().count());
        let user_active = self.cred_field == Some(crate::CredField::Username);
        let pass_active = self.cred_field == Some(crate::CredField::Password);
        div()
            .id("cookie-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0., 0., 0., 0.65))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.cookie_modal = false;
                this.cred_field = None;
                this.cred_password.clear();
                cx.notify();
            }))
            .child(
                div()
                    .id("cookie-dialog")
                    .w(px(580.))
                    .p_6()
                    .rounded(r_lg())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().accent))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(fs(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Sign in to DMU LearningZone"),
                            )
                            .child(
                                icon_button("close-cookie-modal", "close", "Close · Esc").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.cookie_modal = false;
                                        this.cred_field = None;
                                        this.cred_password.clear();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(fs(13.))
                            .line_height(fs(20.))
                            .text_color(rgb(palette().muted))
                            .child("Save your DMU login in the system keyring so RustZone renews expired LearningZone sessions automatically in the background (only opening a popup if Microsoft asks for MFA)."),
                    )
                    .when(keyring_ok, |s| {
                        s.child(
                            div()
                                .p_4()
                                .rounded(r_md())
                                .bg(rgb(palette().raised))
                                .border_1()
                                .border_color(rgb(palette().border))
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(fs(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child("Auto Sign-In (System Keyring)"),
                                        )
                                        .child(
                                            div()
                                                .text_size(fs(12.))
                                                .text_color(rgb(if self.has_saved_credentials {
                                                    palette().green
                                                } else {
                                                    palette().muted
                                                }))
                                                .child(if self.has_saved_credentials {
                                                    "Saved in keyring"
                                                } else {
                                                    "Not configured"
                                                }),
                                        ),
                                )
                                .when(!self.has_saved_credentials, |s| {
                                    s.child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("cred-user-input")
                                                    .flex_1()
                                                    .px_3()
                                                    .py_2()
                                                    .rounded(r_md())
                                                    .bg(rgb(palette().panel))
                                                    .border_1()
                                                    .border_color(rgb(if user_active {
                                                        palette().accent
                                                    } else {
                                                        palette().border
                                                    }))
                                                    .text_size(fs(13.))
                                                    .text_color(rgb(
                                                        if self.cred_username.is_empty() {
                                                            palette().muted
                                                        } else {
                                                            palette().foreground
                                                        },
                                                    ))
                                                    .cursor_text()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.cred_field =
                                                            Some(crate::CredField::Username);
                                                        cx.notify();
                                                    }))
                                                    .child(if self.cred_username.is_empty() {
                                                        if user_active {
                                                            "DMU username|".to_owned()
                                                        } else {
                                                            "DMU username (e.g. p1234567)".to_owned()
                                                        }
                                                    } else if user_active {
                                                        format!("{}|", self.cred_username)
                                                    } else {
                                                        self.cred_username.clone()
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("cred-pass-input")
                                                    .flex_1()
                                                    .px_3()
                                                    .py_2()
                                                    .rounded(r_md())
                                                    .bg(rgb(palette().panel))
                                                    .border_1()
                                                    .border_color(rgb(if pass_active {
                                                        palette().accent
                                                    } else {
                                                        palette().border
                                                    }))
                                                    .text_size(fs(13.))
                                                    .text_color(rgb(
                                                        if self.cred_password.is_empty() {
                                                            palette().muted
                                                        } else {
                                                            palette().foreground
                                                        },
                                                    ))
                                                    .cursor_text()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.cred_field =
                                                            Some(crate::CredField::Password);
                                                        cx.notify();
                                                    }))
                                                    .child(if self.cred_password.is_empty() {
                                                        if pass_active {
                                                            "Password|".to_owned()
                                                        } else {
                                                            "DMU password".to_owned()
                                                        }
                                                    } else if pass_active {
                                                        format!("{masked_pass}|")
                                                    } else {
                                                        masked_pass
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                crate::ui::button_icon("save-creds-btn", "key", "Save & Auto Sign In")
                                                    .bg(rgb(palette().accent))
                                                    .text_color(rgb(palette().background))
                                                    .border_color(rgb(palette().accent))
                                                    .when(self.auth_in_progress, |s| s.opacity(0.6))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.save_dmu_credentials(cx);
                                                    })),
                                            )
                                            .child(caption("Tab to switch · Enter to save")),
                                    )
                                })
                                .when(self.has_saved_credentials, |s| {
                                    s.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                crate::ui::button_icon(
                                                    "auto-signin-now-btn", "key",
                                                    if self.auth_in_progress {
                                                        "Signing in…"
                                                    } else {
                                                        "Auto Sign In Now"
                                                    },
                                                )
                                                .bg(rgb(palette().accent))
                                                .text_color(rgb(palette().background))
                                                .border_color(rgb(palette().accent))
                                                .when(self.auth_in_progress, |s| s.opacity(0.6))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.start_browser_login(true, cx);
                                                })),
                                            )
                                            .child(
                                                crate::ui::button_icon("clear-creds-btn", "trash", "Forget Saved Login")
                                                    .text_color(rgb(palette().muted))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.clear_dmu_credentials(cx);
                                                    })),
                                            ),
                                    )
                                }),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                crate::ui::button_icon(
                                    "browser-sso-btn", "external",
                                    if self.auth_in_progress {
                                        "Waiting for DMU sign-in…"
                                    } else {
                                        "Sign in with Popup"
                                    },
                                )
                                .when(!self.has_saved_credentials && !keyring_ok, |s| {
                                    s.bg(rgb(palette().accent))
                                        .text_color(rgb(palette().background))
                                        .border_color(rgb(palette().accent))
                                })
                                .when(self.auth_in_progress, |s| s.opacity(0.6))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_browser_login(false, cx);
                                })),
                            )
                            .child(
                                crate::ui::button_icon("paste-cookie-btn", "clipboard", "Paste Cookie").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.paste_cookie_from_clipboard(cx);
                                    }),
                                ),
                            )
                            .when(has_profile && !self.auth_in_progress, |s| {
                                s.child(
                                    crate::ui::button_icon("clear-auth-profile", "trash", "Clear Browser Profile")
                                        .text_color(rgb(palette().muted))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            match crate::auth::clear_saved_profile() {
                                                Ok(()) => {
                                                    this.status =
                                                        "Cleared saved browser sign-in profile"
                                                            .into();
                                                    this.cookie_modal_error = None;
                                                }
                                                Err(e) => {
                                                    this.cookie_modal_error = Some(e.to_string());
                                                }
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(caption(format!(
                        "Session file: {}",
                        self.cookie_file.display()
                    )))
                    .when_some(self.cookie_modal_error.clone(), |s, err| {
                        s.child(
                            div()
                                .p_3()
                                .bg(rgb(palette().raised))
                                .text_size(fs(12.))
                                .text_color(rgb(palette().red))
                                .child(err),
                        )
                    }),
            )
            .with_animation(
                "cookie_modal-enter",
                crate::motion::entrance(),
                |backdrop, t| backdrop.opacity(t),
            )
            .into_any_element()
    }

    pub fn palette_results(&self) -> Vec<PaletteItem> {
        let q = self.palette_query.trim().to_lowercase();
        let mut out = Vec::new();

        // Quick actions
        let actions = [
            ("Go to Courses", "Navigation", crate::PaletteAction::View(View::Courses)),
            (
                "Go to Deadlines & Assessments",
                "Navigation",
                crate::PaletteAction::View(View::Deadlines),
            ),
            (
                "Go to Announcements",
                "Navigation",
                crate::PaletteAction::View(View::Announcements),
            ),
            (
                "Go to All Grades",
                "Navigation",
                crate::PaletteAction::View(View::Grades),
            ),
            (
                "Refresh Session & Live Data",
                "Action",
                crate::PaletteAction::Refresh,
            ),
            (
                "Sign in with DMU (Browser SSO)",
                "Action",
                crate::PaletteAction::BrowserLogin,
            ),
            (
                "Update Session Cookie",
                "Action",
                crate::PaletteAction::CookieModal,
            ),
            (
                "Toggle Reader Prose / Monospace Font",
                "Action",
                crate::PaletteAction::ToggleProseFont,
            ),
        ];
        for (title, subtitle, action) in actions {
            if q.is_empty() || title.to_lowercase().contains(&q) {
                out.push(PaletteItem {
                    title: title.into(),
                    subtitle: subtitle.into(),
                    badge: "CMD".into(),
                    action,
                });
            }
        }

        // Courses
        for course in &self.courses {
            if q.is_empty()
                || course.name.to_lowercase().contains(&q)
                || course.code.to_lowercase().contains(&q)
            {
                out.push(PaletteItem {
                    title: course.title().to_owned(),
                    subtitle: course.label().to_owned(),
                    badge: "COURSE".into(),
                    action: crate::PaletteAction::Course(course.id),
                });
            }
        }

        // Saved Study Notes
        for (cid, tid, text) in crate::cache::list_notes() {
            let preview: String = text.lines().next().unwrap_or("").chars().take(80).collect();
            if q.is_empty() || text.to_lowercase().contains(&q) || "note".contains(&q) {
                let course_name = self
                    .courses
                    .iter()
                    .find(|c| c.id == cid)
                    .map(|c| c.title().to_owned())
                    .unwrap_or_else(|| format!("Course {cid}"));
                out.push(PaletteItem {
                    title: format!("Note: {preview}"),
                    subtitle: course_name,
                    badge: "NOTE".into(),
                    action: crate::PaletteAction::Topic(cid, tid),
                });
            }
        }

        // Cached topics across all courses (only when query is non-empty so list stays fast & relevant)
        if !q.is_empty() {
            fn collect_topics(
                course_id: u64,
                course_title: &str,
                module: &Module,
                q: &str,
                out: &mut Vec<PaletteItem>,
            ) {
                if out.len() >= 60 {
                    return;
                }
                for topic in &module.topics {
                    if topic.title.to_lowercase().contains(q)
                        || module.title.to_lowercase().contains(q)
                    {
                        out.push(PaletteItem {
                            title: topic.title.clone(),
                            subtitle: format!("{course_title} · {}", module.title),
                            badge: topic.kind(),
                            action: crate::PaletteAction::Topic(course_id, topic.topic_id),
                        });
                        if out.len() >= 60 {
                            return;
                        }
                    }
                }
                for child in &module.modules {
                    collect_topics(course_id, course_title, child, q, out);
                }
            }
            for course in &self.courses {
                if let Some(toc) = self.content_cache.get(&course.id) {
                    for module in &toc.modules {
                        collect_topics(course.id, course.title(), module, &q, &mut out);
                    }
                }
            }
        }

        out.truncate(24);
        out
    }

    pub fn palette_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let items = self.palette_results();
        let count = items.len();
        let selected = self.palette_selected.min(count.saturating_sub(1));
        let list_height = if count == 0 {
            64.
        } else {
            (count.min(8) as f32) * 56.
        };
        let list_el: AnyElement = if count == 0 {
            div()
                .h(px(64.))
                .px_4()
                .flex()
                .items_center()
                .child(caption("No matching courses, resources or commands."))
                .into_any_element()
        } else {
            let items = Arc::new(items);
            let ul = uniform_list(
                "palette-list",
                count,
                cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|ix| {
                            let item = items.get(ix)?;
                            let action = item.action.clone();
                            let active = ix == selected;
                            let (ico, color) = match &item.action {
                                crate::PaletteAction::Course(_) => ("cap", palette().accent),
                                crate::PaletteAction::Topic(_, _) => {
                                    kind_icon_and_color(&item.badge)
                                }
                                crate::PaletteAction::View(View::Deadlines) => {
                                    ("calendar", palette().accent)
                                }
                                crate::PaletteAction::View(View::Announcements) => {
                                    ("bell", palette().accent)
                                }
                                crate::PaletteAction::View(View::Grades) => {
                                    ("award", palette().accent)
                                }
                                crate::PaletteAction::View(_) => ("grid", palette().accent),
                                crate::PaletteAction::Refresh => ("refresh", palette().accent),
                                crate::PaletteAction::BrowserLogin
                                | crate::PaletteAction::CookieModal => ("key", palette().accent),
                                crate::PaletteAction::ToggleProseFont => ("book", palette().accent),
                            };
                            Some(
                                div()
                                    .id(("palette-item", ix))
                                    .w_full()
                                    .h(px(56.))
                                    .px_4()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .cursor_pointer()
                                    .bg(rgb(if active {
                                        palette().raised
                                    } else {
                                        palette().panel
                                    }))
                                    .hover(|s| s.bg(rgb(palette().raised)))
                                    .child(icon(ico).size(px(15.)).text_color(rgb(if active {
                                        palette().accent
                                    } else {
                                        color
                                    })))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(fs(13.))
                                                    .text_color(rgb(if active {
                                                        palette().accent
                                                    } else {
                                                        palette().foreground
                                                    }))
                                                    .truncate()
                                                    .child(item.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(fs(11.))
                                                    .text_color(rgb(palette().muted))
                                                    .truncate()
                                                    .child(item.subtitle.clone()),
                                            ),
                                    )
                                    .child(pill(item.badge.clone(), color))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.run_palette_action(action.clone(), cx);
                                    }))
                                    .into_any_element(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .w_full()
            .h_full()
            .track_scroll(self.palette_scroll.clone());

            div()
                .w_full()
                .h(px(list_height))
                .flex()
                .flex_col()
                .child(self.smooth_surface(scroll::Area::Palette, ul, cx))
                .into_any_element()
        };

        div()
            .id("palette-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0., 0., 0., 0.6))
            .flex()
            .items_start()
            .justify_center()
            .pt(px(90.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.palette_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette-dialog")
                    .w(px(620.))
                    .rounded(r_lg())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(rgb(palette().border))
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon("search").size(px(16.)).text_color(rgb(palette().accent)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(fs(14.))
                                    .text_color(rgb(if self.palette_query.is_empty() {
                                        palette().muted
                                    } else {
                                        palette().foreground
                                    }))
                                    .child(if self.palette_query.is_empty() {
                                        "Jump to course, resource, or command…".into()
                                    } else {
                                        format!("{}│", self.palette_query)
                                    }),
                            )
                            .child(caption("Esc")),
                    )
                    .child(list_el),
            )
            .with_animation(
                "palette_modal-enter",
                crate::motion::entrance(),
                |backdrop, t| backdrop.opacity(t),
            )
            .into_any_element()
    }

    pub fn note_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = &self.note_editor else {
            return div().into_any_element();
        };
        let title = editor.title.clone();
        let content = editor.content.clone();
        div()
            .id("note-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.save_and_close_note_editor(cx);
            }))
            .child(
                div()
                    .id("note-dialog")
                    .w(px(560.))
                    .max_w(px(640.))
                    .rounded(r_lg())
                    .bg(rgb(palette().panel))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px_5()
                            .py_4()
                            .border_b_1()
                            .border_color(tint(palette().foreground, 0x10))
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
                                            .size(px(15.))
                                            .text_color(rgb(palette().accent)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(fs(14.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(format!("Study Note — {title}")),
                                    ),
                            )
                            .child(
                                icon_button("close-note", "close", "Save & close · Esc")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_and_close_note_editor(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .p_5()
                            .child(
                                div()
                                    .min_h(px(220.))
                                    .max_h(px(360.))
                                    .p_4()
                                    .rounded(r_md())
                                    .bg(rgb(palette().raised))
                                    .border_1()
                                    .border_color(rgb(palette().accent))
                                    .font_family(palette().font.clone())
                                    .text_size(fs(13.))
                                    .line_height(fs(20.))
                                    .text_color(rgb(if content.is_empty() {
                                        palette().muted
                                    } else {
                                        palette().foreground
                                    }))
                                    .child(if content.is_empty() {
                                        format!(
                                            "Type your Markdown study notes here… ({m}V to paste, {m}S or Esc to save)",
                                            m = crate::platform::MOD_PREFIX
                                        )
                                    } else {
                                        format!("{content}▏")
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .px_5()
                            .py_3()
                            .border_t_1()
                            .border_color(tint(palette().foreground, 0x10))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(caption(if cfg!(target_os = "macos") {
                                "Saved locally under ~/Library/Application Support/rustzone/notes/"
                            } else {
                                "Saved locally under ~/.local/state/rustzone/notes/"
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("note-clear")
                                            .px_3()
                                            .py(px(5.))
                                            .rounded(r_md())
                                            .bg(rgb(palette().raised))
                                            .hover(|s| s.text_color(rgb(palette().red)))
                                            .cursor_pointer()
                                            .text_size(fs(12.))
                                            .text_color(rgb(palette().muted))
                                            .child("Clear")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(ed) = &mut this.note_editor {
                                                    ed.content.clear();
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("note-save")
                                            .px_4()
                                            .py(px(5.))
                                            .rounded(r_md())
                                            .bg(tint(palette().accent, 0x26))
                                            .hover(|s| s.bg(tint(palette().accent, 0x38)))
                                            .cursor_pointer()
                                            .text_size(fs(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(palette().accent))
                                            .child(crate::ui::label_icon(
                                                "save",
                                                if cfg!(target_os = "macos") {
                                                    "Save · ⌘S"
                                                } else {
                                                    "Save · Ctrl+S"
                                                },
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.save_and_close_note_editor(cx);
                                            })),
                                    ),
                            ),
                    ),
            )
            .with_animation(
                "note_modal-enter",
                crate::motion::entrance(),
                |backdrop, t| backdrop.opacity(t),
            )
            .into_any_element()
    }

    pub fn image_lightbox(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (path, alt) = self.lightbox_image.as_ref()?;
        Some(
            div()
                .id("lightbox-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(hsla(0., 0., 0., 0.85))
                .p_8()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.lightbox_image = None;
                    cx.notify();
                }))
                .child(
                    img(Arc::<std::path::Path>::from(path.as_path()))
                        .max_w_full()
                        .max_h(px(720.))
                        .object_fit(ObjectFit::Contain),
                )
                .when(!alt.is_empty(), |s| s.child(caption(alt.clone())))
                .child(caption("Click anywhere or press Esc to close"))
                .into_any_element(),
        )
    }
}
