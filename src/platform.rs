#[cfg(not(target_os = "android"))]
use std::process::{Command, Stdio};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

#[cfg(target_os = "windows")]
fn to_wide_null(s: impl AsRef<OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

#[cfg(target_os = "macos")]
pub const MOD_PREFIX: &str = "⌘";
#[cfg(not(target_os = "macos"))]
pub const MOD_PREFIX: &str = "Ctrl+";

pub fn open_command_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "open"
    }
    #[cfg(target_os = "windows")]
    {
        "explorer"
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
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
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let op = to_wide_null("open");
        let file = to_wide_null(target);
        // SW_SHOWNORMAL = 1
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if (res as isize) <= 32 {
            return Err(std::io::Error::other(format!(
                "ShellExecuteW failed with code {}",
                res as isize
            )));
        }
        Ok(())
    }
    #[cfg(all(not(target_os = "android"), not(target_os = "windows")))]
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
    #[cfg(target_os = "linux")]
    {
        let path = path.to_owned();
        std::thread::Builder::new().spawn(move || {
            if let Err(e) = reveal_path(&path) {
                eprintln!("Could not reveal file: {e}");
            }
        })?;
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    reveal_path(path)
}

fn reveal_path(path: &Path) -> std::io::Result<()> {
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

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let clean = strip_verbatim_prefix(&abs);
        if clean.is_dir() {
            return open_target(&clean);
        }
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", clean.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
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
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL};
        use objc2_foundation::NSString;
        let uri =
            url::Url::from_file_path(&abs).map_err(|_| anyhow::anyhow!("Invalid file path"))?;
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        anyhow::ensure!(
            pasteboard.setString_forType(&NSString::from_str(uri.as_str()), unsafe {
                NSPasteboardTypeFileURL
            }),
            "Could not copy file URL"
        );
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{GlobalFree, POINT};
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows_sys::Win32::System::Memory::{
            GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock,
        };
        use windows_sys::Win32::System::Ole::CF_HDROP;
        use windows_sys::Win32::UI::Shell::DROPFILES;

        let clean = strip_verbatim_prefix(&abs);
        let wide: Vec<u16> = clean.as_os_str().encode_wide().chain([0, 0]).collect();
        let header_size = std::mem::size_of::<DROPFILES>();
        let total_bytes = header_size + wide.len() * std::mem::size_of::<u16>();

        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes);
            anyhow::ensure!(!hmem.is_null(), "GlobalAlloc failed for clipboard file");
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                GlobalFree(hmem);
                anyhow::bail!("GlobalLock failed for clipboard file");
            }
            let header = DROPFILES {
                pFiles: header_size as u32,
                pt: POINT { x: 0, y: 0 },
                fNC: 0,
                fWide: 1,
            };
            std::ptr::copy_nonoverlapping(
                &header as *const DROPFILES as *const u8,
                ptr,
                header_size,
            );
            std::ptr::copy_nonoverlapping(
                wide.as_ptr() as *const u8,
                ptr.add(header_size),
                wide.len() * std::mem::size_of::<u16>(),
            );
            GlobalUnlock(hmem);

            if OpenClipboard(std::ptr::null_mut()) == 0 {
                GlobalFree(hmem);
                anyhow::bail!("Could not open Windows clipboard");
            }
            EmptyClipboard();
            let set = SetClipboardData(CF_HDROP as u32, hmem);
            CloseClipboard();
            if set.is_null() {
                GlobalFree(hmem);
                anyhow::bail!("SetClipboardData failed for CF_HDROP");
            }
        }
        Ok(())
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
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
    #[cfg_attr(target_os = "android", allow(unused_mut))]
    let mut out = Vec::new();

    #[cfg(target_os = "android")]
    {
        let _ = push_path;
        return out;
    }

    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL};
        if let Some(value) =
            NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeFileURL })
            && let Ok(uri) = url::Url::parse(&value.to_string())
            && let Ok(path) = uri.to_file_path()
        {
            push_path(&mut out, path);
        }
        return out;
    }

    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        };
        use windows_sys::Win32::System::Ole::CF_HDROP;
        use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP as u32) != 0
                && OpenClipboard(std::ptr::null_mut()) != 0
            {
                let handle = GetClipboardData(CF_HDROP as u32) as HDROP;
                if !handle.is_null() {
                    let count = DragQueryFileW(handle, u32::MAX, std::ptr::null_mut(), 0);
                    for i in 0..count {
                        let len = DragQueryFileW(handle, i, std::ptr::null_mut(), 0);
                        if len > 0 {
                            let mut buf = vec![0u16; (len + 1) as usize];
                            let copied = DragQueryFileW(handle, i, buf.as_mut_ptr(), len + 1);
                            if copied > 0 {
                                let os = OsString::from_wide(&buf[..copied as usize]);
                                push_path(&mut out, PathBuf::from(os));
                            }
                        }
                    }
                }
                CloseClipboard();
            }
        }
        return out;
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
    {
        let mut candidates: Vec<(&str, &[&str])> = Vec::new();
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && let Ok(types) = Command::new("wl-paste").arg("--list-types").output()
            && types.status.success()
        {
            let types = String::from_utf8_lossy(&types.stdout);
            let args: &[&str] = if types.lines().any(|t| t == "text/uri-list") {
                &["--no-newline", "--type", "text/uri-list"]
            } else if types.lines().any(|t| t == "x-special/gnome-copied-files") {
                &["--no-newline", "--type", "x-special/gnome-copied-files"]
            } else {
                &["--no-newline"]
            };
            candidates.push(("wl-paste", args));
        } else if std::env::var_os("DISPLAY").is_some() {
            candidates.push((
                "xclip",
                &["-o", "-selection", "clipboard", "-t", "text/uri-list"],
            ));
            candidates.push(("xclip", &["-o", "-selection", "clipboard"]));
        }
        for (cmd, args) in candidates {
            let Ok(output) = Command::new(cmd)
                .args(args)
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
                if line.is_empty() || line.starts_with('#') || line == "copy" || line == "cut" {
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
        use objc2_foundation::{NSBundle, NSString};
        use objc2_user_notifications::{
            UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
            UNUserNotificationCenter,
        };
        // UserNotifications requires a bundle identifier. Unbundled CLI
        // builds have no notification identity.
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return;
        }
        let title = title.to_owned();
        let body = body.to_owned();
        let on_access = block2::RcBlock::new(
            move |allowed: objc2::runtime::Bool, _: *mut objc2_foundation::NSError| {
                if !allowed.as_bool() {
                    return;
                }
                let content = UNMutableNotificationContent::new();
                content.setTitle(&NSString::from_str(&title));
                content.setBody(&NSString::from_str(&body));
                let id =
                    NSString::from_str(&format!("rustzone-{:?}", std::time::SystemTime::now()));
                let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                    &id, &content, None,
                );
                UNUserNotificationCenter::currentNotificationCenter()
                    .addNotificationRequest_withCompletionHandler(&request, None);
            },
        );
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &on_access,
            );
    }

    #[cfg(target_os = "windows")]
    {
        // Run in a dedicated WinRT apartment to keep COM initialization off the UI thread.
        let (title, body) = (title.to_owned(), body.to_owned());
        std::thread::spawn(move || {
            use windows::{
                Data::Xml::Dom::XmlDocument,
                UI::Notifications::{ToastNotification, ToastNotificationManager},
                Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
                core::HSTRING,
            };
            if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                return;
            }
            let _ = (|| -> windows::core::Result<()> {
                let xml = XmlDocument::new()?;
                xml.LoadXml(&HSTRING::from("<toast><visual><binding template='ToastGeneric'><text/><text/></binding></visual></toast>"))?;
                let nodes = xml.GetElementsByTagName(&HSTRING::from("text"))?;
                nodes.Item(0)?.SetInnerText(&HSTRING::from(title))?;
                nodes.Item(1)?.SetInnerText(&HSTRING::from(body))?;
                let toast = ToastNotification::CreateToastNotification(&xml)?;
                ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("RustZone"))?
                    .Show(&toast)
            })();
            unsafe {
                RoUninitialize();
            }
        });
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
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

    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
                    .join("AppData")
                    .join("Local")
            })
            .join("RustZone")
            .join("cache")
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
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

    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
                    .join("AppData")
                    .join("Roaming")
            })
            .join("RustZone")
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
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

    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};

        let mut raw_ptr: *mut u16 = std::ptr::null_mut();
        let hr = unsafe {
            SHGetKnownFolderPath(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut raw_ptr)
        };
        if hr == 0 && !raw_ptr.is_null() {
            let mut len = 0usize;
            unsafe {
                while *raw_ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(raw_ptr, len);
                let path = PathBuf::from(OsString::from_wide(slice));
                CoTaskMemFree(raw_ptr as *const _);
                return path.join("LearningZone");
            }
        }
        return PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
            .join("Downloads")
            .join("LearningZone");
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
    if let Some(dir) = std::env::var_os("XDG_DOWNLOAD_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir).join("LearningZone");
    }

    #[cfg(all(not(target_os = "android"), not(target_os = "windows")))]
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Downloads")
        .join("LearningZone")
}
