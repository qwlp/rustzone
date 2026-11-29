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

pub fn theme_source_path() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    home.join(".local/state/omarchy/current/theme/colors.toml")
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
    pub fn load() -> Self {
        let mut theme = Self::default();
        let source = theme_source_path();
        if let Ok(text) = fs::read_to_string(source) {
            let values: HashMap<_, _> = text
                .lines()
                .filter_map(|line| {
                    let (key, value) = line.split_once('=')?;
                    let hex = value.trim().trim_matches('"').strip_prefix('#')?;
                    Some((key.trim(), u32::from_str_radix(hex, 16).ok()?))
                })
                .collect();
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
