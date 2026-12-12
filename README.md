# RustZone

A native DMU LearningZone client for students and lecturers, built in Rust with
the Rune UI toolkit. All course cards,
thumbnails, modules, resources, deadlines, announcements, activity feeds,
assignments, and grades come from your signed-in LearningZone account. Normal operation uses no sample data. A debug-only lecturer UI preview is described below.

The interface follows the active Omarchy palette, system monospace and prose
fonts, and Hyprland corner radius, with a built-in Settings modal for theme
overrides, font sizing, notification toggles, and storage management.
**Settings → Appearance → App zoom** scales the entire interface from 50% to
250% and includes a reset to 100%. RustZone
watches Omarchy's theme file for live updates without spawning idle background
processes or modifying desktop configuration.

## Course tools

Select **Tools** in the floating course bar or press `6`. Discussions supports
reading topics and posting named replies. Groups lists visible members and lets
you confirm enrolment where the server offers it. Course updates shows
Brightspace counts such as unread feedback. Checklists and surveys are read-only.
Choose an assignment under Rubrics to see its criteria and levels.

Quiz attempts support independent text blanks and select controls for matching
and ordering. The exact controls depend on the HTML served by your institution.

Teaching accounts also get gradebook items with class grades and per-item CSV
export, plus quiz questions, attempt summaries and special access. Existing quiz
prompts and points can be edited on supported servers. Fill-in-the-blank prompts
retain their original structure. Special access supports individual time limits.

The top-bar bell shows recent Activity Feed posts, announcements and feedback.
Select the award icon to filter for grades and feedback. Posts open the module’s
Activity tab and scores open Grades. Read status is local. RustZone uses grade
modification or release dates when available, otherwise it shows the time it
detected a change. Existing undated scores appear without a timestamp.
Click outside the panel or press Escape to close it.

On Linux, RustZone uses a separate WebKit window for hosted Panopto recordings
and Brightspace actions. Install Python 3, PyGObject and WebKitGTK 4.1 to use it.
Other platforms and installations without WebKit use the browser. Panopto may
require a separate sign-in.

- Use Post or the comment icon in Activity to open the course feed.
- After creating an assignment or while editing one, choose Attach brief,
  then edit the assignment in Brightspace to upload the file.
- Use the edit icon beside a completed quiz attempt to open Manage Quizzes.
  Select Grade and the indicated learner and attempt.

Check the selected item and finish each action in Brightspace. Refresh RustZone
after saving.

## Optional desktop configuration

The default is DMU. For another institution, use its HTTPS Brightspace origin,
the sign-in path on that origin and the institution's Activity Feed region.

```sh
RUSTZONE_BASE=https://courses.example.edu RUSTZONE_SSO_PATH=/d2l/home RUSTZONE_ACTIVITY_REGION=eu-west-1 cargo run
```

Each non-default host has separate session, cache and browser profile directories.
Sign in interactively. Saved DMU credentials and DMU autofill are disabled for
other hosts. Only use a cookie file issued for the configured institution.

Set `RUSTZONE_STUDY_DIR` to an absolute path in a private synced folder to store
Markdown notes, lecturer drafts and completion marks under `RustZone/<host>`.
Your own sync provider transfers those files. Use separate folders for separate
accounts. Existing local notes and drafts stay in their original location.
Completion marks load on startup. Avoid simultaneous edits across devices.
Paths to attached files in drafts still refer to the original device.
File-read updates that fail are queued locally and retried on refresh for the
same learner. Publishing, quiz submission and grading are never queued.

## Run & Install

```sh
bin/build
bin/run
```

The scripts build and run the optimized **release** profile. For development,
`cargo run` uses the development profile with optimized UI, text, and layout engines and
app debug checks enabled. The first run rebuilds the engine; subsequent app
changes use the usual incremental development build.

Cached course cards appear before course metadata loads. RustZone loads the
visible courses first and checks saved credentials when sign-in needs them.
To print startup timings in milliseconds, run

```sh
RUSTZONE_STARTUP_TIMING=1 cargo run
```

The first UI timing measures construction of the interface, before compositor
presentation. Background loading is reported separately. On Linux, run
`bin/benchmark --runs 4` to exercise the dashboard with an isolated sample
profile. See the [performance checks](PERFORMANCE.md) for the measurements,
cache windows and memory budgets.

- `bin/install` builds and installs the binary, icon and **LearningZone**
  launcher entry under `~/.local`.
- On Arch Linux / Omarchy, install the prebuilt [`rustzone-bin`](https://aur.archlinux.org/packages/rustzone-bin)
  package from the AUR, or build from the included `packaging/PKGBUILD`:
  ```sh
  cd packaging && makepkg -si
  ```

### Microsoft Store MSIX

For an existing free Store listing, CI can submit the Windows package for
certification after the GitHub release succeeds. Blacksmith builds the MSIX.
A separate GitHub-hosted Windows job downloads the artifact from the same run.

1. Follow [Microsoft's Partner Center setup](https://learn.microsoft.com/en-us/windows/apps/publish/msstore-dev-cli/github-actions).
   Associate your Entra tenant, register an app, then add it under Partner Center
   **Account settings → User management → Microsoft Entra applications** with
   the Manager role.
2. Create the GitHub Actions environment `microsoft-store` under **Settings →
   Environments**. Restrict deployments to selected tags matching `v*`.
   Add these environment secrets.

   | Secret | Value |
   | --- | --- |
   | `MSSTORE_TENANT_ID` | Entra directory (tenant) ID |
   | `MSSTORE_CLIENT_ID` | Entra application (client) ID |
   | `MSSTORE_CLIENT_SECRET` | Client secret value from Certificates & secrets |
   | `MSSTORE_SELLER_ID` | Partner Center seller ID under Account settings → Legal info → Developer |

3. To enable submissions, set the **repository variable** `MSSTORE_PRODUCT_ID`
   under **Settings → Secrets and variables → Actions → Variables** to RustZone's
   Store ID from Product identity. Remove this variable to disable submissions.

Push a stable `vX.Y.Z` tag matching the Cargo version and higher than the last
Store version. The job submits the MSIX automatically. Check certification
status in Partner Center. Manual workflow runs skip Store submission.

#### Manual packaging

Run the **CI** workflow and download the `rustzone-microsoft-store-x86_64`
artifact from the Windows job. The manifest uses RustZone's registered
[Partner Center](https://partner.microsoft.com/dashboard) product identity.

To build the same package locally on Windows x64 with the Windows SDK installed:

```powershell
cargo build --release --locked
./packaging/msix/package.ps1
```

The script writes an unsigned MSIX to `target/release` and maps Cargo's version to
`major.minor.patch.0`. Upload the MSIX in Partner Center. Microsoft signs the
published package, and packaged installs receive updates through their package
provider. For certification, include a privacy policy URL and give reviewers
working test access to LearningZone in the certification notes. Explain
`runFullTrust` as required to run the native Windows executable.

### Debug lecturer UI preview

```sh
cargo run -- --lecturer-ui
```

Available only in debug builds. This opens sample lecturer screens for creating
items, managing course content, marking assignments, and browsing the classlist.
The preview attaches no live client, disables background requests and publishing,
and keeps draft saves in memory. It does not change your student account or add
any lecturer toggle to normal operation. Release builds reject `--lecturer-ui`.
Do not combine it with login, cookie, or live-data flags.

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

- **Lecturer mode and publishing**:
  - Teaching roles are detected automatically per course from LearningZone's
    enrollment `ClasslistRoleName` and standard LIS roles. Students have no
    lecturer toggle, preview, or authoring controls. Unknown roles retain the
    student interface.
  - Teaching courses add **Create**, **Marking**, and **Classlist**
    to the existing course navigation. These open directly in the course layout.
    Create modules, HTML lessons, assignments, announcements, and quizzes.
  - The quiz builder separates **Details**, **Questions**, **Settings**, and
    **Preview**. A question list supports editing, reordering and deletion.
    Each question type has its own editor: multiple choice, true/false,
    multi-select, short answer, multi-short answer, fill in the blanks, matching,
    ordering, written response, arithmetic, and significant figures.
    Answer choices use separate rows and clickable correct-answer controls.
    Matching pairs, ordered items, accepted answers, formula variables, grading
    rules, hints, feedback, bonus flags and mandatory flags are preserved in drafts.
    Unfinished question editors can be saved and reopened without publishing them.
    Legacy multiple-choice drafts remain compatible.
  - The [Brightspace question API](https://docs.valence.desire2learn.com/res/quiz.html)
    documents create contracts for those eleven quiz types. Text/image information
    blocks can be created in LearningZone; Likert questions are survey-only and
    are not presented as publishable quiz questions here.
  - **Publish to LearningZone** sends authenticated requests to the real course.
    Lessons and modules are visible, assignments accept file submissions,
    announcements are published, and quizzes activate after all questions are added.
    Optional assessment due dates use UTC (`2026-12-18T17:00:00Z`).
  - Quiz question creation requires LearningZone LE API 1.100 or later. Quizzes
    default to one attempt and no time limit. Settings support 1–10 attempts or
    unlimited attempts, an optional time limit, question shuffling, and a UTC due
    date and time. Written responses require manual grading. Assignment and quiz forms accept
    UTC start and end dates and an optional gradebook item ID. Find IDs in
    **Tools → Gradebook**. Quiz auto-export remains off by default.
  - **Content** includes lecturer actions to add lessons and modules, edit items,
    and show or hide them from students. New content can be created hidden.
    Course tools provides assignment, quiz, and news management. Upload PDFs,
    slides, images, and other resources into a module from Add > Files or a
    lesson's Add resources action. Uploads can stay hidden from students. Edit titles,
    descriptions/instructions, due dates, and visibility directly in LearningZone,
    or delete an item after confirmation. Move modules or lessons to the start or end
    of their sibling list, or replace a file topic with a local file up to
    128 MiB. Release conditions can be viewed and removed. Add a topic
    completion prerequisite using its topic ID.
    Updates preserve unedited restrictions, availability, submission rules,
    rich text, and gradebook links, and detect changes made since loading the form.
  - **Marking** loads individual and group submissions, including
    comments and files. Open files in the native viewer or download them, enter
    a numeric score and written feedback, then save draft feedback or publish it
    to the learner. Existing rubric assessments and published status are preserved.
    Anonymous assignment names come from the submissions API rather than the
    classlist. Download all submissions from the assignment list. Existing
    grade symbols, rubric criterion scores and comments can be edited.
    Review the overall grade separately before publishing.
  - **Classlist** shows permitted course member details and supports local search
    by name, role, email, or student ID. Classlists, quizzes, and submissions use
    paginated API requests. All lecturer operations require a detected teaching
    role and the corresponding server permissions.
  - Publishing requires the signed-in user's server permissions. Permission and
    session failures appear in the workspace. Requests are not retried automatically;
    after a connection failure, check LearningZone before trying again. If quiz
    creation partially succeeds, its ID is retained and the app directs you to
    review it in LearningZone instead of creating it again.
  - **Save local draft** / `Ctrl+S` saves private working copies under
    `~/.local/state/rustzone/lecturer-drafts/`, separately by course. Closing keeps
    unsaved text until the app exits; save before quitting. Drafts are saved before
    publishing and retain the returned item ID to prevent publishing them twice.
- **Native Document & Office Viewer (No LibreOffice Required)**:
  - **Pure-Rust Office rendering**: `DOCX` (via WordCraft), `PPTX` (native slide
    cards with embedded images & speaker notes), and `XLSX`/`XLS`/`ODS` (tabbed
    spreadsheets via `calamine`) open instantaneously with selectable, copyable
    text (`Click` / `Shift+Click` / `Ctrl+A` / `Ctrl+C`) and in-document search.
  - **Interactive Selectable PDF Viewer**: crisp streaming page rendering with
    click-and-drag text selection right on the page (`pdftotext -bbox-layout`),
    on-demand page loading beyond 40 pages, **Text View** toggle, zoom controls
    (`Ctrl+±`/`0`), and yellow in-page search highlights (`/` or `Ctrl+F`,
    `Enter`/`n`/`N`).
- **Source files, archives and media**
  - Preview up to 128 KiB of UTF-8 text, code and archive listings. ZIP, TAR
    and TAR.GZ previews have an extract action in the viewer toolbar. Extraction
    accepts regular files up to 512 MiB total and 10,000 entries.
  - Open local MP4, WebM, MP3 and other media in the viewer. Playback
    depends on the platform codecs. Use the ten-second controls to seek.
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
    and an **Events** filter. Calendar items cover the previous 30 days and
    next 365 days. Recurring occurrences require LE 1.94 or newer.
    **Export .ics** writes `~/Downloads/LearningZone/rustzone-deadlines.ics`.
- **Announcements (`A`), Activity Feed (`1`), & All Grades (`G`)**:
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

## Lecturer Attachments

Lecturer feedback supports file attachments through the paperclip control.
Selected files upload when saving or publishing feedback. Draft feedback stays
unpublished while its files are being attached; existing published feedback
retains its published state. Failed attachment attempts are not retried automatically.

Lecturer file pickers also accept drag and drop and Ctrl+V for copied files.
Lesson, module and announcement drafts keep selected files until publication.
Announcements publish after their attachments finish uploading. Assignments use
the calendar and time picker; native assignment attachments are not offered.
