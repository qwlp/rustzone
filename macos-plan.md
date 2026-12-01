# macOS Port Plan for RustZone

This plan covers porting **RustZone** to macOS while replacing the hard LibreOffice dependency for Word/PowerPoint previews with **embedded pure-Rust PDF export** via [WordCraft](https://github.com/storytold/wordcraft) and [DeckCraft](https://github.com/storytold/deckcraft) (benefiting both macOS and Linux).

The core app (`gpui` Metal backend, `api.rs`, `reader.rs`, `office.rs`, `mupdf` PDF viewer, GPUI text clipboard, `prompt_for_paths`, and `modifiers.platform` shortcuts) is already cross-platform. The work breaks down into five focused phases.

---

## Phase 1: Cross-Platform OS Glue

Centralize Linux-only shell commands behind `#[cfg(target_os = "...")]` helpers (e.g. a small `src/platform.rs` module):

1. **Open URLs & local files (`xdg-open` → `open`)**
   - Replace the 6 direct `xdg-open` calls in:
     - `src/main.rs` (`L1880`, `L2715`, `L2734`, `L2763`, `L3953`)
     - `src/views/assignment.rs` (`L39`)
     - `src/views/preview.rs` (`L276`)
   - Linux: `Command::new("xdg-open").arg(target)`
   - macOS: `Command::new("open").arg(target)`

2. **Copy file to clipboard (`src/views/content.rs:149-170`)**
   - Linux: keep `wl-copy --type text/uri-list` (with optional `xclip` fallback).
   - macOS: use `osascript`:
     ```applescript
     set the clipboard to POSIX file "<escaped_abs_path>"
     ```

3. **Desktop notifications (`src/cache.rs:580-587`)**
   - Linux: keep `notify-send`.
   - macOS: use `osascript -e 'display notification "<body_esc>" with title "RustZone" subtitle "<title_esc>"'`.

4. **Standard directories (`src/cache.rs:14-34, 207-215`)**
   - Linux: keep `$XDG_CACHE_HOME/rustzone`, `$XDG_STATE_HOME/rustzone`, `$XDG_DOWNLOAD_DIR`.
   - macOS: use idiomatic paths:
     - Cache: `~/Library/Caches/rustzone`
     - State / config: `~/Library/Application Support/rustzone`
     - Downloads: `~/Downloads`

---

## Phase 2: macOS Auth, Keyring & Browser SSO (`src/auth.rs`)

1. **System Keyring (`L49-137`)**
   - Linux: keep `secret-tool`.
   - macOS: use the built-in `/usr/bin/security` CLI against the login Keychain:
     - Save: `security add-generic-password -U -a dmu-credentials -s rustzone -w <json>` (pass via stdin/interactive mode or avoid exposing secret in argv if possible, e.g. `security -i` with stdin).
     - Load: `security find-generic-password -a dmu-credentials -s rustzone -w`
     - Clear: `security delete-generic-password -a dmu-credentials -s rustzone`
   - Alternative: adopt the `keyring` crate if `security -i` proves awkward.

2. **Chromium discovery (`L139-169`)**
   - On macOS, check standard `.app` bundle executables before falling back to `PATH`:
     - `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`
     - `/Applications/Brave Browser.app/Contents/MacOS/Brave Browser`
     - `/Applications/Chromium.app/Contents/MacOS/Chromium`
     - `/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge`
     - `/Applications/Vivaldi.app/Contents/MacOS/Vivaldi`
     - `/Applications/Arc.app/Contents/MacOS/Arc`
     - Plus `~/Applications/...` equivalents.

3. **Stale browser cleanup (`L174-240`)**
   - Linux: keep `/proc` scan.
   - macOS: `/proc` does not exist; find matching PIDs with `pgrep -f -- "--user-data-dir=<profile>"` (filtering out `std::process::id()`), send `SIGTERM`, wait up to 1.5s using `kill -0 <pid>`, then `SIGKILL` if still alive, and remove `SingletonLock` / `SingletonSocket` / `SingletonCookie`.

4. **Browser launch flags (`L293-301`)**
   - Update silent `--user-agent` on macOS to a macOS Chrome UA (`Macintosh; Intel Mac OS X 10_15_7`).
   - Guard `--class=rustzone-auth` with `#[cfg(target_os = "linux")]` (X11/Wayland-only flag).

---

## Phase 3: Embedded WordCraft + DeckCraft PDF Export (`src/preview.rs`)

Both `storytold/wordcraft` and `storytold/deckcraft` are MIT/Apache-2.0 licensed, Rust edition 2024 workspaces that cleanly separate their core/PDF library crates (`crates/*`) from their GUI/CLI apps (`apps/*`).

### Target Crates (Headless Only — No GUI, Spellcheck, or MCP)
- **WordCraft** (`.docx`, `.odt`, `.rtf` → PDF):
  - `wordcraft-formats` (or `wordcraft-docx`)
  - `wordcraft-fonts`
  - `wordcraft-layout`
  - `wordcraft-pdf`
- **DeckCraft** (`.pptx`, `.ppt` → PDF):
  - `deckcraft-format` (covers `deckcraft-pptx` + `deckcraft-ppt`)
  - `deckcraft-fonts`
  - `deckcraft-pdf`

### Up-Front Verification Spike (Before Wiring Everything)
1. **Check workspace & `craft-libs` alignment:** Both repos depend on `storytold/craft-libs` via git. Verify that pinned commits of `wordcraft` and `deckcraft` resolve to a compatible `craft-libs` / `krilla` revision without duplicate or conflicting crate versions in `Cargo.lock`.
2. **Audit transitive dependencies:** Run `cargo tree` to confirm `wordcraft-pdf` and `deckcraft-pdf` do **not** pull in `egui`, `eframe`, `wgpu`, audio crates, spellcheck dictionaries, or bundled font blobs.
3. **Measure binary size & build time:**
   - Baseline `target/release/rustzone`: **41 MB**.
   - Target after adding both exporters: **~55–65 MB** (and test `strip = "symbols"` + `lto = "thin"` in `Cargo.toml` `[profile.release]` to keep size tight).
4. **Verify system font discovery:** Confirm `wordcraft-fonts` and `deckcraft-fonts` discover system fonts cleanly on both Linux (`fontconfig`) and macOS (`CoreText` / `/System/Library/Fonts`, `/Library/Fonts`).
5. **Smoke-test real DMU files:** Test a representative set of real LearningZone `.docx`, `.pptx`, and `.ppt` files and compare PDF output against LibreOffice.

### Preview Pipeline (`src/preview.rs`) — Dropping LibreOffice Completely
Replace the `soffice` subprocess path and `LIBREOFFICE_LOCK` in `ensure_pdf_path()` with pure in-process conversion:
1. **`PDF`**: Return `source` directly (unchanged).
2. **`DOCX` / `ODT` / `RTF`**: Convert in-process via `wordcraft` → write atomically to `converted.pdf` in the existing LRU preview cache.
3. **`PPTX` / `PPT`**: Convert in-process via `deckcraft` → write atomically to `converted.pdf`.
4. **Unsupported legacy formats (e.g. legacy binary `DOC`, `ODP`)**: Return a clear message with the existing "Open externally" action (`xdg-open` on Linux, `open` on macOS).
5. **Cleanup**: Remove `LIBREOFFICE_LOCK`, `find_bin(&["soffice", "libreoffice"])`, `lo-profile` / `lo-*` temp dir handling in `src/preview.rs`, and the `libreoffice-fresh` optional dependency in `packaging/PKGBUILD`.

*(Note: Spreadsheets `XLSX`/`XLS`/`ODS` already have native parsing via `calamine` in `src/office.rs`.)*

---

## Phase 4: macOS Theming, Fonts & Window Polish

1. **Fonts & Theme (`src/theme.rs`)**
   - Guard `fc-match`, `hyprctl`, and Omarchy theme file/directory polling with `#[cfg(target_os = "linux")]`.
   - On macOS:
     - Default monospace font: `"SF Mono"` (fallback `"Menlo"`).
     - Default prose font: `".AppleSystemUIFont"` (or `"SF Pro Text"` / `"Helvetica Neue"`).
     - Default corner radius: `8.0` (matching macOS conventions) instead of `0.0`.
     - Optional: detect macOS Light/Dark mode via `defaults read -g AppleInterfaceStyle` and provide clean built-in light & dark default palettes (since Omarchy themes won't exist on macOS).

2. **Window & App Lifecycle (`src/main.rs`)**
   - Verify GPUI `TitlebarOptions` and traffic light spacing on macOS.
   - Wire standard macOS app menu items (`Quit` / `Cmd+Q`, `Hide` / `Cmd+H`, `Close Window` / `Cmd+W`) via `cx.set_menus(...)` and GPUI actions.
   - Verify all keyboard shortcuts work with `Cmd` (`modifiers.platform` is already OR'd with `modifiers.control` at `src/main.rs:2931`).
   - Update UI shortcut hint labels (e.g. `Ctrl+K` → `⌘K` on macOS) where displayed in tooltips/help modals.

3. **Dependencies & Build Check on macOS**
   - Check `vendor/xattr` patch in `Cargo.toml` — ensure it compiles cleanly on macOS (or scope it cleanly; `xattr 0.2` already supports macOS, just verify no Linux-only changes broke Darwin).
   - Verify `mupdf = "0.8"` (`mupdf-sys`) builds cleanly on Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`) with Xcode Command Line Tools.

---

## Phase 5: macOS Packaging & Distribution

1. **App Bundle Script (`bin/bundle-macos`)**
   - Build release binary (`cargo build --release --locked`).
   - Convert `packaging/rustzone.svg` to `RustZone.icns` (via `sips` + `iconutil` or `resvg`).
   - Assemble `target/release/RustZone.app`:
     - `Contents/MacOS/rustzone`
     - `Contents/Resources/RustZone.icns`
     - `Contents/Info.plist` (`CFBundleIdentifier`, `CFBundleName`, `CFBundleIconFile`, `NSHighResolutionCapable = true`, `LSMinimumSystemVersion`).
   - Optional: create a distributable `.dmg` (`hdiutil create`).

2. **Signing & Notarization (for sharing with other Macs)**
   - Local use: `codesign --force --deep --sign - RustZone.app` (ad-hoc sign).
   - Public distribution: Apple Developer ID signing + `xcrun notarytool` notarization so Gatekeeper doesn't block launch.

---

## Verification Checklist

- [ ] `cargo check` and `cargo test` pass on both Linux and macOS (`aarch64-apple-darwin`).
- [ ] `wordcraft` + `deckcraft` PDF conversion works on real `.docx`, `.pptx`, and `.ppt` course files with zero external tools installed.
- [ ] Binary size stays within target (~55–65 MB) with no GUI/font/dictionary bloat from WordCraft/DeckCraft.
- [ ] Interactive and silent SSO login works with Chrome/Brave/Edge on macOS and stores credentials in macOS Keychain.
- [ ] Stale Chromium cleanup works without `/proc`.
- [ ] Opening links/files (`open`), file clipboard copy, and desktop notifications work on macOS.
- [ ] `RustZone.app` launches cleanly from Finder/Spotlight with crisp Retina rendering and working `Cmd` shortcuts.
