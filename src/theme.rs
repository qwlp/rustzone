use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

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
            font_size: 16.0,
        }
    }
}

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

pub fn theme_source_path() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    home.join(".local/state/omarchy/current/theme/colors.toml")
}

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

/// Fingerprint of the Omarchy theme file + symlink target so we only spawn
/// `fc-match` and `hyprctl` when the theme actually changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeStamp {
    modified: Option<SystemTime>,
    canonical: Option<PathBuf>,
}

impl ThemeStamp {
    pub fn current(path: &Path) -> Self {
        let canonical = fs::canonicalize(path).ok();
        let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
        Self {
            modified,
            canonical,
        }
    }
}

impl Theme {
    pub fn load_with_overrides(
        theme_override: Option<&str>,
        font_size_override: Option<f32>,
    ) -> Self {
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
