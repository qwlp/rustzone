//! Animated, minimal 4-step onboarding experience:
//! 0. Welcome (choreographed staggered entrance + levitating R²L squircle with sheen)
//! 1. DMU Browser SSO + Microsoft MFA sign-in (kinetic signal bridge + celebratory check pop)
//! 2. System Keyring credentials (levitating vault keycard + wave dots + sheen)
//! 3. Live theme picker & launch (staggered floating live palette chips)
use crate::{
    RustZone, motion,
    theme::palette,
    ui::{
        contrast_text, divider_color, divider_subtle, font_ui, icon, icon_button, modal_shadow,
        r_lg, r_md, r_pill, rgb, tint,
    },
};
use rune::{
    Beat, Color, Cursor, Easing, El, LoopSpec, Sequence, Transition, col, el, row, text, text_input,
};

// ── Reusable keyframe choreography ───────────────────────────────────────────

const HERO_ENTER: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).scale(0.82).translate(0.0, 14.0),
    Beat::new(0.26)
        .opacity(1.0)
        .scale(1.04)
        .translate(0.0, -2.0)
        .easing(Easing::EASE_OUT),
    Beat::new(0.42)
        .opacity(1.0)
        .scale(1.0)
        .translate(0.0, 0.0)
        .easing(Easing::EASE_IN_OUT),
];

const RISE_ENTER: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).translate(0.0, 10.0),
    Beat::new(0.28)
        .opacity(1.0)
        .translate(0.0, 0.0)
        .easing(Easing::EASE_OUT),
];

const LOGO_ALIVE: &[Beat] = &[
    Beat::new(0.0).scale(1.0).rotate(-0.04),
    Beat::new(1.4)
        .scale(1.06)
        .rotate(0.04)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(2.8)
        .scale(1.0)
        .rotate(-0.04)
        .easing(Easing::EASE_IN_OUT),
];

const CARD_ALIVE: &[Beat] = &[
    Beat::new(0.0).scale(1.0).rotate(-0.016),
    Beat::new(1.5)
        .scale(1.035)
        .rotate(0.016)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(3.0)
        .scale(1.0)
        .rotate(-0.016)
        .easing(Easing::EASE_IN_OUT),
];

const SIGNAL_WAVE: &[Beat] = &[
    Beat::new(0.0).opacity(0.22).scale(0.78),
    Beat::new(0.40)
        .opacity(1.0)
        .scale(1.08)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(0.80)
        .opacity(0.22)
        .scale(0.78)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(1.40).opacity(0.22).scale(0.78),
];

const CHIP_BREATHE: &[Beat] = &[
    Beat::new(0.0).scale(1.0).opacity(0.82),
    Beat::new(0.6)
        .scale(1.10)
        .opacity(1.0)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(1.2)
        .scale(1.0)
        .opacity(0.82)
        .easing(Easing::EASE_IN_OUT),
    Beat::new(2.2).scale(1.0).opacity(0.82),
];

const CHECK_POP: &[Beat] = &[
    Beat::new(0.0).opacity(0.0).scale(0.45).rotate(-0.22),
    Beat::new(0.26)
        .opacity(1.0)
        .scale(1.16)
        .rotate(0.05)
        .easing(Easing::EASE_OUT),
    Beat::new(0.42)
        .opacity(1.0)
        .scale(1.0)
        .rotate(0.0)
        .easing(Easing::EASE_IN_OUT),
];

fn step_transition() -> Transition {
    Transition::opacity().combined(Transition::scale(0.98))
}

fn stagger_rise(key: impl Into<String>, delay: f64, child: El) -> El {
    col()
        .key(key.into())
        .w_full()
        .items_center()
        .looping(LoopSpec::sequence(Sequence::new(RISE_ENTER).delay(delay)))
        .child(child)
}

fn primary_cta(key: &str, label: &str, trailing_icon: Option<&str>) -> El {
    let p = palette();
    let fg = contrast_text(p.accent);
    let mut btn = row()
        .key(key)
        .px(24.0)
        .py(11.0)
        .items_center()
        .justify_center()
        .gap(8.0)
        .radius(r_pill())
        .continuous_corners()
        .fill(rgb(p.accent))
        .hover_fill(tint(p.accent, 0xe8))
        .motion(motion::SNAPPY)
        .cursor(Cursor::Pointer)
        .child(text(label).font(font_ui(13.5, 600.0)).color(fg));
    if let Some(ic) = trailing_icon {
        btn = btn.child(icon(ic, 14.0, fg));
    }
    motion::interactive(btn)
}

fn quiet_link(key: &str, label: &str) -> El {
    let p = palette();
    motion::interactive(
        el().key(key)
            .px(12.0)
            .py(6.0)
            .radius(r_pill())
            .hover_fill(tint(p.foreground, 0x0e))
            .motion(motion::SNAPPY)
            .cursor(Cursor::Pointer)
            .child(text(label).font(font_ui(12.0, 500.0)).color(rgb(p.muted))),
    )
}

/// Reusable pure-black R²L squircle tile with vivid green D2L underline bar.
fn r2l_tile(size: f32, radius: f32, shimmer: bool) -> El {
    let brand_green: u32 = 0x34e82a;
    let mark = (size * 0.86).round();
    let mut tile = el()
        .size(size, size)
        .radius(radius)
        .continuous_corners()
        .clip_rounded(radius)
        .fill(Color::BLACK)
        .border(1.0, tint(0xffffff, 0x22))
        .center()
        .child(
            el().size(mark, mark)
                .child(
                    el().absolute(0.0, 0.0)
                        .size(mark, mark)
                        .child(icon("brand", mark, Color::WHITE)),
                )
                .child(
                    el().key("onboard/r2l-bar")
                        .absolute(0.0, 0.0)
                        .size(mark, mark)
                        .looping(LoopSpec::opacity(2.6, 0.0, 0.74, 1.0))
                        .child(icon("brand-bar", mark, rgb(brand_green))),
                ),
        );
    if shimmer {
        tile = tile.child(
            el().key("onboard/r2l-shimmer")
                .absolute(0.0, -size * 0.25)
                .w(size * 0.34)
                .h(size * 1.5)
                .rotate(0.32)
                .fill(tint(0xffffff, 0x34))
                .looping(
                    LoopSpec::slide(2.2, [-1.8, 0.0], [4.5, 0.0]).easing(Easing::LINEAR),
                ),
        );
    }
    tile
}

impl RustZone {
    pub fn onboarding_modal(&self) -> El {
        let p = palette();
        let step = self.onboarding_step.min(3);

        // Slim animated segmented progress bars
        let mut progress_bars = row().items_center().gap(6.0);
        for ix in 0..4 {
            let is_cur = ix == step;
            let is_done = ix < step;
            let bar_w = if is_cur { 28.0 } else { 14.0 };
            let bar_fill = if is_cur {
                rgb(p.accent)
            } else if is_done {
                tint(p.accent, 0x80)
            } else {
                tint(p.foreground, 0x1e)
            };
            progress_bars = progress_bars.child(
                el().key(format!("onboard/seg/{ix}"))
                    .w(bar_w)
                    .h(4.0)
                    .radius(2.0)
                    .fill(bar_fill)
                    .motion(motion::SMOOTH)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.onboarding_step = ix),
            );
        }

        let top_bar = row()
            .w_full()
            .px(18.0)
            .pt(16.0)
            .pb(4.0)
            .items_center()
            .justify_between()
            .child(if step > 0 {
                icon_button("onboard/back", "back", "Back").on_press(|s: &mut RustZone| {
                    s.onboarding_step = s.onboarding_step.saturating_sub(1);
                })
            } else {
                el().size(28.0, 28.0)
            })
            .child(progress_bars)
            .child(
                icon_button("onboard/close", "close", "Close")
                    .on_press(|s: &mut RustZone| s.finish_onboarding()),
            );

        // Step content — clean, spacious, custom kinetic visual per step
        let step_body = match step {
            0 => {
                // ── Step 0: Minimal Welcome — Silky Tilting R²L + Gloss Sheen
                let hero = el()
                    .key("onboard/s0-hero-enter")
                    .looping(LoopSpec::sequence(Sequence::new(HERO_ENTER)))
                    .child(
                        el().key("onboard/r2l-alive")
                            .looping(LoopSpec::sequence(Sequence::new(LOGO_ALIVE).repeating()))
                            .child(r2l_tile(88.0, 22.0, true)),
                    );

                col()
                    .w_full()
                    .items_center()
                    .gap(22.0)
                    .child(hero)
                    .child(
                        col()
                            .items_center()
                            .gap(8.0)
                            .child(stagger_rise(
                                "onboard/s0-title",
                                0.08,
                                text("Welcome to RustZone")
                                    .font(font_ui(25.0, 700.0))
                                    .color(rgb(p.foreground)),
                            ))
                            .child(stagger_rise(
                                "onboard/s0-sub",
                                0.14,
                                text("Let's get you set up.")
                                    .font(font_ui(13.5, 400.0))
                                    .color(rgb(p.muted)),
                            )),
                    )
                    .child(stagger_rise(
                        "onboard/s0-cta",
                        0.20,
                        col()
                            .items_center()
                            .gap(8.0)
                            .pt(6.0)
                            .child(
                                primary_cta("onboard/start", "Get Started", Some("arrow"))
                                    .on_press(|s: &mut RustZone| s.onboarding_step = 1),
                            )
                            .child(
                                quiet_link("onboard/skip-all", "Skip setup")
                                    .on_press(|s: &mut RustZone| s.finish_onboarding()),
                            ),
                    ))
            }
            1 => {
                // ── Step 1: DMU Sign-in & MFA — Kinetic Connection Bridge ────
                let signed_in =
                    self.onboarding_signed_in || (!self.offline && self.client.is_some());

                let wave_color = if signed_in {
                    0x34e82a
                } else if self.auth_in_progress {
                    p.accent
                } else {
                    p.muted
                };

                // 5 staggered kinetic signal bars streaming between R²L and DMU
                let mut bridge_bars = row().items_center().gap(7.0);
                let bar_heights = [10.0, 16.0, 22.0, 16.0, 10.0];
                for (ix, &h) in bar_heights.iter().enumerate() {
                    let delay = ix as f64 * 0.14;
                    bridge_bars = bridge_bars.child(
                        el().key(format!("onboard/wave/{ix}"))
                            .w(4.0)
                            .h(h)
                            .radius(2.0)
                            .fill(rgb(wave_color))
                            .looping(LoopSpec::sequence(
                                Sequence::new(SIGNAL_WAVE).delay(delay).repeating(),
                            )),
                    );
                }

                // Right endpoint node (DMU SSO / connecting / verified)
                let right_node = {
                    let node_ic = if self.auth_in_progress {
                        icon("refresh", 20.0, rgb(p.accent))
                            .key("onboard/node-spin")
                            .looping(LoopSpec::rotation(0.9))
                    } else if signed_in {
                        el().key("onboard/node-check-pop")
                            .looping(LoopSpec::sequence(Sequence::new(CHECK_POP).delay(0.10)))
                            .child(icon("check", 22.0, Color::WHITE))
                    } else {
                        icon("lock", 20.0, rgb(p.foreground)).key("onboard/node-lock")
                    };

                    let mut box_el = el()
                        .size(56.0, 56.0)
                        .radius(15.0)
                        .continuous_corners()
                        .clip_rounded(15.0)
                        .fill(if signed_in {
                            rgb(0x16a34a)
                        } else {
                            rgb(p.background)
                        })
                        .border(
                            1.0,
                            if signed_in {
                                tint(0x34e82a, 0x88)
                            } else if self.auth_in_progress {
                                tint(p.accent, 0x88)
                            } else {
                                divider_color()
                            },
                        )
                        .center()
                        .child(node_ic);

                    if signed_in {
                        box_el = box_el.child(
                            el().key("onboard/verified-sheen")
                                .absolute(0.0, -14.0)
                                .w(20.0)
                                .h(84.0)
                                .rotate(0.32)
                                .fill(tint(0xffffff, 0x38))
                                .looping(
                                    LoopSpec::slide(2.2, [-1.8, 0.0], [4.5, 0.0])
                                        .easing(Easing::LINEAR),
                                ),
                        );
                    }
                    box_el
                };

                let connection_stage = el()
                    .key("onboard/s1-hero-enter")
                    .looping(LoopSpec::sequence(Sequence::new(HERO_ENTER)))
                    .child(
                        row()
                            .items_center()
                            .justify_center()
                            .gap(18.0)
                            .py(8.0)
                            .child(r2l_tile(56.0, 15.0, false))
                            .child(bridge_bars)
                            .child(right_node),
                    );

                col()
                    .w_full()
                    .items_center()
                    .gap(22.0)
                    .child(connection_stage)
                    .child(
                        col()
                            .w_full()
                            .items_center()
                            .gap(8.0)
                            .child(stagger_rise(
                                "onboard/s1-title",
                                0.08,
                                text(if signed_in {
                                    "You're signed in"
                                } else {
                                    "Sign in with DMU"
                                })
                                .font(font_ui(23.0, 700.0))
                                .color(rgb(p.foreground)),
                            ))
                            .child(stagger_rise(
                                "onboard/s1-sub",
                                0.14,
                                text(if self.auth_in_progress {
                                    "Complete login & Microsoft MFA in the browser window"
                                } else if signed_in {
                                    "Connected to DMU LearningZone"
                                } else {
                                    "Log in once via DMU SSO and approve Microsoft MFA"
                                })
                                .w_full()
                                .align(rune::Align::Center)
                                .font(font_ui(13.5, 400.0))
                                .color(rgb(p.muted))
                                .wrap(),
                            )),
                    )
                    .child(stagger_rise(
                        "onboard/s1-cta",
                        0.20,
                        if signed_in {
                            col()
                                .items_center()
                                .gap(8.0)
                                .pt(4.0)
                                .child(
                                    primary_cta("onboard/next-1", "Continue", Some("arrow"))
                                        .on_press(|s: &mut RustZone| s.onboarding_step = 2),
                                )
                                .child(
                                    quiet_link("onboard/reauth", "Sign in again")
                                        .on_press(|s: &mut RustZone| s.start_browser_login(false)),
                                )
                        } else {
                            col()
                                .items_center()
                                .gap(10.0)
                                .child(
                                    primary_cta(
                                        "onboard/browser-login",
                                        if self.auth_in_progress {
                                            "Waiting for browser…"
                                        } else {
                                            "Sign in with DMU SSO"
                                        },
                                        if self.auth_in_progress {
                                            None
                                        } else {
                                            Some("external")
                                        },
                                    )
                                    .on_press(|s: &mut RustZone| s.start_browser_login(false)),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(8.0)
                                        .child(
                                            quiet_link("onboard/paste-cookie", "Paste cookie")
                                                .on_press(|s: &mut RustZone| s.cookie_modal = true),
                                        )
                                        .child(
                                            quiet_link("onboard/skip-1", "Skip for now")
                                                .on_press(|s: &mut RustZone| s.onboarding_step = 2),
                                        ),
                                )
                        },
                    ))
            }
            2 => {
                // ── Step 2: Save DMU Password — Levitating Vault Keycard ─────
                let saved = self.has_saved_credentials;
                let dot_color = if saved { 0x34e82a } else { p.accent };

                let mut pin_bars = row().items_center().gap(7.0);
                for ix in 0..4 {
                    pin_bars = pin_bars.child(
                        el().key(format!("onboard/pin/{ix}"))
                            .w(9.0)
                            .h(9.0)
                            .radius(4.5)
                            .fill(rgb(dot_color))
                            .looping(LoopSpec::sequence(
                                Sequence::new(SIGNAL_WAVE)
                                    .delay(ix as f64 * 0.16)
                                    .repeating(),
                            )),
                    );
                }

                let keycard = el()
                    .key("onboard/s2-hero-enter")
                    .looping(LoopSpec::sequence(Sequence::new(HERO_ENTER)))
                    .child(
                        el().key("onboard/keycard-alive")
                            .looping(LoopSpec::sequence(Sequence::new(CARD_ALIVE).repeating()))
                            .child(
                                row()
                                    .w(168.0)
                                    .h(58.0)
                                    .px(16.0)
                                    .radius(15.0)
                                    .continuous_corners()
                                    .clip_rounded(15.0)
                                    .fill(rgb(p.background))
                                    .border(
                                        1.0,
                                        if saved {
                                            tint(0x34e82a, 0x66)
                                        } else {
                                            divider_color()
                                        },
                                    )
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        el().size(32.0, 32.0)
                                            .radius(9.0)
                                            .fill(tint(dot_color, 0x20))
                                            .center()
                                            .child(icon(
                                                if saved { "lock" } else { "key" },
                                                16.0,
                                                rgb(dot_color),
                                            )),
                                    )
                                    .child(pin_bars)
                                    .child(
                                        el().key("onboard/keycard-shimmer")
                                            .absolute(0.0, -14.0)
                                            .w(32.0)
                                            .h(86.0)
                                            .rotate(0.32)
                                            .fill(tint(0xffffff, 0x26))
                                            .looping(
                                                LoopSpec::slide(2.2, [-1.8, 0.0], [6.5, 0.0])
                                                    .easing(Easing::LINEAR),
                                            ),
                                    ),
                            ),
                    );

                col()
                    .w_full()
                    .items_center()
                    .gap(18.0)
                    .child(keycard)
                    .child(
                        col()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(stagger_rise(
                                "onboard/s2-title",
                                0.08,
                                text("Stay signed in")
                                    .font(font_ui(22.0, 700.0))
                                    .color(rgb(p.foreground)),
                            ))
                            .child(stagger_rise(
                                "onboard/s2-sub",
                                0.14,
                                text(if cfg!(target_os = "android") {
                                    "Encrypted in Android Keystore for silent re-login"
                                } else {
                                    "Saved in your OS keyring for silent re-login"
                                })
                                .w_full()
                                .align(rune::Align::Center)
                                .font(font_ui(13.0, 400.0))
                                .color(rgb(p.muted))
                                .wrap(),
                            )),
                    )
                    .child(stagger_rise(
                        "onboard/s2-form",
                        0.18,
                        col()
                            .w_full()
                            .max_w(340.0)
                            .gap(10.0)
                            .child(
                                el().w_full()
                                    .px(14.0)
                                    .py(10.0)
                                    .radius(r_md())
                                    .fill(rgb(p.background))
                                    .border(1.0, divider_color())
                                    .child(
                                        text_input(&self.cred_username_edit, font_ui(13.0, 400.0))
                                            .key("onboard/username")
                                            .label("DMU username")
                                            .single_line()
                                            .w_full()
                                            .color(rgb(p.foreground))
                                            .placeholder("DMU username (e.g. p1234567)", rgb(p.muted))
                                            .on_edit(|s: &mut RustZone| &mut s.cred_username_edit),
                                    ),
                            )
                            .child(
                                el().w_full()
                                    .px(14.0)
                                    .py(10.0)
                                    .radius(r_md())
                                    .fill(rgb(p.background))
                                    .border(1.0, divider_color())
                                    .child(
                                        text_input(&self.cred_password_edit, font_ui(13.0, 400.0))
                                            .key("onboard/password")
                                            .label("DMU password")
                                            .single_line()
                                            .secure()
                                            .w_full()
                                            .color(rgb(p.foreground))
                                            .placeholder("DMU password", rgb(p.muted))
                                            .on_edit(|s: &mut RustZone| &mut s.cred_password_edit),
                                    ),
                            ),
                    ))
                    .child(stagger_rise(
                        "onboard/s2-cta",
                        0.24,
                        col()
                            .items_center()
                            .gap(8.0)
                            .child(if saved && self.cred_username_edit.text.trim().is_empty() {
                                primary_cta("onboard/next-2", "Continue", Some("arrow"))
                                    .on_press(|s: &mut RustZone| s.onboarding_step = 3)
                            } else {
                                primary_cta(
                                    "onboard/save-keyring",
                                    "Save & Continue",
                                    Some("arrow"),
                                )
                                .on_press(|s: &mut RustZone| s.save_onboarding_credentials())
                            })
                            .child(
                                quiet_link("onboard/skip-2", "Skip for now")
                                    .on_press(|s: &mut RustZone| s.onboarding_step = 3),
                            ),
                    ))
            }
            _ => {
                // ── Step 3: Live Theme Picker — Pulsing Live Palette Chips ───
                let palette_chip = |key: &str, color: u32, delay: f64| {
                    el().key(key)
                        .size(34.0, 34.0)
                        .radius(10.0)
                        .continuous_corners()
                        .fill(rgb(color))
                        .border(1.0, tint(p.foreground, 0x26))
                        .motion(motion::SMOOTH)
                        .looping(LoopSpec::sequence(
                            Sequence::new(CHIP_BREATHE).delay(delay).repeating(),
                        ))
                };

                let floating_palette = el()
                    .key("onboard/s3-hero-enter")
                    .looping(LoopSpec::sequence(Sequence::new(HERO_ENTER)))
                    .child(
                        row()
                            .items_center()
                            .justify_center()
                            .gap(10.0)
                            .py(6.0)
                            .child(palette_chip("ob/chip-bg", p.background, 0.0))
                            .child(palette_chip("ob/chip-acc", p.accent, 0.22))
                            .child(palette_chip("ob/chip-grn", p.green, 0.44))
                            .child(palette_chip("ob/chip-blu", p.blue, 0.66)),
                    );

                let render_swatch =
                    |key: String, label: String, bg: u32, acc: u32, grn: u32, active: bool, target: Option<String>| {
                        motion::interactive_card(
                            row()
                                .key(key)
                                .grow(1.0)
                                .min_w(0.0)
                                .px(10.0)
                                .py(9.0)
                                .items_center()
                                .justify_between()
                                .gap(6.0)
                                .radius(r_md())
                                .continuous_corners()
                                .fill(if active {
                                    tint(p.accent, 0x24)
                                } else {
                                    rgb(p.background)
                                })
                                .border(
                                    1.0,
                                    if active {
                                        rgb(p.accent)
                                    } else {
                                        divider_subtle()
                                    },
                                )
                                .hover_fill(rgb(p.raised))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut RustZone| {
                                    s.set_theme_override(target.clone())
                                })
                                .child(
                                    text(label)
                                        .font(font_ui(11.5, if active { 600.0 } else { 500.0 }))
                                        .color(rgb(p.foreground))
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .truncate(),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(3.0)
                                        .child(
                                            el().size(8.0, 8.0)
                                                .radius(4.0)
                                                .fill(rgb(bg))
                                                .border(1.0, tint(p.foreground, 0x30)),
                                        )
                                        .child(el().size(8.0, 8.0).radius(4.0).fill(rgb(acc)))
                                        .child(el().size(8.0, 8.0).radius(4.0).fill(rgb(grn))),
                                ),
                        )
                    };

                let mut tiles: Vec<El> = Vec::new();
                tiles.push(render_swatch(
                    "ob-theme/auto".into(),
                    "System".into(),
                    p.background,
                    p.accent,
                    p.green,
                    self.state.theme_override.is_none(),
                    None,
                ));
                for entry in self.available_themes.iter().filter(|e| e.builtin).take(8) {
                    let active =
                        self.state.theme_override.as_deref() == Some(entry.name.as_str());
                    tiles.push(render_swatch(
                        format!("ob-theme/{}", entry.name),
                        entry.name.clone(),
                        entry.background,
                        entry.accent,
                        entry.green,
                        active,
                        Some(entry.name.clone()),
                    ));
                }

                let mut theme_grid = col().w_full().gap(8.0);
                let mut iter = tiles.into_iter();
                loop {
                    let mut r = row().w_full().gap(8.0);
                    let mut count = 0;
                    for _ in 0..3 {
                        if let Some(tile) = iter.next() {
                            r = r.child(tile);
                            count += 1;
                        }
                    }
                    if count == 0 {
                        break;
                    }
                    for _ in count..3 {
                        r = r.child(el().grow(1.0).min_w(0.0));
                    }
                    theme_grid = theme_grid.child(r);
                }

                col()
                    .w_full()
                    .items_center()
                    .gap(18.0)
                    .child(floating_palette)
                    .child(
                        col()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(stagger_rise(
                                "onboard/s3-title",
                                0.08,
                                text("Make it yours")
                                    .font(font_ui(22.0, 700.0))
                                    .color(rgb(p.foreground)),
                            ))
                            .child(stagger_rise(
                                "onboard/s3-sub",
                                0.14,
                                text("Tap any theme to preview it live")
                                    .w_full()
                                    .align(rune::Align::Center)
                                    .font(font_ui(13.0, 400.0))
                                    .color(rgb(p.muted))
                                    .wrap(),
                            )),
                    )
                    .child(stagger_rise("onboard/s3-grid", 0.18, theme_grid))
                    .child(stagger_rise(
                        "onboard/s3-cta",
                        0.24,
                        el().pt(4.0).child(
                            primary_cta("onboard/finish", "Launch RustZone", Some("arrow"))
                                .on_press(|s: &mut RustZone| s.finish_onboarding()),
                        ),
                    ))
            }
        };

        let animated_step = col()
            .key(format!("onboard/step/{step}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(crate::ui::scroll_spec())
            .transition(step_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .justify_center()
                    .px(24.0)
                    .pb(24.0)
                    .pt(8.0)
                    .child(step_body),
            );

        let card = col()
            .key("modal/onboarding-card")
            .w_full()
            .max_w(540.0)
            .max_h(520.0)
            .min_h(400.0)
            .radius(r_lg())
            .continuous_corners()
            .clip_rounded(r_lg())
            .fill(rgb(p.panel))
            .border(1.0, divider_color())
            .box_shadow(modal_shadow())
            .transition(motion::modal_transition())
            .transition_motion(motion::POP, motion::SNAPPY)
            .child(top_bar)
            .child(animated_step);

        crate::ui::adaptive_backdrop_blur(
            el().key("modal/onboarding")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(16.0)
                .py(16.0)
                .fill(Color::BLACK.alpha(if cfg!(target_os = "android") {
                    0.70
                } else {
                    0.58
                })),
            10.0,
        )
        .center()
        .transition(motion::backdrop_transition())
        .transition_motion(motion::SNAPPY, motion::SNAPPY)
        .modal(true, |_: &mut RustZone| {})
        .child(card)
    }
}
