use crate::{api::BASE, cache};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use url::Url;

const KEYRING_APP: &str = "rustzone";
const KEYRING_KIND: &str = "dmu-credentials";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginOutcome {
    /// Captured fresh verified LearningZone session cookies.
    SignedIn,
    /// Silent re-auth needed interactive user input (e.g. MFA or no saved credentials).
    NeedsInteractive,
    /// Saved DMU credentials were rejected by `idpedir.dmu.ac.uk`.
    InvalidCredentials,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedCredentials {
    pub username: String,
    pub password: String,
}

pub fn auth_profile_dir() -> PathBuf {
    cache::state_dir().join("auth-profile")
}

pub fn has_saved_profile() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::android_bridge::has_webview_profile()
    }
    #[cfg(not(target_os = "android"))]
    {
        auth_profile_dir().is_dir()
    }
}

pub fn clear_saved_profile() -> Result<()> {
    cleanup_stale_auth_browsers(&auth_profile_dir());
    let dir = auth_profile_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

#[cfg(all(
    not(target_os = "macos"),
    not(target_os = "android"),
    not(target_os = "windows")
))]
pub fn find_secret_tool() -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("secret-tool");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let fixed = PathBuf::from("/usr/bin/secret-tool");
    fixed.is_file().then_some(fixed)
}

#[cfg(target_os = "macos")]
fn find_security_tool() -> Option<PathBuf> {
    let fixed = PathBuf::from("/usr/bin/security");
    fixed.is_file().then_some(fixed)
}

pub fn keyring_available() -> bool {
    #[cfg(target_os = "android")]
    {
        true
    }
    #[cfg(target_os = "macos")]
    {
        find_security_tool().is_some()
    }
    #[cfg(target_os = "windows")]
    {
        true
    }
    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
    {
        find_secret_tool().is_some()
    }
}

#[cfg(target_os = "windows")]
fn win_cred_target() -> Vec<u16> {
    format!("{KEYRING_APP}:{KEYRING_KIND}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(any(target_os = "macos", test))]
fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(any(target_os = "macos", test))]
fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim();
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    for pair in bytes.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

/// Stores DMU credentials in the system keyring (`secret-tool` on Linux, Keychain `security` on macOS).
/// The secret is passed on stdin and never appears on the command line.
pub fn save_credentials(username: &str, password: &str) -> Result<()> {
    let username = username.trim();
    ensure!(!username.is_empty(), "DMU username cannot be empty.");
    ensure!(!password.is_empty(), "DMU password cannot be empty.");
    let payload = serde_json::to_string(&SavedCredentials {
        username: username.to_owned(),
        password: password.to_owned(),
    })?;

    #[cfg(target_os = "android")]
    {
        crate::android_bridge::save_credentials(&payload)
    }

    #[cfg(target_os = "macos")]
    {
        let tool = find_security_tool()
            .context("`/usr/bin/security` is not available; cannot access macOS Keychain.")?;
        let hex_payload = hex_encode(payload.as_bytes());
        let mut child = Command::new(tool)
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to run macOS security tool")?;
        if let Some(mut stdin) = child.stdin.take() {
            writeln!(
                stdin,
                "add-generic-password -U -a {KEYRING_KIND} -s {KEYRING_APP} -l \"RustZone DMU LearningZone\" -X {hex_payload}"
            )?;
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!(
                "Failed to save credentials to macOS Keychain: {}",
                stderr.trim()
            );
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
        };
        let mut target = win_cred_target();
        let mut user: Vec<u16> = username.encode_utf16().chain(std::iter::once(0)).collect();
        let mut blob = payload.into_bytes();
        let cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: windows_sys::Win32::Foundation::FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: user.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&cred, 0) };
        ensure!(
            ok != 0,
            "Failed to save credentials to Windows Credential Manager."
        );
        Ok(())
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
    {
        let tool = find_secret_tool()
            .context("`secret-tool` is not installed; cannot access the system keyring.")?;
        let mut child = Command::new(tool)
            .args([
                "store",
                "--label=RustZone DMU LearningZone",
                "app",
                KEYRING_APP,
                "kind",
                KEYRING_KIND,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to run secret-tool")?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(payload.as_bytes())?;
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!(
                "Failed to save credentials to system keyring: {}",
                stderr.trim()
            );
        }
        Ok(())
    }
}

pub fn load_credentials() -> Option<SavedCredentials> {
    #[cfg(target_os = "android")]
    {
        let raw = crate::android_bridge::load_credentials()?;
        let creds: SavedCredentials = serde_json::from_str(&raw).ok()?;
        (!creds.username.trim().is_empty() && !creds.password.is_empty()).then_some(creds)
    }

    #[cfg(target_os = "macos")]
    {
        let tool = find_security_tool()?;
        let output = Command::new(tool)
            .args([
                "find-generic-password",
                "-a",
                KEYRING_KIND,
                "-s",
                KEYRING_APP,
                "-w",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let raw = String::from_utf8_lossy(&output.stdout);
        let trimmed = raw.trim();
        let creds: SavedCredentials = serde_json::from_str(trimmed)
            .ok()
            .or_else(|| {
                let decoded = hex_decode(trimmed)?;
                serde_json::from_slice(&decoded).ok()
            })?;
        (!creds.username.trim().is_empty() && !creds.password.is_empty()).then_some(creds)
    }

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Security::Credentials::{
            CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW,
        };
        let target = win_cred_target();
        let mut cred_ptr: *mut CREDENTIALW = std::ptr::null_mut();
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 || cred_ptr.is_null() {
            return None;
        }
        let creds = unsafe {
            let cred = &*cred_ptr;
            let result = if !cred.CredentialBlob.is_null() && cred.CredentialBlobSize > 0 {
                let bytes = std::slice::from_raw_parts(
                    cred.CredentialBlob,
                    cred.CredentialBlobSize as usize,
                );
                serde_json::from_slice::<SavedCredentials>(bytes).ok()
            } else {
                None
            };
            CredFree(cred_ptr as *const _);
            result
        }?;
        (!creds.username.trim().is_empty() && !creds.password.is_empty()).then_some(creds)
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
    {
        let tool = find_secret_tool()?;
        let output = Command::new(tool)
            .args(["lookup", "app", KEYRING_APP, "kind", KEYRING_KIND])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let creds: SavedCredentials = serde_json::from_slice(&output.stdout).ok()?;
        (!creds.username.trim().is_empty() && !creds.password.is_empty()).then_some(creds)
    }
}

pub fn has_saved_credentials() -> bool {
    load_credentials().is_some()
}

pub fn clear_credentials() -> Result<()> {
    #[cfg(target_os = "android")]
    {
        crate::android_bridge::clear_credentials()
    }

    #[cfg(target_os = "macos")]
    {
        let Some(tool) = find_security_tool() else {
            return Ok(());
        };
        let _ = Command::new(tool)
            .args([
                "delete-generic-password",
                "-a",
                KEYRING_KIND,
                "-s",
                KEYRING_APP,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
        let target = win_cred_target();
        unsafe {
            CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0);
        }
        Ok(())
    }

    #[cfg(all(
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "windows")
    ))]
    {
        let Some(tool) = find_secret_tool() else {
            return Ok(());
        };
        let _ = Command::new(tool)
            .args(["clear", "app", KEYRING_APP, "kind", KEYRING_KIND])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        Ok(())
    }
}

pub fn find_chromium() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        return None;
    }

    #[cfg(target_os = "macos")]
    {
        let bundles = [
            "Google Chrome.app/Contents/MacOS/Google Chrome",
            "Brave Browser.app/Contents/MacOS/Brave Browser",
            "Chromium.app/Contents/MacOS/Chromium",
            "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "Vivaldi.app/Contents/MacOS/Vivaldi",
            "Arc.app/Contents/MacOS/Arc",
        ];
        let mut bases = vec![PathBuf::from("/Applications")];
        if let Some(home) = std::env::var_os("HOME") {
            bases.push(PathBuf::from(home).join("Applications"));
        }
        for base in &bases {
            for rel in bundles {
                let candidate = base.join(rel);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let rel_paths = [
            r"Microsoft\Edge\Application\msedge.exe",
            r"Google\Chrome\Application\chrome.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"Vivaldi\Application\vivaldi.exe",
            r"Chromium\Application\chrome.exe",
        ];
        let bases: Vec<PathBuf> = [
            std::env::var_os("ProgramFiles"),
            std::env::var_os("ProgramFiles(x86)"),
            std::env::var_os("LOCALAPPDATA"),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect();
        for rel in rel_paths {
            for base in &bases {
                let candidate = base.join(rel);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        let exe_names = ["msedge.exe", "chrome.exe", "brave.exe", "vivaldi.exe", "chromium.exe"];
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                for name in exe_names {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        return None;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let candidates = [
            "chromium",
            "chromium-browser",
            "google-chrome",
            "google-chrome-stable",
            "brave",
            "vivaldi",
        ];
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                for name in candidates {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        for fixed in [
            "/usr/bin/chromium",
            "/usr/bin/google-chrome",
            "/usr/bin/brave",
        ] {
            let path = PathBuf::from(fixed);
            if path.is_file() {
                return Some(path);
            }
        }
        None
    }
}

fn find_matching_browser_pids(needle: &str, my_pid: u32) -> Vec<u32> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        let mut pids = Vec::new();
        let script = r#"Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($env:RUSTZONE_AUTH_NEEDLE) } | Select-Object -ExpandProperty ProcessId"#;
        if let Ok(output) = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("RUSTZONE_AUTH_NEEDLE", needle)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            && output.status.success()
        {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if let Ok(pid) = line.trim().parse::<u32>()
                    && pid != my_pid
                {
                    pids.push(pid);
                }
            }
        }
        pids
    }

    #[cfg(target_os = "macos")]
    {
        let mut pids = Vec::new();
        if let Ok(output) = Command::new("pgrep")
            .args(["-f", "--", needle])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            && output.status.success()
        {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if let Ok(pid) = line.trim().parse::<u32>()
                    && pid != my_pid
                {
                    pids.push(pid);
                }
            }
        }
        pids
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let mut pids = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(pid_str) = name.to_str() else {
                    continue;
                };
                let Ok(pid) = pid_str.parse::<u32>() else {
                    continue;
                };
                if pid == my_pid {
                    continue;
                }
                let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
                    continue;
                };
                let matches = cmdline
                    .split(|&b| b == 0)
                    .any(|arg| arg == needle.as_bytes());
                if matches {
                    pids.push(pid);
                }
            }
        }
        pids
    }
}

#[cfg(not(target_os = "windows"))]
fn pid_is_alive(pid: u32) -> bool {
    #[cfg(target_os = "macos")]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    #[cfg(not(target_os = "macos"))]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
}

/// Terminates any orphaned Chromium processes still holding `auth-profile` (which otherwise
/// keep `SingletonLock` locked and break all subsequent silent or interactive logins), and
/// clears dangling Singleton lock files.
pub fn cleanup_stale_auth_browsers(profile: &Path) {
    let needle = format!("--user-data-dir={}", profile.display());
    let my_pid = std::process::id();
    let pids = find_matching_browser_pids(&needle, my_pid);

    #[cfg(target_os = "windows")]
    if !pids.is_empty() {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };
        for &pid in &pids {
            unsafe {
                let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !handle.is_null() {
                    TerminateProcess(handle, 1);
                    CloseHandle(handle);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }

    #[cfg(not(target_os = "windows"))]
    if !pids.is_empty() {
        for &pid in &pids {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < deadline {
            if pids.iter().all(|&pid| !pid_is_alive(pid)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        for &pid in &pids {
            if pid_is_alive(pid) {
                let _ = Command::new("kill")
                    .args(["-KILL", &pid.to_string()])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    for lock in ["SingletonLock", "SingletonSocket", "SingletonCookie", "lockfile"] {
        let path = profile.join(lock);
        if path.symlink_metadata().is_ok() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

struct BrowserGuard {
    child: Child,
    port: u16,
    profile: PathBuf,
}

impl Drop for BrowserGuard {
    fn drop(&mut self) {
        shutdown_browser(&mut self.child, self.port);
        cleanup_stale_auth_browsers(&self.profile);
    }
}

/// Launches Chromium against LearningZone SSO (`idpedir.dmu.ac.uk` + Microsoft Entra ID + MFA),
/// watches localhost CDP for live Brightspace session cookies, validates them, saves them atomically
/// to `cookie_file` (`0600`), and cleanly closes the Chromium window so Microsoft "Stay signed in"
/// persists in `auth-profile`.
///
/// If DMU credentials are stored in the system keyring (`secret-tool`), automatically fills
/// `idpedir.dmu.ac.uk` (at most once per attempt to avoid account lockouts) and accepts
/// Microsoft's "Stay signed in?" prompt.
///
/// When `silent` is true, runs `--headless=new` without showing a window and fails fast if
/// interactive input (e.g. MFA) is required.
pub fn browser_login(cookie_file: &Path, silent: bool) -> Result<LoginOutcome> {
    #[cfg(target_os = "android")]
    {
        let login_url = format!("{BASE}/d2l/home");
        if silent {
            if !has_saved_profile() && load_credentials().is_none() {
                return Ok(LoginOutcome::NeedsInteractive);
            }
            match crate::android_bridge::silent_webview_login(&login_url, Duration::from_secs(45))?
            {
                crate::android_bridge::SilentLoginOutcome::Cookie(cookie_header) => {
                    if verify_cookie_live(&cookie_header) {
                        cache::save_cookie_atomic(cookie_file, &cookie_header)?;
                        return Ok(LoginOutcome::SignedIn);
                    }
                    return Ok(LoginOutcome::NeedsInteractive);
                }
                crate::android_bridge::SilentLoginOutcome::InvalidCredentials => {
                    return Ok(LoginOutcome::InvalidCredentials);
                }
                crate::android_bridge::SilentLoginOutcome::NeedsInteractive => {
                    return Ok(LoginOutcome::NeedsInteractive);
                }
            }
        }
        let cookie_header =
            crate::android_bridge::webview_login(&login_url, Duration::from_secs(300))?;
        if !verify_cookie_live(&cookie_header) {
            bail!("Captured Android WebView cookies were not accepted by LearningZone.");
        }
        cache::save_cookie_atomic(cookie_file, &cookie_header)?;
        return Ok(LoginOutcome::SignedIn);
    }

    #[cfg(not(target_os = "android"))]
    {
        let browser = find_chromium().context(
            "No Chromium-based browser found (chromium, google-chrome, brave). Use Paste Cookie instead.",
        )?;
        let profile = auth_profile_dir();
        let creds = load_credentials();
        if silent && !profile.is_dir() && creds.is_none() {
            return Ok(LoginOutcome::NeedsInteractive);
        }
        crate::api::private_dir(&profile)?;
        cleanup_stale_auth_browsers(&profile);

        let port = pick_free_port()?;
        let login_url = format!("{BASE}/d2l/home");

        let mut cmd = Command::new(&browser);
        cmd.arg(format!("--user-data-dir={}", profile.display()))
            .arg(format!("--remote-debugging-port={port}"))
            .arg("--remote-debugging-address=127.0.0.1")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-default-apps")
            .arg("--disable-extensions")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        if silent {
            // Use Chromium's native new headless mode without spoofing a mismatched Chrome version
            // so Microsoft Entra ID persistent session cookies match the interactive profile 1:1.
            cmd.arg("--headless=new")
                .arg("--disable-blink-features=AutomationControlled")
                .arg(&login_url);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
        } else {
            cmd.arg(format!("--app={login_url}"))
                .arg("--window-size=540,760");
            #[cfg(target_os = "linux")]
            cmd.arg("--class=rustzone-auth");
        }

        let child = cmd
            .spawn()
            .with_context(|| format!("Failed to launch {}", browser.display()))?;
        let mut guard = BrowserGuard {
            child,
            port,
            profile,
        };

        monitor_cdp_for_cookies(&mut guard.child, port, cookie_file, silent, creds.as_ref())
    }
}

fn pick_free_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

#[derive(Deserialize)]
struct CdpVersion {
    #[serde(rename = "webSocketDebuggerUrl")]
    ws_url: String,
}

#[derive(Deserialize)]
struct CdpTarget {
    #[serde(rename = "type")]
    target_type: String,
    url: String,
    #[serde(rename = "webSocketDebuggerUrl")]
    ws_url: Option<String>,
}

#[derive(Deserialize)]
struct CdpCookie {
    name: String,
    value: String,
    domain: String,
}

#[derive(Default)]
struct AutofillState {
    clicked_lz_sso: bool,
    submitted_idp: bool,
    submitted_at: Option<Instant>,
    submitted_ms_email: bool,
    submitted_ms_pass: bool,
    clicked_kmsi: bool,
    clicked_account_tile: bool,
    idp_seen_without_creds_at: Option<Instant>,
}

fn dmu_short_username(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed.split('@').next().unwrap_or(trimmed).to_owned()
}

fn dmu_microsoft_upn(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains('@') {
        trimmed.to_owned()
    } else {
        format!("{trimmed}@my365.dmu.ac.uk")
    }
}

enum PageAction {
    Continue,
    NeedsInteractive,
    InvalidCredentials,
}

fn monitor_cdp_for_cookies(
    child: &mut Child,
    port: u16,
    cookie_file: &Path,
    silent: bool,
    creds: Option<&SavedCredentials>,
) -> Result<LoginOutcome> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .http_status_as_error(false)
        .build()
        .into();

    let version_url = format!("http://127.0.0.1:{port}/json/version");
    let list_url = format!("http://127.0.0.1:{port}/json/list");
    let start = Instant::now();
    let ws_url = loop {
        if let Some(status) = child.try_wait()? {
            if silent {
                return Ok(LoginOutcome::NeedsInteractive);
            }
            bail!("Sign-in window closed before login completed (exit {status}).");
        }
        if start.elapsed() > Duration::from_secs(12) {
            if silent {
                return Ok(LoginOutcome::NeedsInteractive);
            }
            bail!("Timed out waiting for the sign-in browser to start.");
        }
        if let Ok(mut resp) = agent.get(&version_url).call()
            && resp.status().as_u16() == 200
            && let Ok(ver) = resp.body_mut().read_json::<CdpVersion>()
        {
            break ver.ws_url;
        }
        std::thread::sleep(Duration::from_millis(150));
    };

    let mut ws = CdpSocket::connect(&ws_url)?;
    let timeout = if silent {
        Duration::from_secs(45)
    } else {
        Duration::from_secs(300)
    };
    let poll_start = Instant::now();
    let mut req_id = 1u64;
    let mut last_tested_cookie = String::new();
    let mut autofill = AutofillState::default();

    // Clear stale Brightspace session cookies on silent re-auth while keeping Microsoft Entra ID
    // and DMU IdP persistent cookies intact so SSO cleanly mints a fresh session.
    if silent {
        let _ = ws.delete_learningzone_session_cookies(&mut req_id);
    }

    loop {
        if child.try_wait()?.is_some() {
            if silent {
                return Ok(LoginOutcome::NeedsInteractive);
            }
            bail!("Sign-in window was closed before login finished.");
        }
        if poll_start.elapsed() > timeout {
            if silent {
                return Ok(LoginOutcome::NeedsInteractive);
            }
            bail!("Sign-in timed out after 5 minutes.");
        }

        if let Ok(cookies) = ws.get_cookies(&mut req_id) {
            if let Some(header) = build_learningzone_cookie_header(&cookies)
                && header != last_tested_cookie
            {
                last_tested_cookie = header.clone();
                if verify_cookie_live(&header) {
                    cache::save_cookie_atomic(cookie_file, &header)?;
                    let _ = ws.close_browser(&mut req_id);
                    return Ok(LoginOutcome::SignedIn);
                }
            }
        } else if let Ok(reconnected) = CdpSocket::connect(&ws_url) {
            ws = reconnected;
        }

        // Inspect active page for DMU IdP autofill, Microsoft KMSI, or fast-fail on MFA.
        if let Ok(mut resp) = agent.get(&list_url).call()
            && resp.status().as_u16() == 200
            && let Ok(targets) = resp.body_mut().read_json::<Vec<CdpTarget>>()
            && let Some(page) = targets
                .into_iter()
                .find(|t| t.target_type == "page" && t.ws_url.is_some())
            && let Some(page_ws_url) = page.ws_url
        {
            match handle_page_step(&page.url, &page_ws_url, silent, creds, &mut autofill) {
                PageAction::Continue => {}
                PageAction::NeedsInteractive => {
                    let _ = ws.close_browser(&mut req_id);
                    return Ok(LoginOutcome::NeedsInteractive);
                }
                PageAction::InvalidCredentials => {
                    let _ = ws.close_browser(&mut req_id);
                    return Ok(LoginOutcome::InvalidCredentials);
                }
            }
        }

        std::thread::sleep(Duration::from_millis(300));
    }
}

fn handle_page_step(
    page_url: &str,
    page_ws_url: &str,
    silent: bool,
    creds: Option<&SavedCredentials>,
    state: &mut AutofillState,
) -> PageAction {
    let Ok(parsed) = Url::parse(page_url) else {
        return PageAction::Continue;
    };
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let path = parsed.path().to_ascii_lowercase();

    // 0. Brightspace login landing page — click SSO link if Brightspace didn't auto-redirect.
    if host == "learningzone.dmu.ac.uk" && path.contains("/d2l/login") && !state.clicked_lz_sso {
        if let Ok(mut page_ws) = CdpSocket::connect(page_ws_url) {
            let mut id = 50u64;
            let js = r#"(() => {
                if (document.readyState === 'loading') return 'loading';
                const link = document.querySelector('a[href*="saml"], a[href*="shibboleth"], a[href*="microsoftonline"], a[href*="idpedir"], .d2l-login-saml a, .d2l-login-saml button');
                if (link) { link.click(); return 'clicked'; }
                return 'none';
            })()"#;
            if let Ok(val) = page_ws.eval_js(&mut id, js)
                && val.as_str() == Some("clicked")
            {
                state.clicked_lz_sso = true;
            }
        }
        return PageAction::Continue;
    }

    if host == "idpedir.dmu.ac.uk" {
        let Ok(mut page_ws) = CdpSocket::connect(page_ws_url) else {
            return PageAction::Continue;
        };
        let mut id = 100u64;

        let Some(creds) = creds else {
            if silent {
                let first = state.idp_seen_without_creds_at.get_or_insert_with(Instant::now);
                if first.elapsed() > Duration::from_millis(1800) {
                    return PageAction::NeedsInteractive;
                }
            }
            return PageAction::Continue;
        };

        if !state.submitted_idp {
            let short_user = dmu_short_username(&creds.username);
            let Ok(user_json) = serde_json::to_string(&short_user) else {
                return PageAction::Continue;
            };
            let Ok(pass_json) = serde_json::to_string(&creds.password) else {
                return PageAction::Continue;
            };
            let js = format!(
                r#"(() => {{
                    if (document.readyState === 'loading') return 'loading';
                    const u = document.querySelector('#Ecom_User_ID, input[name="Ecom_User_ID"]');
                    const p = document.querySelector('#Ecom_Password, input[name="Ecom_Password"]');
                    if (!u || !p) return 'no-form';
                    u.focus();
                    u.value = {user_json};
                    u.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    u.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    p.focus();
                    p.value = {pass_json};
                    p.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    p.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    const btn = document.querySelector('input[type="submit"], button[type="submit"], #loginButton2, .btn-primary');
                    if (btn) {{ btn.click(); return 'submitted'; }}
                    const form = u.form || document.querySelector('#IDPLogin') || document.forms[0];
                    if (form) {{ form.submit(); return 'submitted'; }}
                    return 'no-submit';
                }})()"#
            );
            if let Ok(val) = page_ws.eval_js(&mut id, &js)
                && val.as_str() == Some("submitted")
            {
                state.submitted_idp = true;
                state.submitted_at = Some(Instant::now());
            }
        } else if let Some(at) = state.submitted_at
            && at.elapsed() > Duration::from_secs(5)
        {
            // Still on idpedir.dmu.ac.uk after submitting: only flag invalid credentials when
            // an actual error message is rendered. Never resubmit to avoid locking out the account.
            let js = r#"(() => {
                if (document.readyState === 'loading') return 'waiting';
                const text = (document.body && document.body.innerText || '').toLowerCase();
                const hasError = text.includes('failed') || text.includes('invalid') || text.includes('incorrect') || text.includes('denied') || text.includes('locked');
                const p = document.querySelector('#Ecom_Password, input[name="Ecom_Password"]');
                if (hasError && p) return 'invalid';
                return 'waiting';
            })()"#;
            if silent
                && let Ok(val) = page_ws.eval_js(&mut id, js)
                && val.as_str() == Some("invalid")
            {
                return PageAction::InvalidCredentials;
            }
        }
        return PageAction::Continue;
    }

    if host == "login.microsoftonline.com" {
        let Ok(mut page_ws) = CdpSocket::connect(page_ws_url) else {
            return PageAction::Continue;
        };
        let mut id = 200u64;

        let click_kmsi = !state.clicked_kmsi;
        let click_tile = !state.clicked_account_tile;
        let fill_email = !state.submitted_ms_email && creds.is_some();
        let fill_pass = !state.submitted_ms_pass && creds.is_some();
        let user_hint = creds
            .map(|c| serde_json::to_string(&dmu_short_username(&c.username)).unwrap_or_else(|_| "\"\"".into()))
            .unwrap_or_else(|| "\"\"".into());
        let upn_json = creds
            .map(|c| serde_json::to_string(&dmu_microsoft_upn(&c.username)).unwrap_or_else(|_| "\"\"".into()))
            .unwrap_or_else(|| "\"\"".into());
        let pass_json = creds
            .map(|c| serde_json::to_string(&c.password).unwrap_or_else(|_| "\"\"".into()))
            .unwrap_or_else(|| "\"\"".into());

        let js = format!(
            r#"(() => {{
                if (document.readyState === 'loading') return 'loading';
                const text = (document.body && document.body.innerText || '');
                const lower = text.toLowerCase();

                // 1. "Stay signed in?" (KMSI) prompt — always accept so MFA stays remembered.
                const kmsiBox = document.querySelector('#KmsiCheckboxField');
                const yesBtn = document.querySelector('#idSIButton9');
                if ({click_kmsi} && yesBtn && (kmsiBox || lower.includes('stay signed in'))) {{
                    if (kmsiBox && !kmsiBox.checked) kmsiBox.click();
                    yesBtn.click();
                    return 'kmsi-clicked';
                }}

                // 2. MFA / Authenticator / OTP prompt — requires human approval.
                const mfaEl = document.querySelector('#idDiv_SAOTCAS_Title, #idRichContext_DisplaySign, #idTxtBx_SAOTCC_OTC, #idDiv_SAOTCS_Title');
                if (mfaEl || lower.includes('approve sign in request') || lower.includes('enter code') || lower.includes('verify your identity')) {{
                    return 'mfa';
                }}

                // 3. Account picker tile (match saved username, or auto-pick the sole signed-in account).
                if ({click_tile}) {{
                    const tiles = Array.from(document.querySelectorAll('.table[role="button"], div.tile[data-test-id], [data-test-id]'))
                        .filter(t => t.id !== 'otherTile' && !(t.innerText || '').toLowerCase().includes('use another account') && t.offsetParent !== null);
                    const hint = ({user_hint}).toLowerCase();
                    let match = hint ? tiles.find(t => (t.innerText || '').toLowerCase().includes(hint)) : null;
                    if (!match && tiles.length === 1) {{
                        match = tiles[0];
                    }}
                    if (match) {{ match.click(); return 'tile-clicked'; }}
                }}

                // 4. Microsoft email / UPN input (#i0116)
                if ({fill_email}) {{
                    const email = document.querySelector('#i0116, input[name="loginfmt"]');
                    if (email && email.offsetParent !== null && yesBtn) {{
                        email.focus();
                        email.value = {upn_json};
                        email.dispatchEvent(new Event('input', {{ bubbles: true }}));
                        email.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        yesBtn.click();
                        return 'email-submitted';
                    }}
                }}

                // 5. Microsoft password input (#i0118) if not redirected to idpedir
                if ({fill_pass}) {{
                    const pass = document.querySelector('#i0118, input[name="passwd"]');
                    if (pass && pass.offsetParent !== null && yesBtn) {{
                        pass.focus();
                        pass.value = {pass_json};
                        pass.dispatchEvent(new Event('input', {{ bubbles: true }}));
                        pass.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        yesBtn.click();
                        return 'pass-submitted';
                    }}
                }}

                return 'waiting';
            }})()"#
        );

        if let Ok(val) = page_ws.eval_js(&mut id, &js) {
            match val.as_str() {
                Some("kmsi-clicked") => {
                    state.clicked_kmsi = true;
                }
                Some("tile-clicked") => {
                    state.clicked_account_tile = true;
                }
                Some("email-submitted") => {
                    state.submitted_ms_email = true;
                }
                Some("pass-submitted") => {
                    state.submitted_ms_pass = true;
                }
                Some("mfa") if silent => {
                    return PageAction::NeedsInteractive;
                }
                _ => {}
            }
        }
    }

    PageAction::Continue
}

fn shutdown_browser(child: &mut Child, port: u16) {
    // Give Browser.close a brief moment to flush the persistent profile to disk.
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(2) {
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Try Browser.close over a fresh socket if not already closed.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(500)))
        .http_status_as_error(false)
        .build()
        .into();
    if let Ok(mut resp) = agent.get(&format!("http://127.0.0.1:{port}/json/version")).call()
        && let Ok(ver) = resp.body_mut().read_json::<CdpVersion>()
        && let Ok(mut ws) = CdpSocket::connect(&ver.ws_url)
    {
        let mut id = 9999;
        let _ = ws.close_browser(&mut id);
        std::thread::sleep(Duration::from_millis(400));
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn domain_matches_learningzone(domain: &str) -> bool {
    let d = domain.trim_start_matches('.').to_ascii_lowercase();
    d == "learningzone.dmu.ac.uk" || d == "dmu.ac.uk"
}

fn build_learningzone_cookie_header(cookies: &[CdpCookie]) -> Option<String> {
    let mut relevant: Vec<&CdpCookie> = cookies
        .iter()
        .filter(|c| domain_matches_learningzone(&c.domain) && !c.name.is_empty())
        .collect();
    // Prefer exact host cookies (`learningzone.dmu.ac.uk`) over broader `.dmu.ac.uk` cookies.
    relevant.sort_by_key(|c| c.domain.trim_start_matches('.').eq_ignore_ascii_case("dmu.ac.uk"));
    let mut seen = std::collections::HashSet::new();
    let mut deduped = Vec::new();
    for c in relevant {
        if seen.insert(c.name.as_str()) {
            deduped.push(c);
        }
    }
    let has_session = deduped
        .iter()
        .any(|c| c.name == "d2lSessionVal" || c.name == "d2lSecureSessionVal");
    if !has_session {
        return None;
    }
    let header = deduped
        .iter()
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ");
    (!header.is_empty()).then_some(header)
}

/// Verifies a candidate Cookie header against Brightspace's authenticated LP API.
/// First discovers the tenant's live `lp` version using the candidate cookie, then
/// confirms `whoami` or `myenrollments` returns HTTP 200.
fn verify_cookie_live(cookie_header: &str) -> bool {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Version {
        product_code: String,
        latest_version: String,
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let lp_version = agent
        .get(&format!("{BASE}/d2l/api/versions/"))
        .header("Cookie", cookie_header)
        .header("User-Agent", "RustZone/0.2 (student desktop client)")
        .header("Referer", &format!("{BASE}/d2l/home"))
        .call()
        .ok()
        .filter(|r| r.status().as_u16() == 200)
        .and_then(|mut r| r.body_mut().read_json::<Vec<Version>>().ok())
        .and_then(|vs| {
            vs.into_iter()
                .find(|v| v.product_code == "lp")
                .map(|v| v.latest_version)
        })
        .unwrap_or_else(|| "1.46".into());

    for path in [
        format!("{BASE}/d2l/api/lp/{lp_version}/users/whoami"),
        format!("{BASE}/d2l/api/lp/{lp_version}/enrollments/myenrollments/?orgUnitTypeId=3"),
    ] {
        if let Ok(resp) = agent
            .get(&path)
            .header("Cookie", cookie_header)
            .header("User-Agent", "RustZone/0.2 (student desktop client)")
            .header("Referer", &format!("{BASE}/d2l/home"))
            .call()
            && resp.status().as_u16() == 200
        {
            return true;
        }
    }
    false
}

struct CdpSocket {
    stream: TcpStream,
}

impl CdpSocket {
    fn connect(ws_url: &str) -> Result<Self> {
        let url = Url::parse(ws_url)?;
        let host = url.host_str().context("Missing WS host")?;
        let port = url.port_or_known_default().context("Missing WS port")?;
        let mut path = url.path().to_owned();
        if let Some(q) = url.query() {
            path.push('?');
            path.push_str(q);
        }
        let mut stream = TcpStream::connect((host, port))?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;

        let req = format!(
            "GET {path} HTTP/1.1\r\n\
             Host: {host}:{port}\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Version: 13\r\n\r\n"
        );
        stream.write_all(req.as_bytes())?;
        stream.flush()?;

        let mut header_buf = Vec::with_capacity(512);
        let mut byte = [0u8; 1];
        while !header_buf.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte)?;
            header_buf.push(byte[0]);
            if header_buf.len() > 8192 {
                bail!("CDP WebSocket handshake header too large");
            }
        }
        let header_str = String::from_utf8_lossy(&header_buf);
        if !header_str.starts_with("HTTP/1.1 101") {
            bail!("CDP WebSocket handshake rejected");
        }
        Ok(Self { stream })
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<()> {
        let mask_key: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];
        let mut frame = Vec::with_capacity(14 + payload.len());
        frame.push(0x80 | opcode);
        let len = payload.len();
        if len < 126 {
            frame.push(0x80 | (len as u8));
        } else if len < 65536 {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        frame.extend_from_slice(&mask_key);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask_key[i % 4]);
        }
        self.stream.write_all(&frame)?;
        self.stream.flush()?;
        Ok(())
    }

    fn recv_text(&mut self) -> Result<String> {
        let mut assembled = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            self.stream.read_exact(&mut hdr)?;
            let fin = (hdr[0] & 0x80) != 0;
            let opcode = hdr[0] & 0x0f;
            let masked = (hdr[1] & 0x80) != 0;
            let mut len = (hdr[1] & 0x7f) as u64;
            if len == 126 {
                let mut ext = [0u8; 2];
                self.stream.read_exact(&mut ext)?;
                len = u16::from_be_bytes(ext) as u64;
            } else if len == 127 {
                let mut ext = [0u8; 8];
                self.stream.read_exact(&mut ext)?;
                len = u64::from_be_bytes(ext);
            }
            if len > 16 * 1024 * 1024 {
                bail!("CDP WebSocket frame too large");
            }
            let mask = if masked {
                let mut m = [0u8; 4];
                self.stream.read_exact(&mut m)?;
                Some(m)
            } else {
                None
            };
            let mut payload = vec![0u8; len as usize];
            self.stream.read_exact(&mut payload)?;
            if let Some(m) = mask {
                for (i, b) in payload.iter_mut().enumerate() {
                    *b ^= m[i % 4];
                }
            }
            match opcode {
                0x8 => bail!("CDP WebSocket closed"),
                0x9 => {
                    let _ = self.send_frame(0xA, &payload);
                }
                0xA => {}
                0x1 | 0x0 => {
                    assembled.extend_from_slice(&payload);
                    if fin {
                        return Ok(String::from_utf8(assembled)?);
                    }
                }
                _ => {}
            }
        }
    }

    fn call_with_params(
        &mut self,
        req_id: &mut u64,
        method: &str,
        params: Option<serde_json::Value>,
    ) -> Result<serde_json::Value> {
        let id = *req_id;
        *req_id += 1;
        let payload = match params {
            Some(p) => serde_json::json!({"id": id, "method": method, "params": p}).to_string(),
            None => serde_json::json!({"id": id, "method": method}).to_string(),
        };
        self.send_frame(0x1, payload.as_bytes())?;
        for _ in 0..32 {
            let text = self.recv_text()?;
            let val: serde_json::Value = serde_json::from_str(&text)?;
            if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                return Ok(val);
            }
        }
        bail!("No CDP response for {method}")
    }

    fn call(&mut self, req_id: &mut u64, method: &str) -> Result<serde_json::Value> {
        self.call_with_params(req_id, method, None)
    }

    fn eval_js(&mut self, req_id: &mut u64, expression: &str) -> Result<serde_json::Value> {
        let val = self.call_with_params(
            req_id,
            "Runtime.evaluate",
            Some(serde_json::json!({
                "expression": expression,
                "returnByValue": true
            })),
        )?;
        Ok(val
            .get("result")
            .and_then(|r| r.get("result"))
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(serde_json::Value::Null))
    }

    fn get_cookies(&mut self, req_id: &mut u64) -> Result<Vec<CdpCookie>> {
        let val = self.call(req_id, "Storage.getCookies")?;
        let cookies = val
            .get("result")
            .and_then(|r| r.get("cookies"))
            .cloned()
            .unwrap_or(serde_json::Value::Array(vec![]));
        Ok(serde_json::from_value(cookies)?)
    }

    fn delete_learningzone_session_cookies(&mut self, req_id: &mut u64) -> Result<()> {
        for name in ["d2lSessionVal", "d2lSecureSessionVal"] {
            let _ = self.call_with_params(
                req_id,
                "Network.deleteCookies",
                Some(serde_json::json!({
                    "name": name,
                    "url": "https://learningzone.dmu.ac.uk"
                })),
            );
        }
        Ok(())
    }

    fn close_browser(&mut self, req_id: &mut u64) -> Result<()> {
        let _ = self.call(req_id, "Browser.close");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_formats_learningzone_cookies() {
        let cookies = vec![
            CdpCookie {
                name: "other".into(),
                value: "123".into(),
                domain: "login.microsoftonline.com".into(),
            },
            CdpCookie {
                name: "d2lSessionVal".into(),
                value: "abc".into(),
                domain: "learningzone.dmu.ac.uk".into(),
            },
            CdpCookie {
                name: "d2lSecureSessionVal".into(),
                value: "xyz".into(),
                domain: ".learningzone.dmu.ac.uk".into(),
            },
        ];
        let header = build_learningzone_cookie_header(&cookies).unwrap();
        assert_eq!(header, "d2lSessionVal=abc; d2lSecureSessionVal=xyz");
    }

    #[test]
    fn ignores_cookies_without_d2l_session() {
        let cookies = vec![CdpCookie {
            name: "theme".into(),
            value: "dark".into(),
            domain: "learningzone.dmu.ac.uk".into(),
        }];
        assert!(build_learningzone_cookie_header(&cookies).is_none());
    }

    #[test]
    fn credentials_round_trip_json() {
        let creds = SavedCredentials {
            username: "p1234567".into(),
            password: "s\"ecret\\pass".into(),
        };
        let raw = serde_json::to_string(&creds).unwrap();
        let parsed: SavedCredentials = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.username, "p1234567");
        assert_eq!(parsed.password, "s\"ecret\\pass");
    }

    #[test]
    fn hex_round_trip_credentials() {
        let raw = r#"{"username":"p1234567","password":"s\"ecret\\p@ss 🔑"}"#;
        let encoded = hex_encode(raw.as_bytes());
        assert!(encoded.bytes().all(|b| b.is_ascii_hexdigit()));
        let decoded = hex_decode(&encoded).unwrap();
        assert_eq!(decoded, raw.as_bytes());
    }

    #[test]
    fn normalizes_dmu_short_username_and_microsoft_upn() {
        assert_eq!(dmu_short_username("p1234567"), "p1234567");
        assert_eq!(dmu_short_username(" p1234567@my365.dmu.ac.uk "), "p1234567");
        assert_eq!(dmu_microsoft_upn("p1234567"), "p1234567@my365.dmu.ac.uk");
        assert_eq!(
            dmu_microsoft_upn("p1234567@my365.dmu.ac.uk"),
            "p1234567@my365.dmu.ac.uk"
        );
    }
}
