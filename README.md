# RustZone

A native Rust/GPUI student client for DMU LearningZone. All course cards,
thumbnails, modules, resources, deadlines, announcements, activity feeds,
assignments, and grades come from your signed-in LearningZone account. There is
no sample data.

The interface follows the active Omarchy palette, system monospace and prose
fonts, and Hyprland corner radius, with a built-in Settings modal for theme
overrides, UI font scaling (20 px by default), notification toggles, and storage management. It
watches Omarchy's theme file for live updates without spawning idle background
processes or modifying desktop configuration.

## Run & Install

```sh
bin/build
bin/run
```

The scripts build and run the optimized **release** profile. For development,
`cargo run` uses the development profile with optimized UI, text, and layout engines and
app debug checks enabled. The first run rebuilds the engine; subsequent app
changes use the usual incremental development build.

Cached course cards appear without waiting for course metadata or the credential
keyring; those load in the background alongside the live sync. To print startup
timings (milliseconds since process entry) to stderr, run:

```sh
RUSTZONE_STARTUP_TIMING=1 bin/run
```

The first UI timing measures construction of the interface, before compositor
presentation. Background loading is reported separately.

- `bin/install` builds and installs the binary, icon and **LearningZone**
  launcher entry under `~/.local`.
- On Arch Linux / Omarchy, you can also install via the included
  `packaging/PKGBUILD`:
  ```sh
  cd packaging && makepkg -si
  ```

### Sign-in & Session Cookie

RustZone supports **1-click DMU SSO login** (NetIQ Access Manager + Microsoft
Entra ID + MFA):
- Click **Sign in with DMU** (from the key icon in the header, any session error
  banner, or `Ctrl+K`), or run `bin/run --login`.
- RustZone opens a dedicated Chromium popup backed by a private profile
  (`~/.local/state/rustzone/auth-profile`, `0700`), automatically captures live
  LearningZone session cookies once MFA completes, saves them atomically to
  `$XDG_STATE_HOME/rustzone/cookie` (`0600`), and closes the popup.
- Optionally save your DMU credentials in the system Secret Service keyring
  (`secret-tool`) for automatic form fill and silent background session renewal.

Manual **Paste Cookie from Clipboard** and `--cookie PATH` (or legacy
`/tmp/learningzone-cookie.txt`) remain supported as fallbacks.

## Features

- **Native Document & Office Viewer (No LibreOffice Required)**:
  - **Pure-Rust Office rendering**: `DOCX` (via `docx-rs`), `PPTX` (native slide
    cards with embedded images & speaker notes), and `XLSX`/`XLS`/`ODS` (tabbed
    spreadsheets via `calamine`) open instantaneously with selectable, copyable
    text (`Click` / `Shift+Click` / `Ctrl+A` / `Ctrl+C`) and in-document search.
  - **Interactive Selectable PDF Viewer**: crisp streaming page rendering with
    click-and-drag text selection right on the page (`pdftotext -bbox-layout`),
    on-demand page loading beyond 40 pages, **Text View** toggle, zoom controls
    (`Ctrl+±`/`0`), and yellow in-page search highlights (`/` or `Ctrl+F`,
    `Enter`/`n`/`N`).
- **Native HTML Reader**:
  - Toggle between prose sans-serif and monospace fonts, plus zoom (`Ctrl+±`/`0`).
  - Highlighted in-page search (`Enter`/`Shift+Enter`, `n`/`N`), one-click
    **Copy** on code blocks, **Copy page as Markdown**, parallel image fetching,
    Back/Forward history (`Alt+←`/`Alt+→`), per-page scroll memory, and a
    collapsible contents outline.
- **Course Content Views**:
  - **Tree** is the default: a Yazi-style parent/current/preview browser instead of
    the expanded sidebar. Switch to **Overview**, **List**, or **Cards** at any
    time; the choice is saved.
  - Tree provides folder navigation and a preview pane. Select with `j`/`k` or
    arrows, go to the parent with `h`/Left, enter with `l`/Right or `Enter`, and
    toggle completion with `Space`. Double-click opens an item; `Ctrl+B`
    toggles the folders pane. The right pane previews HTML/text, the first three
    PDF or Office pages, and spreadsheet rows. `Enter` opens the full viewer;
    `h` or `Esc` returns to the same folder and selection. `Shift+H` opens home.
- **Course Progress & Study Notes**:
  - Automatic and toggleable completion checkmarks per topic with a course
    progress bar and **Next unread** jump button.
  - Attach local Markdown **Study Notes** (`Ctrl+N`) to any topic, saved under
    `~/.local/state/rustzone/notes/` and searchable from `Ctrl+K`.
- **Native Assignment Viewer & Submission**:
  - View assignment instructions, due dates, past submissions, and instructor
    feedback. Open returned feedback files and links, attach files, write a
    comment, and submit directly to LearningZone.
- **Deadlines & Calendar Export (`D`)**:
  - Grouped by urgency (**Overdue**, **Due within 48h**, **This week**,
    **Upcoming**, **No due date**) with **All / Assignments / Quizzes** filters
    and one-click **Export .ics** to `~/Downloads/LearningZone/deadlines.ics`.
- **Announcements (`A`), Activity Feed (`2`), & All Grades (`G`)**:
  - Global announcements feed with **NEW** badges and "Mark as read", per-course
    Activity Feed, per-course Grade Summary bar, and a cross-course **All Grades**
    view with overall average.
  - Optional desktop notifications (`notify-send`) when new slides, grades, or
    announcements arrive.
- **Organized Downloads, Offline Course Sync & Cache Manager**:
  - Course documents save cleanly to
    `~/Downloads/LearningZone/<Course>/<Module>/<filename>`, tracked in
    `~/.local/state/rustzone/downloads.json`.
  - One-click **Sync Offline** per course (with live progress & cancel) and a
    **Storage & Cache** manager in Settings with automatic LRU preview cache
    eviction and one-click preview cache clearing.
- **Global Quick Jump (`Ctrl+K`)**:
  - Search across all courses, cached resources, saved study notes, and actions.
- **Motion & action icons**:
  - Hover and press feedback, course card fades, view and modal fades,
    animated progress, and loading feedback. Animations stop when
    they settle; loading indicators run only while work is in progress.
  - Icons accompany sign-in, clipboard, font sizing, note saving, storage,
    assignment uploads, and other common actions.

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+K` | Global Quick Jump command palette |
| `/` or `Ctrl+F` | Search current view / find in HTML reader or PDF preview |
| `j` / `k` or `↓` / `↑` | Navigate courses or resources |
| `Enter` | Open selected course or resource; next search match in reader/preview |
| `Shift+Enter` / `n` / `N` | Previous / next search match in reader or PDF preview |
| `[` / `]` | Previous / next item in course (reader & document preview) |
| `Ctrl+N` | Open / edit Study Note for current topic |
| `d` (in files) | Download selected resource |
| `p` | Pin / unpin selected course or resource |
| `1` / `2` / `3` / `4` (in course) | Switch Content / Activity Feed / All Files / Grades tabs |
| `H` / `D` / `A` / `G` | Courses / Deadlines / Announcements / All Grades |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Reader & PDF preview zoom in / out / reset |
| `Alt+←` / `Alt+→` | Reader back / forward link history |
| `Esc` | Close modal/lightbox/reader/preview, clear search, or return home |
| `Ctrl+W` / `Ctrl+U` / `Ctrl+V` | Delete word / clear / paste in search & notes |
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

## Dependency Compatibility

`vendor/xattr` preserves xattr 0.2.3 and its upstream licenses with a small Linux
compatibility patch: use `ENODATA` instead of the removed libc `ENOATTR` alias.
GPUI 0.2.2 depends on this version through `zed-async-tar`.
