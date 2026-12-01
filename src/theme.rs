#[cfg(any(not(target_os = "macos"), test))]
use std::collections::HashMap;
#[cfg(not(target_os = "macos"))]
use std::{fs, time::SystemTime};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

pub const DEFAULT_TEXT_SIZE: f32 = 16.;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: u32,
    pub panel: u32,
    pub sidebar: u32,
    pub raised: u32,
    pub foreground: u32,
    pub muted: u32,
    pub accent: u32,
    pub selection: u32,
    pub border: u32,
    pub red: u32,
    pub green: u32,
    pub yellow: u32,
    pub blue: u32,
    pub purple: u32,
    pub radius: f32,
    pub font: String,
    pub prose_font: String,
    pub font_size: f32,
}

#[derive(Clone, Debug)]
pub struct ThemeEntry {
    pub name: String,
    pub background: u32,
    pub accent: u32,
    pub foreground: u32,
}

impl Default for Theme {
    fn default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::macos_dark()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self {
                background: 0x181818,
                panel: 0x202020,
                sidebar: 0x101010,
                raised: 0x282828,
                foreground: 0xe4e4ef,
                muted: 0x999999,
                accent: 0xffd60a,
                selection: 0x484848,
                border: 0x383838,
                red: 0xf43841,
                green: 0x73d936,
                yellow: 0xffd60a,
                blue: 0x569cd6,
                purple: 0xc586c0,
                radius: 0.,
                font: "monospace".into(),
                prose_font: "sans-serif".into(),
                font_size: DEFAULT_TEXT_SIZE,
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_monospace_font() -> String {
    if Path::new("/System/Applications/Utilities/Terminal.app/Contents/Resources/Fonts/SFMono-Regular.otf")
        .is_file()
        || Path::new("/Library/Fonts/SF-Mono-Regular.otf").is_file()
    {
        "SF Mono".into()
    } else {
        "Menlo".into()
    }
}

#[cfg(target_os = "macos")]
fn macos_is_dark_mode() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .is_ok_and(|o| {
            o.status.success() && String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("Dark")
        })
}

impl Theme {
    #[cfg(target_os = "macos")]
    fn macos_dark() -> Self {
        Self {
            background: 0x1e1e20,
            panel: 0x242426,
            sidebar: 0x18181a,
            raised: 0x2c2c2e,
            foreground: 0xf2f2f7,
            muted: 0x98989d,
            accent: 0x0a84ff,
            selection: 0x3a3a3c,
            border: 0x38383a,
            red: 0xff453a,
            green: 0x30d158,
            yellow: 0xffd60a,
            blue: 0x64d2ff,
            purple: 0xbf5af2,
            radius: 8.,
            font: macos_monospace_font(),
            prose_font: ".AppleSystemUIFont".into(),
            font_size: DEFAULT_TEXT_SIZE,
        }
    }

    #[cfg(target_os = "macos")]
    fn macos_light() -> Self {
        Self {
            background: 0xf5f5f7,
            panel: 0xffffff,
            sidebar: 0xebebef,
            raised: 0xe5e5ea,
            foreground: 0x1d1d1f,
            muted: 0x6e6e73,
            accent: 0x007aff,
            selection: 0xd1d1d6,
            border: 0xd2d2d7,
            red: 0xd70015,
            green: 0x248a3d,
            yellow: 0xb25000,
            blue: 0x0071e3,
            purple: 0x8944ab,
            radius: 8.,
            font: macos_monospace_font(),
            prose_font: ".AppleSystemUIFont".into(),
            font_size: DEFAULT_TEXT_SIZE,
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn query_font(generic: &str, fallback: &str) -> String {
    if let Ok(output) = std::process::Command::new("fc-match")
        .args([generic, "-f", "%{family}"])
        .output()
        && output.status.success()
    {
        let font = String::from_utf8_lossy(&output.stdout)
            .split(',')
            .next()
            .unwrap_or(fallback)
            .trim()
            .to_owned();
        if !font.is_empty() {
            return font;
        }
    }
    fallback.into()
}

/// Detects Omarchy's active font size in logical pixels (`pt * 4/3`) from Alacritty,
/// Ghostty, or Kitty configs, falling back to 16.0px (12pt).
#[cfg(not(target_os = "macos"))]
pub fn detect_omarchy_font_size() -> f32 {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| home.join(".config"));

    let candidates: &[(&str, &str)] = &[
        ("alacritty/alacritty.toml", "size"),
        ("ghostty/config", "font-size"),
        ("kitty/kitty.conf", "font_size"),
    ];
    for (rel, key) in candidates {
        if let Ok(text) = fs::read_to_string(config.join(rel)) {
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('#') {
                    continue;
                }
                let val_str = if let Some(rest) = line.strip_prefix(key) {
                    let rest = rest.trim();
                    rest.strip_prefix('=').unwrap_or(rest).trim()
                } else {
                    continue;
                };
                if let Ok(pt) = val_str.parse::<f32>()
                    && (7.0..=28.0).contains(&pt)
                {
                    return (pt * 4.0 / 3.0).round().clamp(13.0, 22.0);
                }
            }
        }
    }
    16.0
}

#[cfg(target_os = "macos")]
pub fn theme_source_path() -> PathBuf {
    PathBuf::new()
}

#[cfg(not(target_os = "macos"))]
pub fn theme_source_path() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    home.join(".local/state/omarchy/current/theme/colors.toml")
}

#[cfg(not(target_os = "macos"))]
fn find_theme_colors_path(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| home.join(".config"));
    for root in [
        config.join("omarchy/themes"),
        PathBuf::from("/usr/share/omarchy/themes"),
    ] {
        let p = root.join(name).join("colors.toml");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[cfg(any(not(target_os = "macos"), test))]
fn parse_colors_toml(text: &str) -> HashMap<String, u32> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let hex = value.trim().trim_matches('"').strip_prefix('#')?;
            Some((key.trim().to_owned(), u32::from_str_radix(hex, 16).ok()?))
        })
        .collect()
}

pub fn available_themes() -> Vec<ThemeEntry> {
    #[cfg(target_os = "macos")]
    {
        let dark = Theme::macos_dark();
        let light = Theme::macos_light();
        vec![
            ThemeEntry {
                name: "macOS Dark".into(),
                background: dark.background,
                accent: dark.accent,
                foreground: dark.foreground,
            },
            ThemeEntry {
                name: "macOS Light".into(),
                background: light.background,
                accent: light.accent,
                foreground: light.foreground,
            },
        ]
    }

    #[cfg(not(target_os = "macos"))]
    {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| home.join(".config"));
        let mut seen = std::collections::HashSet::new();
        let mut entries = Vec::new();
        for root in [
            config.join("omarchy/themes"),
            PathBuf::from("/usr/share/omarchy/themes"),
        ] {
            let Ok(rd) = fs::read_dir(&root) else {
                continue;
            };
            for item in rd.flatten() {
                let name = item.file_name().to_string_lossy().to_string();
                let colors_path = item.path().join("colors.toml");
                if !colors_path.is_file() || !seen.insert(name.clone()) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&colors_path) else {
                    continue;
                };
                let values = parse_colors_toml(&text);
                entries.push(ThemeEntry {
                    name,
                    background: values.get("background").copied().unwrap_or(0x181818),
                    accent: values.get("accent").copied().unwrap_or(0xffd60a),
                    foreground: values.get("foreground").copied().unwrap_or(0xe4e4ef),
                });
            }
        }
        entries.sort_by_key(|a| a.name.to_lowercase());
        entries
    }
}

/// Fingerprint of the active system theme so we only reload when it actually changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeStamp {
    #[cfg(target_os = "macos")]
    dark_mode: bool,
    #[cfg(not(target_os = "macos"))]
    modified: Option<SystemTime>,
    #[cfg(not(target_os = "macos"))]
    canonical: Option<PathBuf>,
}

impl ThemeStamp {
    pub fn current(path: &Path) -> Self {
        #[cfg(target_os = "macos")]
        {
            let _ = path;
            Self {
                dark_mode: macos_is_dark_mode(),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let canonical = fs::canonicalize(path).ok();
            let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
            Self {
                modified,
                canonical,
            }
        }
    }
}

impl Theme {
    pub fn load_with_overrides(
        theme_override: Option<&str>,
        font_size_override: Option<f32>,
    ) -> Self {
        #[cfg(target_os = "macos")]
        {
            let mut theme = match theme_override {
                Some("macOS Dark") => Self::macos_dark(),
                Some("macOS Light") => Self::macos_light(),
                _ => {
                    if macos_is_dark_mode() {
                        Self::macos_dark()
                    } else {
                        Self::macos_light()
                    }
                }
            };
            theme.font_size = font_size_override
                .unwrap_or(DEFAULT_TEXT_SIZE)
                .clamp(12.0, 22.0);
            theme
        }

        #[cfg(not(target_os = "macos"))]
        {
            let mut theme = Self::default();
            let source = theme_override
                .and_then(find_theme_colors_path)
                .unwrap_or_else(theme_source_path);
            if let Ok(text) = fs::read_to_string(source) {
                let values = parse_colors_toml(&text);
                let get = |key: &str, fallback: u32| values.get(key).copied().unwrap_or(fallback);
                theme.background = get("background", theme.background);
                theme.panel = theme.background;
                theme.sidebar = get("dark_background", theme.sidebar);
                theme.raised = get("lighter_background", theme.raised);
                theme.foreground = get("foreground", theme.foreground);
                theme.muted = get("dark_foreground", get("muted", theme.muted));
                theme.accent = get("accent", theme.accent);
                theme.selection = get("selection", theme.selection);
                theme.border = theme.raised;
                theme.red = get("bright_red", get("red", theme.red));
                theme.green = get("bright_green", get("green", theme.green));
                theme.yellow = get("bright_yellow", get("yellow", theme.yellow));
                theme.blue = get("bright_blue", get("blue", get("cyan", theme.blue)));
                theme.purple = get("bright_magenta", get("magenta", theme.purple));
            }
            theme.font = query_font("monospace", "monospace");
            theme.prose_font = query_font("sans-serif", "sans-serif");
            theme.font_size = font_size_override
                .unwrap_or_else(detect_omarchy_font_size)
                .clamp(12.0, 22.0);
            if let Ok(output) = std::process::Command::new("hyprctl")
                .args(["getoption", "decoration:rounding", "-j"])
                .output()
                && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout)
            {
                theme.radius = json["int"].as_f64().unwrap_or(0.) as f32;
            }
            theme
        }
    }
}

thread_local! {
    // GPUI renders on its foreground thread. Share the immutable palette instead
    // of locking and allocating a font string for every element in every frame.
    static THEME: RefCell<Rc<Theme>> = RefCell::new(Rc::new(Theme::default()));
}

pub fn palette() -> Rc<Theme> {
    THEME.with(|theme| Rc::clone(&theme.borrow()))
}

pub fn apply(theme: Theme) {
    THEME.with(|current| *current.borrow_mut() = Rc::new(theme));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_omarchy_colors_toml() {
        let toml = r##"
            # Theme comment
            accent = "#7aa2f7"
            background = "#1a1b26"
            foreground = "#c0caf5"
            color2 = "#9ece6a"
        "##;
        let parsed = parse_colors_toml(toml);
        assert_eq!(parsed.get("accent"), Some(&0x7aa2f7));
        assert_eq!(parsed.get("background"), Some(&0x1a1b26));
        assert_eq!(parsed.get("foreground"), Some(&0xc0caf5));
        assert_eq!(parsed.get("color2"), Some(&0x9ece6a));
    }
}
