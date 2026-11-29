use crate::{api::BASE, cache};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use url::Url;

pub fn auth_profile_dir() -> PathBuf {
    cache::state_dir().join("auth-profile")
}

pub fn has_saved_profile() -> bool {
    auth_profile_dir().is_dir()
}

pub fn clear_saved_profile() -> Result<()> {
    let dir = auth_profile_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

pub fn find_chromium() -> Option<PathBuf> {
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

/// Launches Chromium against LearningZone SSO (`idpedir.dmu.ac.uk` + Microsoft Entra ID + MFA),
/// watches localhost CDP for live Brightspace session cookies, validates them, saves them atomically
/// to `cookie_file` (`0600`), and cleanly closes the Chromium window so Microsoft "Stay signed in"
/// persists in `auth-profile`.
///
/// When `silent` is true, runs `--headless=new` for up to 12 seconds to attempt automatic token
/// renewal without showing a window. Returns `Ok(true)` if fresh cookies were captured, `Ok(false)`
/// if silent re-auth needed interactive login.
pub fn browser_login(cookie_file: &Path, silent: bool) -> Result<bool> {
    let browser = find_chromium().context(
        "No Chromium-based browser found (chromium, google-chrome, brave). Use Paste Cookie instead.",
    )?;
    let profile = auth_profile_dir();
    if silent && !profile.is_dir() {
        return Ok(false);
    }
    crate::api::private_dir(&profile)?;

    let port = pick_free_port()?;
    let login_url = format!("{BASE}/d2l/home");

    let mut cmd = Command::new(&browser);
    cmd.arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("--remote-debugging-port={port}"))
        .arg("--remote-debugging-address=127.0.0.1")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-default-apps")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if silent {
        cmd.arg("--headless=new")
            .arg("--user-agent=Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36")
            .arg(&login_url);
    } else {
        cmd.arg(format!("--app={login_url}"))
            .arg("--window-size=540,760")
            .arg("--class=rustzone-auth");
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to launch {}", browser.display()))?;

    let result = monitor_cdp_for_cookies(&mut child, port, cookie_file, silent);
    shutdown_browser(&mut child, port);
    result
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
struct CdpCookie {
    name: String,
    value: String,
    domain: String,
}

fn monitor_cdp_for_cookies(
    child: &mut Child,
    port: u16,
    cookie_file: &Path,
    silent: bool,
) -> Result<bool> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .http_status_as_error(false)
        .build()
        .into();

    let version_url = format!("http://127.0.0.1:{port}/json/version");
    let start = Instant::now();
    let ws_url = loop {
        if let Some(status) = child.try_wait()? {
            if silent {
                return Ok(false);
            }
            bail!("Sign-in window closed before login completed (exit {status}).");
        }
        if start.elapsed() > Duration::from_secs(12) {
            if silent {
                return Ok(false);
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
        Duration::from_secs(18)
    } else {
        Duration::from_secs(300)
    };
    let poll_start = Instant::now();
    let mut req_id = 1u64;
    let mut last_tested_cookie = String::new();

    loop {
        if child.try_wait()?.is_some() {
            if silent {
                return Ok(false);
            }
            bail!("Sign-in window was closed before login finished.");
        }
        if poll_start.elapsed() > timeout {
            if silent {
                return Ok(false);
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
                    return Ok(true);
                }
            }
        } else {
            // Reconnect once if socket hiccuped; if child exited, next loop catches it.
            if let Ok(reconnected) = CdpSocket::connect(&ws_url) {
                ws = reconnected;
            }
        }

        std::thread::sleep(Duration::from_millis(500));
    }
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

    fn call(&mut self, req_id: &mut u64, method: &str) -> Result<serde_json::Value> {
        let id = *req_id;
        *req_id += 1;
        let payload = serde_json::json!({"id": id, "method": method}).to_string();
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

    fn get_cookies(&mut self, req_id: &mut u64) -> Result<Vec<CdpCookie>> {
        let val = self.call(req_id, "Storage.getCookies")?;
        let cookies = val
            .get("result")
            .and_then(|r| r.get("cookies"))
            .cloned()
            .unwrap_or(serde_json::Value::Array(vec![]));
        Ok(serde_json::from_value(cookies)?)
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
}
