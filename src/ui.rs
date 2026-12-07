//! Shared Rune UI primitives, theme color conversions, typography helpers, and controls.
use crate::assets::icon_by_name;
use crate::motion;
use crate::theme::{Theme, palette};
use rune::{Color, Cursor, El, Family, ScrollSpec, Shadow, TextStyle, el, icon as rune_icon, row, text};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

fn intern_font_name(name: &str) -> &'static str {
    static CACHE: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&existing) = guard.get(name) {
        return existing;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    guard.insert(leaked);
    leaked
}

fn resolve_ui_family(font: &str) -> Family {
    let t = font.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("monospace") || t.eq_ignore_ascii_case("mono") {
        Family::SystemMono
    } else if t.eq_ignore_ascii_case("sans-serif")
        || t.eq_ignore_ascii_case("sans")
        || t.eq_ignore_ascii_case("system")
        || t == ".AppleSystemUIFont"
    {
        Family::Sans
    } else {
        Family::Named(intern_font_name(t))
    }
}

fn resolve_prose_family(font: &str) -> Family {
    let t = font.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("sans-serif") || t == ".AppleSystemUIFont" {
        Family::Sans
    } else {
        Family::Named(intern_font_name(t))
    }
}

fn cached_families() -> (Family, Family) {
    thread_local! {
        static FAMILIES: RefCell<Option<(Rc<Theme>, Family, Family)>> = const { RefCell::new(None) };
    }
    let active = palette();
    FAMILIES.with(|slot| {
        if let Some((ref prev, ui, prose)) = *slot.borrow()
            && Rc::ptr_eq(prev, &active)
        {
            return (ui, prose);
        }
        let ui = resolve_ui_family(&active.font);
        let prose = resolve_prose_family(&active.prose_font);
        *slot.borrow_mut() = Some((active, ui, prose));
        (ui, prose)
    })
}

fn ui_family() -> Family {
    cached_families().0
}

fn prose_family() -> Family {
    cached_families().1
}

fn srgb_decode(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a 24-bit sRGB hex color (`0xRRGGBB`) to Rune's linear sRGB `Color`.
pub fn rgb(hex: u32) -> Color {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    Color {
        r: srgb_decode(r),
        g: srgb_decode(g),
        b: srgb_decode(b),
        a: 1.0,
    }
}

/// Returns a soft translucent tint of a 24-bit RGB theme color (`alpha` in `0x00..=0xff`).
pub fn tint(hex: u32, alpha: u8) -> Color {
    rgb(hex).alpha(f32::from(alpha) / 255.0)
}

/// Scales a design-time pixel font size proportionally to the active base font size.
pub fn fs(base_px: f32) -> f32 {
    let scale = (palette().font_size / 14.0).clamp(0.85, 1.65);
    (base_px * scale).round()
}

pub fn r_sm() -> f32 {
    palette().radius.max(5.0)
}

pub fn r_md() -> f32 {
    palette().radius.max(8.0)
}

pub fn r_lg() -> f32 {
    palette().radius.max(12.0)
}

pub fn r_pill() -> f32 {
    palette().radius.max(6.0)
}

pub fn font_ui(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(fs(size), weight).family(ui_family())
}

pub fn font_mono(size: f32, weight: f32) -> TextStyle {
    #[cfg(target_os = "windows")]
    let family = Family::Named("Cascadia Mono");
    #[cfg(not(target_os = "windows"))]
    let family = ui_family();
    TextStyle::new(fs(size), weight).family(family)
}

pub fn font_prose(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(fs(size), weight)
        .family(prose_family())
        .lh(fs(size) * 1.6)
}

pub fn divider_color() -> Color {
    tint(palette().foreground, 0x1c)
}

pub fn divider_subtle() -> Color {
    tint(palette().foreground, 0x14)
}

pub fn h_divider() -> El {
    el().w_full().h(1.0).fill(divider_color())
}

pub fn v_divider(height: f32) -> El {
    el().w(1.0).h(height).fill(divider_color())
}

pub fn card_shadow() -> Shadow {
    Shadow {
        x: 0.0,
        y: 4.0,
        blur: 16.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.24),
        inset: false,
    }
}

pub fn modal_shadow() -> Shadow {
    Shadow {
        x: 0.0,
        y: 16.0,
        blur: 48.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.45),
        inset: false,
    }
}

pub fn icon(name: &str, size: f32, color: Color) -> El {
    rune_icon(icon_by_name(name), size).color(color)
}

pub fn icon_fg(name: &str) -> El {
    icon(name, 16.0, rgb(palette().foreground))
}

pub fn icon_button(key: impl Into<String>, name: &str, hint: &str) -> El {
    icon_control(key, hint, icon_fg(name))
}

pub fn icon_control(key: impl Into<String>, hint: &str, child: El) -> El {
    let p = palette();
    motion::interactive(
        el().key(key.into())
            .role("button")
            .label(hint)
            .help(hint)
            .size(34.0, 34.0)
            .center()
            .radius(r_md())
            .continuous_corners()
            .cursor(Cursor::Pointer)
            .hover_fill(tint(p.foreground, 0x14))
            .press_fill(tint(p.foreground, 0x20))
            .child(child),
    )
}

pub fn caption(label: impl Into<String>) -> El {
    text(label.into())
        .font(font_ui(12.0, 400.0))
        .color(rgb(palette().muted))
}

pub fn button(key: impl Into<String>, label: impl Into<String>) -> El {
    let p = palette();
    let label = label.into();
    let mut b = motion::interactive(
        row()
            .key(key.into())
            .role("button")
            .px(13.0)
            .py(7.0)
            .items_center()
            .gap(7.0)
            .radius(r_md())
            .continuous_corners()
            .fill(rgb(p.raised))
            .border(1.0, tint(p.foreground, 0x18))
            .hover_fill(tint(p.foreground, 0x16))
            .hover_border(tint(p.foreground, 0x2a))
            .press_fill(tint(p.foreground, 0x22))
            .cursor(Cursor::Pointer),
    );
    if !label.is_empty() {
        b = b.child(
            text(label)
                .font(font_ui(12.5, 500.0))
                .color(rgb(p.foreground)),
        );
    }
    b
}

pub fn button_accent(key: impl Into<String>, label: impl Into<String>) -> El {
    let p = palette();
    let fg = contrast_text(p.accent);
    motion::interactive(
        row()
            .key(key.into())
            .role("button")
            .px(14.0)
            .py(7.5)
            .items_center()
            .gap(7.0)
            .radius(r_md())
            .continuous_corners()
            .fill(rgb(p.accent))
            .hover_brightness(1.08)
            .press_brightness(0.92)
            .cursor(Cursor::Pointer)
            .child(text(label.into()).font(font_ui(12.5, 600.0)).color(fg)),
    )
}

pub fn button_icon(key: impl Into<String>, icon_name: &str, label: impl Into<String>) -> El {
    let p = palette();
    let label = label.into();
    button(key, "")
        .child(icon(icon_name, 14.0, rgb(p.foreground)))
        .child(
            text(label)
                .font(font_ui(12.5, 500.0))
                .color(rgb(p.foreground)),
        )
}

pub fn button_icon_accent(key: impl Into<String>, icon_name: &str, label: impl Into<String>) -> El {
    let p = palette();
    let fg = contrast_text(p.accent);
    motion::interactive(
        row()
            .key(key.into())
            .role("button")
            .px(14.0)
            .py(7.5)
            .items_center()
            .gap(7.0)
            .radius(r_md())
            .continuous_corners()
            .fill(rgb(p.accent))
            .hover_brightness(1.08)
            .press_brightness(0.92)
            .cursor(Cursor::Pointer)
            .child(icon(icon_name, 14.0, fg))
            .child(text(label.into()).font(font_ui(12.5, 600.0)).color(fg)),
    )
}

pub fn glass_tokens() -> (Color, Color, Color) {
    let p = palette();
    let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
        + (((p.background >> 8) & 0xff) as f32 * 0.587)
        + ((p.background & 0xff) as f32 * 0.114);
    if bg_luma > 128.0 {
        (
            tint(p.panel, 0xCC),
            tint(0xffffff, 0x90),
            tint(0x000000, 0x1A),
        )
    } else {
        (
            tint(p.panel, 0xB8),
            tint(0xffffff, 0x24),
            tint(0x000000, 0x3C),
        )
    }
}

pub fn glass_circle_button(key: impl Into<String>, icon_name: &str, hint: &str) -> El {
    let p = palette();
    let (fill, rim, shadow) = glass_tokens();
    motion::interactive(
        el().key(key.into())
            .role("button")
            .label(hint)
            .help(hint)
            .size(36.0, 36.0)
            .center()
            .radius(18.0)
            .continuous_corners()
            .fill(fill)
            .border(1.0, rim)
            .shadow(4.0, 14.0, shadow)
            .cursor(Cursor::Pointer)
            .shrink_by(0.0)
            .child(icon(icon_name, 16.0, rgb(p.foreground))),
    )
}

pub fn glass_pill_button(key: impl Into<String>, icon_name: &str, label: impl Into<String>) -> El {
    let p = palette();
    let (fill, rim, shadow) = glass_tokens();
    motion::interactive(
        row()
            .key(key.into())
            .role("button")
            .h(36.0)
            .px(12.0)
            .items_center()
            .gap(6.0)
            .radius(18.0)
            .continuous_corners()
            .fill(fill)
            .border(1.0, rim)
            .shadow(4.0, 14.0, shadow)
            .cursor(Cursor::Pointer)
            .shrink_by(0.0)
            .child(icon(icon_name, 14.0, rgb(p.foreground)))
            .child(
                text(label.into())
                    .font(font_ui(12.0, 600.0))
                    .color(rgb(p.foreground)),
            ),
    )
}

pub fn glass_capsule(inner: El) -> El {
    let (fill, rim, shadow) = glass_tokens();
    inner
        .h(36.0)
        .px(4.0)
        .items_center()
        .gap(2.0)
        .radius(18.0)
        .continuous_corners()
        .fill(fill)
        .border(1.0, rim)
        .shadow(4.0, 14.0, shadow)
        .shrink_by(0.0)
}

pub fn loading_state(key: impl Into<String>, label: impl Into<String>) -> El {
    let p = palette();
    let k = key.into();
    let label = label.into();
    let mut c = rune::col().w_full().grow(1.0).center().gap(12.0).child(
        icon("loader", 26.0, rgb(p.accent))
            .key(k)
            .looping(rune::LoopSpec::rotation(0.85)),
    );
    if !label.is_empty() {
        c = c.child(caption(label));
    }
    c
}

pub fn label_icon(icon_name: &str, label: impl Into<String>) -> El {
    let p = palette();
    row()
        .items_center()
        .gap(7.0)
        .child(icon(icon_name, 14.5, rgb(p.foreground)))
        .child(
            text(label.into())
                .font(font_ui(13.0, 500.0))
                .color(rgb(p.foreground)),
        )
}

pub fn pill(label: impl Into<String>, color: u32) -> El {
    el().px(8.0)
        .py(2.5)
        .radius(r_pill())
        .continuous_corners()
        .fill(tint(color, 0x24))
        .child(
            text(label.into())
                .font(font_ui(10.5, 600.0))
                .color(rgb(color)),
        )
}

pub fn kbd(label: impl Into<String>) -> El {
    let p = palette();
    el().px(6.0)
        .py(2.0)
        .radius(4.0)
        .fill(tint(p.foreground, 0x10))
        .border(1.0, tint(p.foreground, 0x1c))
        .child(
            text(label.into())
                .font(font_mono(10.5, 500.0))
                .color(rgb(p.muted)),
        )
}

pub fn contrast_text(bg_hex: u32) -> Color {
    let r = ((bg_hex >> 16) & 0xff) as f32;
    let g = ((bg_hex >> 8) & 0xff) as f32;
    let b = (bg_hex & 0xff) as f32;
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    if luma > 155.0 {
        rgb(0x111113)
    } else {
        rgb(0xf8f8fa)
    }
}

pub fn scroll_spec() -> ScrollSpec {
    ScrollSpec::default()
}

/// Applies `backdrop_blur` on desktop targets while skipping it on Android, where
/// backdrop blur disables Rune's retained-frame partial redraw and forces TBDR
/// render-pass splits every frame.
pub fn adaptive_backdrop_blur(node: El, radius: f32) -> El {
    if cfg!(target_os = "android") {
        node
    } else {
        node.backdrop_blur(radius)
    }
}
