# RustZone

A native Rust/GPUI student client for DMU LearningZone. All course cards,
thumbnails, modules, resources, deadlines, announcements and grades come from
your signed-in LearningZone account. There is no sample data.

The interface follows the active Omarchy palette, system monospace and prose
fonts, and Hyprland corner radius. It watches Omarchy's theme file for changes
without spawning idle background processes or modifying desktop configuration.

Navigation and resource actions use SVG icons with hover labels.
Course navigation keeps a fixed header and a collapsible folder tree.
Mouse-wheel scrolling eases at the display's frame rate across courses, folders,
resources, feeds and HTML pages. Precise trackpad input keeps its native movement.

## Run

```sh
bin/build
bin/run
```

The scripts build and run the optimized **release** profile. For development,
`cargo run` uses Rust's slower debug profile.

`bin/install` builds and installs the binary, icon and **LearningZone** launcher
entry under `~/.local`. Run it again after updating the source.

### Sign-in & session cookie

RustZone supports **1-click DMU SSO login** (NetIQ Access Manager + Microsoft
Entra ID + MFA):
- Click **Sign in with DMU** (from the key icon in the sidebar, any session
  error banner, or `Ctrl+K`), or run `bin/run --login`.
- RustZone opens a dedicated Chromium popup window backed by a private profile
  (`~/.local/state/rustzone/auth-profile`, `0700`), automatically captures the
  live LearningZone session cookies once MFA completes, saves them atomically
  to `$XDG_STATE_HOME/rustzone/cookie` (`0600`), and closes the popup.
- Checking **"Stay signed in"** in Microsoft lets RustZone renew expired
  Brightspace sessions **silently in the background** without popping up a window.

Manual **Paste Cookie from Clipboard** and `--cookie PATH` (or legacy
`/tmp/learningzone-cookie.txt`) remain supported as fallbacks.

## Features

- **Organized Downloads & Offline Mode**: Course documents (`PDF`, `PPTX`, `ZIP`, etc.) save cleanly to `~/Downloads/LearningZone/<Course>/<Module>/<filename>`, tracked via `~/.local/state/rustzone/downloads.json`. Thumbnails, HTML reader pages, and API metadata stay in `$XDG_CACHE_HOME/rustzone` for instant startup and offline browsing.
- **Deadlines & Assessments (`D`)**: Unified view of assignments and quizzes
  across active courses with due dates and one-click links.
- **Announcements (`A`)**: Global announcements feed and per-course Announcements
  tab; clicking any post opens its full HTML body in the native reader.
- **Grades (`3` inside a course)**: Read-only course grade overview with
  color-coded scores and instructor comments.
- **Global Quick Jump (`Ctrl+K`)**: Command palette to search across all courses,
  cached resources and actions from anywhere.
- **Pinning & Recent items**: Star courses or resources to pin them to the top;
  recently opened items appear in a "Continue where you left off" strip on the
  dashboard.
- **Concurrent & bulk downloads**: Download multiple files in parallel, save an
  entire module with **Download all**, and see `OFFLINE` badges on cached files.
- **Native HTML reader**:
  - Toggle between prose sans-serif and monospace fonts, plus zoom (`Ctrl+±`/`0`).
  - Highlighted in-page search with next/previous match (`Enter`/`Shift+Enter`, `n`/`N`).
  - One-click **Copy** button on code blocks.
  - Parallel image fetching and click-to-zoom lightbox.
  - Back/Forward link history (`Alt+←`/`Alt+→`) and per-page scroll memory.
  - Collapsible contents outline (`book` icon).

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+K` | Global Quick Jump command palette |
| `/` or `Ctrl+F` | Search current view / find in page |
| `j` / `k` or `↓` / `↑` | Navigate courses or resources |
| `Enter` | Open selected course or resource; next search match in reader |
| `Shift+Enter` / `n` / `N` | Previous / next search match in reader |
| `d` (in resources) | Download selected resource |
| `p` | Pin / unpin selected course or resource |
| `1` / `2` / `3` (in course) | Switch Resources / Announcements / Grades tabs |
| `H` / `D` / `A` | Courses / Deadlines / Announcements |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Reader zoom in / out / reset |
| `Alt+←` / `Alt+→` | Reader back / forward link history |
| `Esc` | Close modal/lightbox/reader, clear search, or return home |
| `Ctrl+W` / `Ctrl+U` / `Ctrl+V` | Delete word / clear / paste in search |
| `Ctrl+R` | Reload session and live data |
| `?` | Toggle shortcuts |
| `Q` | Quit |

## Verify

```sh
bin/test
bin/run --check --json
bin/run --download-check --json
bin/run --html-check --json
bin/run --course COURSE_ID --benchmark-frames
bin/run --course COURSE_ID --page TOPIC_ID --scroll-check
```

## Dependency compatibility

`vendor/xattr` preserves xattr 0.2.3 and its upstream licenses with a small Linux
compatibility patch: use `ENODATA` instead of the removed libc `ENOATTR` alias.
GPUI 0.2.2 depends on this version through `zed-async-tar`.
