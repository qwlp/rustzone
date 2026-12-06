#[cfg(not(target_os = "android"))]
use std::process::{Command, Stdio};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

#[cfg(target_os = "macos")]
pub const MOD_PREFIX: &str = "⌘";
#[cfg(not(target_os = "macos"))]
pub const MOD_PREFIX: &str = "Ctrl+";

pub fn open_command_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "open"
    }
    #[cfg(not(target_os = "macos"))]
    {
        "xdg-open"
    }
}

/// Opens a URL or local file/directory in the user's default system application.
pub fn open_target(target: impl AsRef<OsStr>) -> std::io::Result<()> {
    #[cfg(target_os = "android")]
    {
        let s = target.as_ref().to_string_lossy();
        crate::android_bridge::open_target(&s)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
    }
    #[cfg(not(target_os = "android"))]
    {
        Command::new(open_command_name())
            .arg(target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }
}

/// Reveals a local file in the system file manager (selecting it when supported),
/// falling back to opening its parent directory.
pub fn show_in_folder(path: &Path) -> std::io::Result<()> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

    #[cfg(target_os = "android")]
    {
        open_target(&abs)
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&abs)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    {
        if !abs.is_dir()
            && let Ok(uri) = url::Url::from_file_path(&abs)
        {
            let status = Command::new("dbus-send")
                .args([
                    "--session",
                    "--print-reply",
                    "--reply-timeout=1500",
                    "--dest=org.freedesktop.FileManager1",
                    "/org/freedesktop/FileManager1",
                    "org.freedesktop.FileManager1.ShowItems",
                    &format!("array:string:{uri}"),
                    "string:",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if status.is_ok_and(|s| s.success()) {
                return Ok(());
            }
        }
        let dir = if abs.is_dir() {
            abs.as_path()
        } else {
            abs.parent().unwrap_or(abs.as_path())
        };
        open_target(dir)
    }
}

/// Copies a local file reference to the OS clipboard so it can be pasted into apps or Finder/file managers.
pub fn copy_file_to_clipboard(path: &Path) -> anyhow::Result<()> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

    #[cfg(target_os = "android")]
    {
        let _ = abs;
        anyhow::bail!("Copying local files to the clipboard is not supported on Android")
    }

    #[cfg(target_os = "macos")]
    {
        let status = Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "set the clipboard to POSIX file (item 1 of argv)",
                "-e",
                "end run",
                "--",
            ])
            .arg(&abs)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        anyhow::ensure!(status.success(), "osascript exited with {status}");
        Ok(())
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    {
        use std::io::Write;

        let uri = url::Url::from_file_path(&abs)
            .map_err(|_| anyhow::anyhow!("Invalid file path for clipboard URI"))?;
        let payload = format!("{uri}\r\n");

        let mut child = match Command::new("wl-copy")
            .args(["--type", "text/uri-list"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(wl_err) => Command::new("xclip")
                .args(["-selection", "clipboard", "-t", "text/uri-list"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| wl_err)?,
        };
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(payload.as_bytes())?;
        }
        let status = child.wait()?;
        anyhow::ensure!(status.success(), "clipboard command exited with {status}");
        Ok(())
    }
}

/// Reads copied file paths from the OS clipboard (`text/uri-list` / `gnome-copied-files` /
/// macOS POSIX file / raw local path) so users can Ctrl+V files directly into assignment submissions.
pub fn paste_files_from_clipboard() -> Vec<PathBuf> {
    fn push_path(out: &mut Vec<PathBuf>, p: PathBuf) {
        if p.is_file() && !out.contains(&p) {
            out.push(p);
        }
    }
    let mut out = Vec::new();

    #[cfg(target_os = "android")]
    {
        let _ = push_path;
        return out;
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = Command::new("osascript")
            .args([
                "-e",
                "try",
                "-e",
                "POSIX path of (the clipboard as «class furl»)",
                "-e",
                "end try",
            ])
            .output()
            && output.status.success()
        {
            let txt = String::from_utf8_lossy(&output.stdout);
            for line in txt.lines() {
                let t = line.trim();
                if !t.is_empty() {
                    push_path(&mut out, PathBuf::from(t));
                }
            }
        }
        return out;
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    {
        let candidates: &[(&str, &[&str])] = &[
            ("wl-paste", &["--no-newline", "--type", "text/uri-list"]),
            (
                "wl-paste",
                &["--no-newline", "--type", "x-special/gnome-copied-files"],
            ),
            (
                "xclip",
                &["-o", "-selection", "clipboard", "-t", "text/uri-list"],
            ),
            ("wl-paste", &["--no-newline"]),
            ("xclip", &["-o", "-selection", "clipboard"]),
        ];

        for (cmd, args) in candidates {
            let Ok(output) = Command::new(cmd)
                .args(*args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
            else {
                continue;
            };
            if !output.status.success() {
                continue;
            }
            let text = String::from_utf8_lossy(&output.stdout);
            for raw_line in text.lines() {
                let line = raw_line.trim();
                if line.is_empty()
                    || line.starts_with('#')
                    || line == "copy"
                    || line == "cut"
                {
                    continue;
                }
                if line.starts_with("file://") {
                    if let Ok(url) = url::Url::parse(line)
                        && let Ok(path) = url.to_file_path()
                    {
                        push_path(&mut out, path);
                    }
                } else {
                    let trimmed = line.trim_matches(|c| c == '"' || c == '\'');
                    let candidate = PathBuf::from(trimmed);
                    if candidate.is_absolute() && candidate.is_file() {
                        push_path(&mut out, candidate);
                    }
                }
            }
            if !out.is_empty() {
                break;
            }
        }
        out
    }
}

/// Sends a best-effort desktop notification.
pub fn send_desktop_notification(title: &str, body: &str) {
    #[cfg(target_os = "android")]
    {
        crate::android_bridge::send_notification(title, body);
    }

    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "display notification (item 2 of argv) with title \"RustZone\" subtitle (item 1 of argv)",
                "-e",
                "end run",
                "--",
                title,
                body,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    {
        let _ = Command::new("notify-send")
            .args(["-a", "RustZone", "-i", "rustzone", title, body])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

pub fn cache_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        crate::android_bridge::cache_dir().join("rustzone")
    }

    #[cfg(target_os = "macos")]
    {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library")
            .join("Caches")
            .join("rustzone")
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
            })
            .join("rustzone")
    }
}

pub fn state_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        crate::android_bridge::files_dir().join("state")
    }

    #[cfg(target_os = "macos")]
    {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join("Library")
            .join("Application Support")
            .join("rustzone")
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".local")
                    .join("state")
            })
            .join("rustzone")
    }
}

pub fn downloads_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        return crate::android_bridge::downloads_dir().join("LearningZone");
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "android")))]
    if let Some(dir) = std::env::var_os("XDG_DOWNLOAD_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir).join("LearningZone");
    }

    #[cfg(not(target_os = "android"))]
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Downloads")
        .join("LearningZone")
}
