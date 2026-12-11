#![allow(dead_code)]

#[cfg(target_os = "android")]
pub mod android_bridge;
mod api;
mod assets;
mod auth;
mod author_quiz;
mod author_resources;
mod attachment_input;
mod cache;
mod cli;
mod context_menu;
mod lecturer;
mod feedback_files;
mod lecturer_api;
mod lecturer_files;
#[cfg(debug_assertions)]
mod lecturer_debug;
mod lecturer_manage;
mod motion;
mod note_editor;
mod office;
mod platform;
mod preview;
mod quiz;
mod reader;
mod reader_ui;
mod scroll;
mod startup;
mod theme;
mod transfer;
mod ui;
mod updater;
mod views;
mod zoom;

use api::{
    ActivityAttachment, ActivityPost, AssignmentDetail, BASE, Client, Course, Deadline, GradeValue,
    Module, NewsItem, Toc, Topic,
};
use rune::{
    AppSpec, Color, Cursor, Cx, El, Image, ImageCache, Key, KeyEvent, LiveText, LoopSpec, Pixels,
    TextEdit, Tx, Waker, col, el, row, text, text_input,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use theme::palette;
use ui::{
    contrast_text, divider_color, font_ui, icon, icon_button, icon_control, kbd, r_md, rgb, tint,
};

pub use note_editor::NoteEditor;

static CLI_OPTIONS: OnceLock<Mutex<Option<cli::CliOptions>>> = OnceLock::new();

fn looks_like_auth_error(error: &str) -> bool {
    error.contains("expired")
        || error.contains("sign-in")
        || error.contains("Cannot read session file")
        || error.contains("denied access")
        || error.contains("Cookie")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Courses,
    Deadlines,
    Announcements,
    Grades,
    Course,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineFilter {
    All,
    Assignments,
    Quizzes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseTab {
    Teaching(lecturer_manage::ManageTab),
    Content,
    Activity,
    Files,
    Quizzes,
    Grades,
}

#[derive(Clone, Debug)]
pub enum PaletteAction {
    View(View),
    Course(u64),
    Topic(u64, u64),
    Refresh,
    BrowserLogin,
    CookieModal,
    Settings,
    Onboarding,
    ToggleProseFont,
}

#[derive(Clone, Debug)]
pub struct PaletteItem {
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub action: PaletteAction,
}

pub struct ResourceRow {
    pub topic: Arc<Topic>,
    pub title: String,
    pub folder: String,
    pub kind: String,
    pub is_cached: bool,
}

#[derive(Clone, Debug)]
pub struct CourseSyncState {
    pub course_id: u64,
    pub completed: usize,
    pub total: usize,
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
}

pub struct AssignmentView {
    pub course_id: u64,
    pub folder_id: u64,
    pub topic: Option<Arc<Topic>>,
    pub detail: Option<AssignmentDetail>,
    pub instructions_doc: Option<Arc<reader::Document>>,
    pub loading: bool,
    pub submitting: bool,
    pub error: Option<String>,
    pub success: Option<String>,
    pub selected_files: Vec<PathBuf>,
    pub show_submission_form: bool,
}

#[derive(Clone, Debug)]
pub struct LoadProgress {
    pub label: String,
    pub detail: Option<String>,
    pub fraction: Option<f32>,
}

fn assessment_progress_reporter(
    nav: u64,
    tx: async_channel::Sender<AppMsg>,
    waker: Option<rune::Waker>,
) -> impl FnMut(&str, usize, usize) {
    move |label, completed, total| {
        let _ = tx.try_send(AppMsg::AssessmentLoadProgress {
            nav,
            progress: LoadProgress {
                label: label.into(),
                detail: Some(format!("{completed} of {total} loading steps complete")),
                fraction: Some(completed as f32 / total.max(1) as f32),
            },
        });
        if let Some(w) = &waker {
            w();
        }
    }
}

pub enum ContentPreview {
    Text(String),
    Pdf {
        pdf_path: PathBuf,
        pages: Vec<(Pixels, f32)>,
        aspects: Vec<f32>,
        total: usize,
        loading_more: bool,
    },
    Workbook(office::NativeOfficeDoc),
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfSelection {
    pub anchor: (usize, usize),
    pub focus: (usize, usize),
    pub dragging: bool,
}

impl PdfSelection {
    pub fn ordered(self) -> ((usize, usize), (usize, usize)) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    pub fn page_range(self, page_ix: usize, word_count: usize) -> Option<(usize, usize)> {
        if word_count == 0 {
            return None;
        }
        let ((sp, sw), (ep, ew)) = self.ordered();
        if page_ix < sp || page_ix > ep {
            return None;
        }
        let start = if page_ix == sp {
            sw.min(word_count - 1)
        } else {
            0
        };
        let end = if page_ix == ep {
            ew.min(word_count - 1)
        } else {
            word_count - 1
        };
        (start <= end).then_some((start, end))
    }
}

struct PdfRenderJob {
    nav: u64,
    pdf_path: PathBuf,
    pages: Vec<usize>,
    target_w: f32,
    zoom_gen: u64,
    render_gen: u64,
    active_gen: Arc<AtomicU64>,
}

struct PdfRenderWorker {
    slot: Arc<(Mutex<Option<PdfRenderJob>>, std::sync::Condvar)>,
}

impl PdfRenderWorker {
    fn new(tx: async_channel::Sender<AppMsg>, waker: Option<Waker>) -> Self {
        let slot: Arc<(Mutex<Option<PdfRenderJob>>, std::sync::Condvar)> =
            Arc::new((Mutex::new(None), std::sync::Condvar::new()));
        let worker_slot = Arc::clone(&slot);
        std::thread::spawn(move || {
            let send = |m: AppMsg| {
                let _ = tx.send_blocking(m);
                if let Some(w) = &waker {
                    w();
                }
            };
            loop {
                let job = {
                    let (lock, cvar) = &*worker_slot;
                    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while guard.is_none() {
                        guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                    guard.take().unwrap()
                };
                if job.active_gen.load(Ordering::Relaxed) != job.render_gen {
                    continue;
                }
                let active_gen = Arc::clone(&job.active_gen);
                let render_gen = job.render_gen;
                let zoom_gen = job.zoom_gen;
                let nav = job.nav;
                let _ = preview::stream_pdf_page_indices(
                    &job.pdf_path,
                    &job.pages,
                    job.target_w,
                    || active_gen.load(Ordering::Relaxed) == render_gen,
                    |ix, px, aspect| {
                        if active_gen.load(Ordering::Relaxed) != render_gen {
                            return false;
                        }
                        send(AppMsg::DocPreviewPage {
                            nav,
                            zoom_gen,
                            page_ix: ix,
                            pixels: px,
                            aspect,
                        });
                        true
                    },
                );
                if active_gen.load(Ordering::Relaxed) == render_gen {
                    send(AppMsg::DocPreviewBatchDone {
                        nav,
                        render_gen,
                        requested_pages: job.pages,
                    });
                }
            }
        });
        Self { slot }
    }

    fn submit(&self, job: PdfRenderJob) {
        let (lock, cvar) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(job);
        cvar.notify_one();
    }

    fn cancel(&self) {
        let (lock, _cvar) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
}

pub struct DocPreview {
    pub topic: Arc<Topic>,
    pub kind: String,
    pub local_path: Option<PathBuf>,
    pub pdf_path: Option<PathBuf>,
    pub office: Option<office::NativeOfficeDoc>,
    pub active_sheet: usize,
    pub text_mode: bool,
    pub page_images: HashMap<usize, Pixels>,
    pub fresh_pages: HashSet<usize>,
    pub in_flight_pages: HashSet<usize>,
    pub failed_attempts: HashMap<usize, u8>,
    pub failed_pages: HashSet<usize>,
    pub loaded_pages: usize,
    pub total_pages: usize,
    pub visible_range: (usize, usize),
    pub desired_range: (usize, usize),
    pub last_scroll_window: Arc<Mutex<(usize, usize)>>,
    pub page_label: LiveText,
    pub scroll_pos: Arc<Mutex<([f32; 2], [f32; 2])>>,
    pub page_texts: Vec<String>,
    pub page_layouts: Vec<preview::PdfPageLayout>,
    pub selection: Option<PdfSelection>,
    pub drag_anchor: Option<(usize, usize)>,
    pub zoom: f32,
    pub zoom_target: f32,
    pub zoom_anchor: Option<(f32, f32)>,
    pub zoom_last_tick: Option<f64>,
    pub zoom_reraster_at: Option<Instant>,
    pub raster_width: f32,
    pub display_scale: f32,
    pub zoom_gen: u64,
    pub render_gen: u64,
    pub active_render_gen: Arc<AtomicU64>,
    pub match_index: usize,
    pub loading: bool,
    pub loading_more: bool,
    pub progress: Option<LoadProgress>,
    pub error: Option<String>,
}

impl DocPreview {
    /// Computes cumulative page bottoms for the current `zoom` and viewport width.
    pub fn compute_page_bottoms(&self, viewport_w: f32) -> Vec<f32> {
        let base_w = viewport_w.max(240.0);
        let page_w = preview::preview_page_width(base_w, self.zoom, self.display_scale);
        let mut bottoms = Vec::with_capacity(self.total_pages);
        let mut y = 0.0f32;
        for ix in 0..self.total_pages {
            let aspect = self.page_layouts.get(ix).map_or(1.414, |l| l.aspect);
            let h = preview::preview_page_height(page_w, aspect, self.display_scale);
            y += h;
            bottoms.push(y);
        }
        bottoms
    }

    /// Recomputes `visible_range`, `desired_range`, `last_scroll_window`, and `page_label`
    /// from the current `scroll_pos` and `zoom`.
    pub fn sync_ranges_from_scroll(&mut self) {
        if self.total_pages == 0 {
            return;
        }
        let Ok(guard) = self.scroll_pos.lock() else {
            return;
        };
        let (offset, viewport) = *guard;
        drop(guard);
        let bottoms = self.compute_page_bottoms(viewport[0]);
        let ((vis_s, vis_e), (des_s, des_e)) =
            preview::compute_visible_and_desired_range(offset[1], viewport[1], &bottoms);
        self.visible_range = (vis_s, vis_e);
        self.desired_range = (des_s, des_e);
        if let Ok(mut g) = self.last_scroll_window.lock() {
            *g = (des_s, des_e);
        }
        let bottom_pad = if cfg!(target_os = "android") {
            64.0
        } else {
            0.0
        };
        let cur_ix = preview::compute_page_indicator(offset[1], viewport[1], bottom_pad, &bottoms);
        self.page_label
            .set(format!("{} / {}", cur_ix + 1, self.total_pages));
    }
}

pub struct CachedCourseHydration {
    pub images: HashMap<u64, PathBuf>,
    pub content: HashMap<u64, Arc<Toc>>,
    pub news: HashMap<u64, Vec<NewsItem>>,
    pub activity: HashMap<u64, Vec<ActivityPost>>,
    pub grades: HashMap<u64, Vec<GradeValue>>,
    pub deadlines: HashMap<u64, Vec<Deadline>>,
    pub has_saved_credentials: bool,
}

pub enum AppMsg {
    StartupCached(Vec<Course>),
    StartupHydrated(CachedCourseHydration),
    CoursesLoaded(Client, Vec<Course>),
    LecturerManaged {
        course_id: u64,
        generation: u64,
        result: Result<lecturer_manage::ManageData, String>,
    },
    LecturerPublished {
        course_id: u64,
        result: Result<lecturer_api::Published, String>,
    },
    CourseDataSynced {
        course_id: u64,
        image: Option<PathBuf>,
        toc: Option<Arc<Toc>>,
        news: Option<Vec<NewsItem>>,
        deadlines: Option<Vec<Deadline>>,
        grades: Option<Vec<GradeValue>>,
    },
    CourseImage(u64, PathBuf),
    ContentLoaded(u64, Arc<Toc>),
    NewsLoaded(u64, Vec<NewsItem>),
    ActivityLoaded(u64, Vec<ActivityPost>),
    GradesLoaded(u64, Vec<GradeValue>),
    DeadlinesLoaded(u64, Vec<Deadline>),
    SilentReauthCheckResult {
        can_reauth: bool,
        original_error: String,
    },
    AuthFinished {
        silent: bool,
        result: Result<auth::LoginOutcome, String>,
    },
    ReaderPageLoaded {
        nav: u64,
        key: String,
        result: Result<Arc<reader::Document>, String>,
    },
    ReaderImageLoaded {
        url: String,
        path: PathBuf,
    },
    DocPreviewProgress {
        nav: u64,
        progress: LoadProgress,
    },
    DocPreviewReady {
        nav: u64,
        local_path: PathBuf,
        pdf_path: Option<PathBuf>,
        office: Option<office::NativeOfficeDoc>,
        total_pages: usize,
        layouts: Vec<preview::PdfPageLayout>,
        error: Option<String>,
    },
    DocPreviewLayoutsReady {
        nav: u64,
        layouts: Vec<preview::PdfPageLayout>,
    },
    DocPreviewPage {
        nav: u64,
        zoom_gen: u64,
        page_ix: usize,
        pixels: Pixels,
        aspect: f32,
    },
    DocPreviewBatchDone {
        nav: u64,
        render_gen: u64,
        requested_pages: Vec<usize>,
    },
    DocPreviewEnsurePages {
        nav: u64,
        vis_start: usize,
        vis_end: usize,
        start: usize,
        end: usize,
    },
    ContentPreviewProgress {
        topic_id: u64,
        progress: LoadProgress,
    },
    ContentPreviewCached {
        topic_id: u64,
        rev: String,
        path: PathBuf,
    },
    ContentPreviewReady {
        topic_id: u64,
        preview: ContentPreview,
    },
    ContentPreviewLoadMore {
        topic_id: u64,
    },
    ContentPreviewMorePages {
        topic_id: u64,
        pages: Vec<(Pixels, f32)>,
        done: bool,
    },
    AssessmentLoadProgress {
        nav: u64,
        progress: LoadProgress,
    },
    AssignmentLoaded {
        nav: u64,
        result: Result<AssignmentDetail, String>,
    },
    AssignmentSubmitted {
        nav: u64,
        course_id: u64,
        folder_id: u64,
        result: Result<(), String>,
    },
    AssignmentSubmissionRefreshed {
        course_id: u64,
        folder_id: u64,
        result: Result<AssignmentDetail, String>,
    },
    QuizSummaryLoaded {
        nav: u64,
        result: Result<quiz::QuizSummary, String>,
    },
    QuizPageLoaded {
        nav: u64,
        result: Result<quiz::QuizPageData, String>,
    },
    QuizSaved {
        nav: u64,
        result: Result<(), String>,
    },
    QuizSubmitted {
        nav: u64,
        result: Result<(), String>,
    },
    CourseQuizzesLoaded {
        course_id: u64,
        items: Vec<quiz::QuizListItem>,
    },
    QuizAttemptResultLoaded {
        nav: u64,
        result: Result<quiz::QuizAttemptResult, String>,
    },
    TopicDownloaded {
        transfer_id: u64,
        topic_id: u64,
        title: String,
        revision: String,
        open: bool,
        reveal: bool,
        result: Result<PathBuf, String>,
    },
    BatchDownloadDone {
        count: usize,
        failed: usize,
    },
    SyncProgress {
        course_id: u64,
        completed: usize,
        total: usize,
        topic_id: Option<(u64, PathBuf, String)>,
    },
    SyncDone {
        course_id: u64,
        completed: usize,
        cancelled: bool,
    },
    UpdateChecked {
        manual: bool,
        result: Result<updater::UpdateCheckResult, String>,
    },
    UpdateProgress(updater::UpdateProgress),
    UpdateInstallFinished(Result<updater::InstallOutcome, String>),
    SettingsInfoLoaded {
        themes: Vec<theme::ThemeEntry>,
        fonts: Option<Vec<String>>,
        cache_stats: cache::CacheStats,
        has_saved_credentials: bool,
    },
    PullRefresh,
    AssignmentFileCached {
        url: String,
        path: PathBuf,
    },
    TransferProgress {
        id: u64,
        downloaded: u64,
        total: Option<u64>,
    },
    TransferFinished {
        id: u64,
        message: String,
    },
    Toast(String),
    Error(String),
}

pub struct DashboardDerived {
    pub rev: u64,
    pub minute: i64,
    pub files_tab: usize,
    pub upcoming_deadlines: Vec<(u64, String, Deadline)>,
    pub recent_graded: Vec<(u64, String, Deadline)>,
    pub recent_uploads: Vec<(u64, String, Arc<Topic>)>,
    pub pinned_files: Vec<(u64, String, Arc<Topic>)>,
    pub recent_news: Vec<(u64, String, NewsItem)>,
}

pub struct RustZone {
    context_menu: Option<context_menu::ContextMenu>,
    pub tx_msg: async_channel::Sender<AppMsg>,
    pub rx_msg: async_channel::Receiver<AppMsg>,
    pub waker: Option<Waker>,
    pub pull_refresh_armed: Arc<std::sync::atomic::AtomicBool>,
    pub image_cache: Option<ImageCache>,
    pub decoded_images: HashMap<PathBuf, Image>,
    pub pending_image_decodes: HashSet<PathBuf>,

    pub cookie_file: PathBuf,
    pub client: Option<Client>,
    pub lecturer: lecturer::Studio,
    pub courses: Vec<Course>,
    pub visible_courses_cache: Vec<Course>,
    pub images: HashMap<u64, PathBuf>,
    pub year: Option<u32>,
    pub view: View,
    ui_zoom: zoom::UiZoom,
    zoom_slider_draft: Option<f32>,
    preview_display: Arc<Mutex<(f32, f32)>>,
    pub course: Option<Course>,
    pub course_tab: CourseTab,
    pub toc: Option<Arc<Toc>>,
    pub content_cache: HashMap<u64, Arc<Toc>>,
    pub news_cache: HashMap<u64, Vec<NewsItem>>,
    pub activity_cache: HashMap<u64, Vec<ActivityPost>>,
    pub grades_cache: HashMap<u64, Vec<GradeValue>>,
    pub deadlines_cache: HashMap<u64, Vec<Deadline>>,
    pub cal_month_offset: i32,
    pub cal_selected_day: Option<(i32, u32, u32)>,

    pub reader: Option<reader_ui::Reader>,
    pub doc_preview: Option<DocPreview>,
    pdf_worker: Option<PdfRenderWorker>,
    pub assessment_load_progress: Option<LoadProgress>,
    pub assignment: Option<AssignmentView>,
    pub quiz: Option<views::quiz::QuizSession>,
    pub quiz_text_edit: TextEdit,
    pub course_quizzes: HashMap<u64, Vec<quiz::QuizListItem>>,
    pub course_quizzes_loading: HashSet<u64>,
    pub reader_history: Vec<Arc<Topic>>,
    pub reader_forward: Vec<Arc<Topic>>,
    pub lightbox_image: Option<(PathBuf, String)>,
    pub page_cache: HashMap<String, Arc<reader::Document>>,
    pub page_images: HashMap<String, PathBuf>,

    pub rows: Vec<ResourceRow>,
    pub expanded: HashSet<u64>,
    pub downloading: HashSet<u64>,
    pub cached_topics: HashSet<u64>,
    pub selected_index: usize,
    pub state: cache::AppState,
    pub downloads: cache::DownloadManifest,
    pub navigation: u64,
    initial_course: Option<u64>,
    initial_page: Option<u64>,

    pub module: Option<u64>,
    pub content_selected: usize,
    pub content_preview_zoom: f32,
    pub content_previews: HashMap<u64, ContentPreview>,
    pub content_preview_pending: HashSet<u64>,
    pub content_preview_progress: HashMap<u64, LoadProgress>,
    pub content_preview_gen: Arc<AtomicU64>,
    pub resource_filter: Option<String>,
    pub resource_filters_open: bool,
    pub available_kinds: Vec<String>,
    pub hidden_html_count: usize,

    pub search_edit: TextEdit,
    pub searching: bool,
    pub palette_open: bool,
    pub palette_edit: TextEdit,
    pub palette_selected: usize,
    pub cookie_modal: bool,
    pub cookie_modal_error: Option<String>,
    pub settings_modal: bool,
    pub settings_tab: usize,
    pub onboarding_open: bool,
    pub onboarding_step: usize,
    pub onboarding_signed_in: bool,
    pub help_open: bool,
    pub cache_stats: cache::CacheStats,
    pub deadline_filter: DeadlineFilter,
    pub news_unread_only: bool,
    pub grades_year: Option<u32>,
    pub dashboard_files_tab: usize,
    pub show_past_deadlines: bool,
    pub show_other_deadlines: bool,
    pub show_course_done_deadlines: bool,

    pub note_editor: Option<NoteEditor>,
    pub note_edit: TextEdit,
    pub assignment_comment_edit: TextEdit,
    pub cred_username_edit: TextEdit,
    pub cred_password_edit: TextEdit,
    pub font_override_edit: TextEdit,

    pub course_sync: Option<CourseSyncState>,
    pub new_topics: HashSet<u64>,
    pub new_announcements: HashSet<u64>,
    pub new_grades: HashSet<(u64, String)>,
    pub available_themes: Vec<theme::ThemeEntry>,
    pub available_fonts: Vec<String>,
    pub font_dropdown_open: bool,
    pub has_saved_credentials: bool,
    pub auth_in_progress: bool,
    silent_reauth_tried: bool,

    pub loading: bool,
    pub offline: bool,
    pub error: Option<String>,
    pub toast: Option<(String, Instant)>,
    transfers: transfer::Transfers,
    pub status_message: Option<String>,
    pub update_available: Option<updater::UpdateInfo>,
    pub update_dismissed: bool,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_progress: Option<updater::UpdateProgress>,
    pub update_status: Option<String>,
    last_theme_poll: f64,
    theme_stamp: theme::ThemeStamp,
    pub started_data_load: bool,
    pub is_demo_scene: bool,
    #[cfg(debug_assertions)]
    pub lecturer_ui: bool,
    pub data_rev: u64,
    pub dashboard_cache: std::cell::RefCell<Option<Arc<DashboardDerived>>>,
}

impl RustZone {
    fn new(options: cli::CliOptions) -> Self {
        Self::from_state(options, cache::AppState::load())
    }

    fn from_state(options: cli::CliOptions, state: cache::AppState) -> Self {
        theme::apply(theme::Theme::load_with_overrides(
            state.theme_override.as_deref(),
            state.ui_font_override.as_deref(),
            state.ui_font_size,
        ));
        let downloads = cache::DownloadManifest::load();
        let (tx_msg, rx_msg) = async_channel::unbounded();
        let available_themes = theme::available_themes();
        let has_cookie = options.cookie.is_file();
        // Avoid synchronous Android Keystore / OS keyring I/O on the UI thread for returning users.
        let has_saved_credentials = if !state.onboarded && !has_cookie {
            auth::has_saved_credentials()
        } else {
            false
        };
        let first_run_onboarding = !state.onboarded && !has_cookie && !has_saved_credentials;

        let mut app = Self {
            context_menu: None,
            tx_msg,
            rx_msg,
            waker: None,
            pull_refresh_armed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            image_cache: None,
            decoded_images: HashMap::new(),
            pending_image_decodes: HashSet::new(),
            cookie_file: options.cookie,
            client: None,
            lecturer: lecturer::Studio::default(),
            courses: Vec::new(),
            visible_courses_cache: Vec::new(),
            images: HashMap::new(),
            year: None,
            view: View::Courses,
            ui_zoom: zoom::UiZoom::new(state.ui_zoom),
            zoom_slider_draft: None,
            preview_display: Arc::new(Mutex::new((1080.0, 1.0))),
            course: None,
            course_tab: CourseTab::Activity,
            toc: None,
            content_cache: HashMap::new(),
            news_cache: HashMap::new(),
            activity_cache: HashMap::new(),
            grades_cache: HashMap::new(),
            deadlines_cache: HashMap::new(),
            cal_month_offset: 0,
            cal_selected_day: None,
            reader: None,
            doc_preview: None,
            pdf_worker: None,
            assessment_load_progress: None,
            assignment: None,
            quiz: None,
            quiz_text_edit: TextEdit::default(),
            course_quizzes: HashMap::new(),
            course_quizzes_loading: HashSet::new(),
            reader_history: Vec::new(),
            reader_forward: Vec::new(),
            lightbox_image: None,
            page_cache: HashMap::new(),
            page_images: HashMap::new(),
            rows: Vec::new(),
            expanded: HashSet::new(),
            downloading: HashSet::new(),
            cached_topics: HashSet::new(),
            selected_index: 0,
            state,
            downloads,
            navigation: 1,
            initial_course: options.initial_course,
            initial_page: options.initial_page,
            module: None,
            content_selected: 0,
            content_preview_zoom: 1.0,
            content_previews: HashMap::new(),
            content_preview_pending: HashSet::new(),
            content_preview_progress: HashMap::new(),
            content_preview_gen: Arc::new(AtomicU64::new(1)),
            resource_filter: None,
            resource_filters_open: false,
            available_kinds: Vec::new(),
            hidden_html_count: 0,
            search_edit: TextEdit::default(),
            searching: false,
            palette_open: false,
            palette_edit: TextEdit::default(),
            palette_selected: 0,
            cookie_modal: false,
            cookie_modal_error: None,
            settings_modal: false,
            settings_tab: 0,
            onboarding_open: options.onboarding || first_run_onboarding,
            onboarding_step: 0,
            onboarding_signed_in: has_cookie,
            help_open: false,
            cache_stats: cache::CacheStats::default(),
            deadline_filter: DeadlineFilter::All,
            news_unread_only: false,
            grades_year: None,
            dashboard_files_tab: 0,
            show_past_deadlines: false,
            show_other_deadlines: false,
            show_course_done_deadlines: false,
            note_editor: None,
            note_edit: TextEdit::default(),
            assignment_comment_edit: TextEdit::default(),
            cred_username_edit: TextEdit::default(),
            cred_password_edit: TextEdit::default(),
            font_override_edit: TextEdit::default(),
            course_sync: None,
            new_topics: HashSet::new(),
            new_announcements: HashSet::new(),
            new_grades: HashSet::new(),
            available_themes,
            available_fonts: Vec::new(),
            font_dropdown_open: false,
            has_saved_credentials,
            auth_in_progress: false,
            silent_reauth_tried: false,
            loading: true,
            offline: false,
            error: None,
            toast: None,
            transfers: transfer::Transfers::default(),
            status_message: None,
            update_available: None,
            update_dismissed: false,
            update_checking: false,
            update_installing: false,
            update_progress: None,
            update_status: None,
            last_theme_poll: 0.0,
            theme_stamp: theme::ThemeStamp::current(&theme::theme_source_path()),
            started_data_load: false,
            is_demo_scene: false,
            #[cfg(debug_assertions)]
            lecturer_ui: false,
            data_rev: 1,
            dashboard_cache: std::cell::RefCell::new(None),
        };

        // Load only the lightweight course list immediately for instant frame 1;
        // per-course metadata (TOC, news, activity, grades, deadlines) and credential status
        // are hydrated asynchronously in `setup()` so the Android UI thread never stalls on startup.
        if let Some(cached) = cache::load_courses() {
            app.courses = cached;
            if app.year.is_none() {
                app.year = app.courses.iter().filter_map(Course::year).max();
            }
            app.rebuild_visible_courses();
        }
        app
    }

    pub fn bump_data_rev(&mut self) {
        self.data_rev = self.data_rev.wrapping_add(1);
    }

    pub fn query(&self) -> &str {
        self.search_edit.text.as_str()
    }

    pub fn palette_query(&self) -> &str {
        self.palette_edit.text.as_str()
    }

    pub fn send_bg(&self, msg: AppMsg) {
        let _ = self.tx_msg.send_blocking(msg);
        if let Some(w) = &self.waker {
            w();
        }
    }

    pub fn spawn_bg(
        &self,
        f: impl FnOnce(async_channel::Sender<AppMsg>, Option<Waker>) + Send + 'static,
    ) {
        #[cfg(debug_assertions)]
        if self.lecturer_ui {
            return;
        }
        let tx = self.tx_msg.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            f(tx, waker);
        });
    }

    pub fn push_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn cached_image(&self, path: &PathBuf) -> Option<&Image> {
        self.decoded_images.get(path)
    }

    pub fn ensure_image_loaded(&mut self, path: PathBuf) {
        self.ensure_image_loaded_sized(path, 512.0);
    }

    pub fn ensure_course_image_loaded(&mut self, path: PathBuf) {
        let max_logical = if cfg!(target_os = "android") {
            160.0
        } else {
            320.0
        };
        self.ensure_image_loaded_sized(path, max_logical);
    }

    pub fn ensure_avatar_loaded(&mut self, path: PathBuf) {
        self.ensure_image_loaded_sized(path, 96.0);
    }

    fn ensure_image_loaded_sized(&mut self, path: PathBuf, max_logical: f32) {
        if self.decoded_images.contains_key(&path) || !path.is_file() {
            return;
        }
        if let Some(cache) = &self.image_cache {
            if self.decoded_images.len() >= 128
                && let Some(evict) = self.decoded_images.keys().next().cloned()
            {
                self.decoded_images.remove(&evict);
            }
            let img = cache.file(&path, max_logical, 2.0);
            if !img.is_ready() {
                self.pending_image_decodes.insert(path.clone());
            }
            self.decoded_images.insert(path, img);
        }
    }

    fn apply_cached_courses(&mut self, courses: Vec<Course>) {
        for c in &courses {
            if let Some(img) = cache::cached_course_image(c.id) {
                self.images.insert(c.id, img);
            }
            if let Some(toc) = cache::load_toc(c.id) {
                self.content_cache.insert(c.id, Arc::new(toc));
            }
            if let Some(news) = cache::load_news(c.id) {
                self.news_cache.insert(c.id, news);
            }
            if let Some(act) = cache::load_activity_feed(c.id) {
                self.activity_cache.insert(c.id, act);
            }
            if let Some(grades) = cache::load_grades(c.id) {
                self.grades_cache.insert(c.id, grades);
            }
            if let Some(deadlines) = cache::load_deadlines(c.id) {
                self.deadlines_cache.insert(c.id, deadlines);
            }
        }
        self.courses = courses;
        if self.year.is_none() {
            self.year = self.courses.iter().filter_map(Course::year).max();
        }
        self.rebuild_visible_courses();
    }

    fn setup(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        self.image_cache = Some(ImageCache::new(waker));
        if !self.is_demo_scene && !self.started_data_load {
            self.started_data_load = true;
            let course_ids: Vec<u64> = self.courses.iter().map(|c| c.id).collect();
            self.spawn_bg(move |tx, waker| {
                let mut hydration = CachedCourseHydration {
                    images: HashMap::new(),
                    content: HashMap::new(),
                    news: HashMap::new(),
                    activity: HashMap::new(),
                    grades: HashMap::new(),
                    deadlines: HashMap::new(),
                    has_saved_credentials: auth::has_saved_credentials(),
                };
                for cid in course_ids {
                    if let Some(img) = cache::cached_course_image(cid) {
                        hydration.images.insert(cid, img);
                    }
                    if let Some(toc) = cache::load_toc(cid) {
                        hydration.content.insert(cid, Arc::new(toc));
                    }
                    if let Some(news) = cache::load_news(cid) {
                        hydration.news.insert(cid, news);
                    }
                    if let Some(act) = cache::load_activity_feed(cid) {
                        hydration.activity.insert(cid, act);
                    }
                    if let Some(grades) = cache::load_grades(cid) {
                        hydration.grades.insert(cid, grades);
                    }
                    if let Some(deadlines) = cache::load_deadlines(cid) {
                        hydration.deadlines.insert(cid, deadlines);
                    }
                }
                let _ = tx.send_blocking(AppMsg::StartupHydrated(hydration));
                if let Some(w) = waker {
                    w();
                }
            });
            self.refresh();
            if self.state.auto_update_check {
                self.check_for_updates(false);
            }
        } else {
            let paths: Vec<PathBuf> = self.images.values().cloned().collect();
            for p in paths {
                self.ensure_course_image_loaded(p);
            }
        }
    }

    pub fn check_for_updates(&mut self, manual: bool) {
        if updater::updates_managed_by_package() || self.update_checking || self.update_installing {
            return;
        }
        self.update_checking = true;
        if manual {
            self.update_status = Some("Checking for updates…".into());
        }
        self.spawn_bg(move |tx, waker| {
            let result = updater::check_for_update().map_err(|e| format!("{e:#}"));
            let _ = tx.send_blocking(AppMsg::UpdateChecked { manual, result });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn install_available_update(&mut self) {
        let Some(info) = self.update_available.clone() else {
            return;
        };
        if self.update_installing {
            return;
        }
        self.update_installing = true;
        self.update_progress = Some(updater::UpdateProgress {
            stage: format!("Preparing v{}…", info.version),
            downloaded: 0,
            total: (info.asset_size > 0).then_some(info.asset_size),
            fraction: Some(0.02),
        });
        self.update_status = Some(format!("Downloading RustZone v{}…", info.version));
        self.spawn_bg(move |tx, waker| {
            let result = updater::download_and_install_with_progress(&info, |progress| {
                let _ = tx.send_blocking(AppMsg::UpdateProgress(progress));
                if let Some(w) = &waker {
                    w();
                }
            })
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send_blocking(AppMsg::UpdateInstallFinished(result));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn toggle_auto_update_check(&mut self) {
        self.state.auto_update_check = !self.state.auto_update_check;
        self.state.save();
    }

    pub fn refresh(&mut self) {
        #[cfg(debug_assertions)]
        if self.lecturer_ui {
            self.push_toast("Lecturer UI preview — live requests are disabled");
            return;
        }
        self.loading = true;
        self.error = None;
        let cookie_file = self.cookie_file.clone();
        self.spawn_bg(move |tx, waker| {
            let send = |m: AppMsg| {
                let _ = tx.send_blocking(m);
                if let Some(w) = &waker {
                    w();
                }
            };
            match Client::connect(&cookie_file) {
                Ok(client) => match client.courses() {
                    Ok(courses) => {
                        cache::save_courses(&courses);
                        let c_clone = client.clone();
                        let list = courses.clone();
                        send(AppMsg::CoursesLoaded(client, courses));
                        // Fetch any uncached course thumbnails first so cards populate immediately
                        // without waiting behind per-course TOC/news/deadlines/grades requests.
                        for course in &list {
                            if !course.image_url.is_empty()
                                && let Ok(path) = c_clone.image(course)
                            {
                                send(AppMsg::CourseImage(course.id, path));
                            }
                        }
                        for course in list {
                            let id = course.id;
                            let image = None;
                            let toc = c_clone.toc(id).ok().map(|t| {
                                cache::save_toc(id, &t);
                                Arc::new(t)
                            });
                            let news = c_clone.news(id).ok().inspect(|n| {
                                cache::save_news(id, n);
                            });
                            let deadlines = {
                                let d = c_clone.deadlines(id);
                                if !d.is_empty() {
                                    cache::save_deadlines(id, &d);
                                    Some(d)
                                } else {
                                    None
                                }
                            };
                            let grades = if course.year().is_some() {
                                c_clone.grades(id).ok().inspect(|g| {
                                    cache::save_grades(id, g);
                                })
                            } else {
                                None
                            };
                            if image.is_some()
                                || toc.is_some()
                                || news.is_some()
                                || deadlines.is_some()
                                || grades.is_some()
                            {
                                send(AppMsg::CourseDataSynced {
                                    course_id: id,
                                    image,
                                    toc,
                                    news,
                                    deadlines,
                                    grades,
                                });
                            }
                        }
                    }
                    Err(e) => send(AppMsg::Error(e.to_string())),
                },
                Err(e) => send(AppMsg::Error(e.to_string())),
            }
        });
    }

    pub fn start_browser_login(&mut self, silent: bool) {
        if self.auth_in_progress {
            return;
        }
        self.auth_in_progress = true;
        self.cookie_modal_error = None;
        self.status_message = Some(if silent {
            "Signing in automatically…".into()
        } else {
            "Opening DMU sign-in browser…".into()
        });
        let cookie_file = self.cookie_file.clone();
        self.spawn_bg(move |tx, waker| {
            let res = auth::browser_login(&cookie_file, silent).map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::AuthFinished {
                silent,
                result: res,
            });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn reload_theme(&mut self) {
        theme::apply(theme::Theme::load_with_overrides(
            self.state.theme_override.as_deref(),
            self.state.ui_font_override.as_deref(),
            self.state.ui_font_size,
        ));
        self.available_themes = theme::available_themes();
    }

    pub fn open_onboarding(&mut self) {
        self.available_themes = theme::available_themes();
        self.has_saved_credentials = auth::has_saved_credentials();
        self.onboarding_signed_in = self.client.is_some() || self.cookie_file.is_file();
        self.onboarding_step = 0;
        self.onboarding_open = true;
        self.settings_modal = false;
        self.palette_open = false;
        self.cookie_modal = false;
        self.help_open = false;
    }

    pub fn finish_onboarding(&mut self) {
        self.onboarding_open = false;
        self.state.onboarded = true;
        self.state.save();
        self.push_toast("Welcome to RustZone");
        self.refresh();
    }

    pub fn save_onboarding_credentials(&mut self) {
        let user = self.cred_username_edit.text.trim().to_owned();
        let pass = self.cred_password_edit.text.clone();
        if user.is_empty() || pass.is_empty() {
            self.push_toast("Enter both username and password");
            return;
        }
        match auth::save_credentials(&user, &pass) {
            Ok(()) => {
                self.has_saved_credentials = true;
                self.cred_password_edit.clear();
                self.silent_reauth_tried = false;
                self.push_toast("Credentials saved to system keyring");
                self.onboarding_step = 3;
            }
            Err(e) => {
                self.push_toast(format!("Could not save credentials: {e}"));
            }
        }
    }

    pub fn open_settings(&mut self) {
        self.zoom_slider_draft = None;
        self.font_dropdown_open = false;
        self.font_override_edit.clear();
        self.settings_modal = true;
        self.palette_open = false;
        self.cookie_modal = false;
        self.help_open = false;
        let need_fonts = self.available_fonts.is_empty();
        self.spawn_bg(move |tx, waker| {
            let themes = theme::available_themes();
            let fonts = if need_fonts {
                Some(theme::available_fonts())
            } else {
                None
            };
            let cache_stats = cache::cache_stats();
            let has_saved_credentials = auth::has_saved_credentials();
            let _ = tx.send_blocking(AppMsg::SettingsInfoLoaded {
                themes,
                fonts,
                cache_stats,
                has_saved_credentials,
            });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn set_theme_override(&mut self, name: Option<String>) {
        self.state.theme_override = name;
        self.state.save();
        self.reload_theme();
    }

    pub fn set_ui_font_override(&mut self, font: Option<String>) {
        let cleaned = font.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        self.font_dropdown_open = false;
        self.font_override_edit.clear();
        self.state.ui_font_override = cleaned;
        self.state.save();
        self.reload_theme();
    }

    pub fn apply_custom_font_override(&mut self) {
        let text = self.font_override_edit.text.trim().to_owned();
        if text.is_empty() {
            self.set_ui_font_override(None);
            self.push_toast("Reset interface font to system default");
        } else {
            self.set_ui_font_override(Some(text.clone()));
            self.push_toast(format!("Interface font set to {text}"));
        }
    }

    pub fn adjust_ui_font_size(&mut self, delta: f32) {
        let cur = self.state.ui_font_size.unwrap_or(palette().font_size);
        let next = (cur + delta).clamp(11.0, 22.0);
        self.state.ui_font_size = Some(next);
        self.state.save();
        self.reload_theme();
    }

    pub fn reset_ui_font_size(&mut self) {
        self.state.ui_font_size = None;
        self.state.save();
        self.reload_theme();
    }

    pub fn save_dmu_credentials(&mut self) {
        let user = self.cred_username_edit.text.trim().to_owned();
        let pass = self.cred_password_edit.text.clone();
        if user.is_empty() || pass.is_empty() {
            self.push_toast("Enter both username and password");
            return;
        }
        match auth::save_credentials(&user, &pass) {
            Ok(()) => {
                self.has_saved_credentials = true;
                self.cred_password_edit.clear();
                self.silent_reauth_tried = false;
                self.push_toast("Saved DMU credentials — signing in…");
                self.start_browser_login(true);
            }
            Err(e) => {
                self.push_toast(format!("Could not save credentials: {e}"));
            }
        }
    }

    pub fn clear_dmu_credentials(&mut self) {
        match auth::clear_credentials() {
            Ok(()) => {
                self.has_saved_credentials = false;
                self.cred_username_edit.clear();
                self.cred_password_edit.clear();
                self.push_toast("Cleared saved DMU credentials");
            }
            Err(e) => self.push_toast(format!("Could not clear credentials: {e}")),
        }
    }

    pub fn paste_cookie_from_clipboard(&mut self) {
        let bytes = rune::clipboard::clipboard_read_format("text/plain;charset=utf-8")
            .or_else(|| rune::clipboard::clipboard_read_format("text/plain"));
        let Some(raw) = bytes.and_then(|b| String::from_utf8(b).ok()) else {
            self.cookie_modal_error = Some("Clipboard does not contain text.".into());
            return;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.cookie_modal_error = Some("Clipboard is empty.".into());
            return;
        }
        match cache::save_cookie_atomic(&self.cookie_file, trimmed) {
            Ok(()) => {
                self.cookie_modal = false;
                self.cookie_modal_error = None;
                self.push_toast("Session cookie saved — refreshing…");
                self.refresh();
            }
            Err(e) => {
                self.cookie_modal_error = Some(format!("Could not save cookie: {e}"));
            }
        }
    }

    pub fn set_view(&mut self, view: View) {
        self.view = view;
        self.reader = None;
        self.close_doc_preview();
        self.content_preview_gen.fetch_add(1, Ordering::Relaxed);
        self.assignment = None;
        self.quiz = None;
        self.lightbox_image = None;
        self.searching = false;
        self.search_edit.clear();
        self.selected_index = 0;
        if view == View::Grades {
            self.fetch_all_grades();
        }
        if view == View::Courses {
            self.rebuild_visible_courses();
        }
    }

    pub fn home(&mut self) {
        self.course = None;
        self.set_view(View::Courses);
    }

    /// Steps back one navigation level (matching Escape): closes the active sub-view
    /// (document preview, reader, quiz, or assignment) before leaving the current course.
    pub fn navigate_back(&mut self) {
        if self.doc_preview.is_some() {
            self.close_doc_preview();
        } else if self.reader.is_some() {
            self.close_reader();
        } else if self
            .quiz
            .as_ref()
            .is_some_and(|q| q.attempt_result.is_some())
        {
            self.close_quiz_attempt_result();
        } else if self.quiz.is_some() {
            self.close_quiz();
        } else if self.assignment.is_some() {
            self.close_assignment();
        } else if self.view == View::Course
            && self.course_tab == CourseTab::Content
            && self.lecturer.content_mode != lecturer::ContentMode::Browse
        {
            self.return_to_content();
        } else if self.view == View::Course {
            self.home();
        }
    }

    pub fn set_course_tab(&mut self, tab: CourseTab) {
        if let CourseTab::Teaching(teaching_tab) = tab {
            let Some(id) = self.course.as_ref().map(|c| c.id) else {
                return;
            };
            if !self.has_teaching_access(id) {
                return;
            }
            if self.lecturer.course_id != id || !self.lecturer.loaded {
                self.open_lecturer_studio(id);
            }
            if self.lecturer.course_id != id {
                return;
            }
            self.lecturer_manage_tab(teaching_tab);
            if self.lecturer.manage.tab != teaching_tab {
                return;
            }
        }
        if tab == CourseTab::Content {
            match self.lecturer.content_mode {
                lecturer::ContentMode::Create => {
                    self.lecturer.manage.tab = lecturer_manage::ManageTab::Create
                }
                lecturer::ContentMode::Manage | lecturer::ContentMode::Upload => {
                    self.lecturer.manage.tab = lecturer_manage::ManageTab::Items
                }
                lecturer::ContentMode::Browse => {}
            }
        }
        self.course_tab = tab;
        self.reader = None;
        self.close_doc_preview();
        self.assignment = None;
        self.quiz = None;
        self.selected_index = 0;
        if let Some(course) = &self.course {
            let id = course.id;
            match tab {
                CourseTab::Teaching(_) => {}
                CourseTab::Activity => self.fetch_course_activity(id),
                CourseTab::Quizzes => self.fetch_course_quizzes(id),
                CourseTab::Grades => self.fetch_course_grades(id),
                CourseTab::Files => self.rebuild_rows(),
                CourseTab::Content => self.ensure_content_preview_for_selected(),
            }
        }
    }

    pub fn fetch_course_quizzes(&mut self, course_id: u64) {
        let Some(client) = self.client.clone() else {
            return;
        };
        if self.course_quizzes_loading.contains(&course_id) {
            return;
        }
        self.course_quizzes_loading.insert(course_id);
        self.spawn_bg(move |tx, waker| {
            let items = client.course_quizzes(course_id).unwrap_or_default();
            let _ = tx.send_blocking(AppMsg::CourseQuizzesLoaded { course_id, items });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    fn fetch_course_activity(&mut self, course_id: u64) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.spawn_bg(move |tx, waker| {
            if let Ok(items) = client.activity_feed(course_id) {
                cache::save_activity_feed(course_id, &items);
                let _ = tx.send_blocking(AppMsg::ActivityLoaded(course_id, items));
                if let Some(w) = &waker {
                    w();
                }
            }
        });
    }

    fn fetch_course_grades(&mut self, course_id: u64) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.spawn_bg(move |tx, waker| {
            if let Ok(grades) = client.grades(course_id) {
                cache::save_grades(course_id, &grades);
                let _ = tx.send_blocking(AppMsg::GradesLoaded(course_id, grades));
                if let Some(w) = &waker {
                    w();
                }
            }
        });
    }

    pub fn fetch_all_grades(&mut self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let ids: Vec<u64> = self.courses.iter().map(|c| c.id).collect();
        self.spawn_bg(move |tx, waker| {
            for id in ids {
                if let Ok(grades) = client.grades(id) {
                    cache::save_grades(id, &grades);
                    let _ = tx.send_blocking(AppMsg::GradesLoaded(id, grades));
                    if let Some(w) = &waker {
                        w();
                    }
                }
            }
        });
    }

    pub fn export_deadlines_ics(&mut self) {
        let all: Vec<Deadline> = self
            .deadlines_cache
            .values()
            .flat_map(|v| v.iter().cloned())
            .collect();
        if all.is_empty() {
            self.push_toast("No deadlines to export");
            return;
        }
        let ics = api::export_deadlines_ics(&all, &self.courses);
        let dir = cache::downloads_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("rustzone-deadlines.ics");
        match std::fs::write(&path, ics) {
            Ok(()) => {
                self.push_toast(format!("Exported deadlines to {}", path.display()));
                let _ = platform::show_in_folder(&path);
            }
            Err(e) => self.push_toast(format!("Export failed: {e}")),
        }
    }

    pub fn open_note_editor(&mut self, course_id: u64, topic_id: u64, title: String) {
        let existing = cache::load_topic_note(course_id, topic_id);
        let editor = NoteEditor::new(course_id, topic_id, title, existing, &mut self.note_edit);
        self.note_editor = Some(editor);
        self.palette_open = false;
        self.settings_modal = false;
        self.cookie_modal = false;
    }

    pub fn save_and_close_note_editor(&mut self) {
        if let Some(mut editor) = self.note_editor.take() {
            match cache::save_topic_note(editor.course_id, editor.topic_id, &self.note_edit.text) {
                Ok(()) => {
                    editor.mark_saved(&self.note_edit);
                    self.push_toast("Note saved");
                }
                Err(e) => self.push_toast(format!("Could not save note: {e}")),
            }
        }
    }

    pub fn clear_preview_cache(&mut self) {
        match cache::clear_preview_cache() {
            Ok(bytes) => {
                self.cache_stats = cache::cache_stats();
                self.content_previews.clear();
                self.push_toast(format!(
                    "Cleared {} of preview cache",
                    cache::format_bytes(bytes)
                ));
            }
            Err(e) => self.push_toast(format!("Could not clear cache: {e}")),
        }
    }

    pub fn open_course(&mut self, course: Course) {
        let id = course.id;
        self.course = Some(course);
        self.view = View::Course;
        self.course_tab = CourseTab::Activity;
        self.reader = None;
        self.close_doc_preview();
        self.content_preview_gen.fetch_add(1, Ordering::Relaxed);
        self.assignment = None;
        self.quiz = None;
        self.module = None;
        self.content_selected = 0;
        self.selected_index = 0;
        self.resource_filter = None;
        self.searching = false;
        self.search_edit.clear();
        self.toc = self.content_cache.get(&id).cloned();
        if let Some(posts) = self.activity_cache.get(&id) {
            let avatar_paths: Vec<PathBuf> = posts
                .iter()
                .filter_map(|p| p.author_image.clone())
                .collect();
            for p in avatar_paths {
                self.ensure_avatar_loaded(p);
            }
        }
        self.rebuild_rows();
        self.ensure_content_preview_for_selected();

        if let Some(client) = self.client.clone() {
            self.spawn_bg(move |tx, waker| {
                let send = |m: AppMsg| {
                    let _ = tx.send_blocking(m);
                    if let Some(w) = &waker {
                        w();
                    }
                };
                if let Ok(toc) = client.toc(id) {
                    cache::save_toc(id, &toc);
                    send(AppMsg::ContentLoaded(id, Arc::new(toc)));
                }
                if let Ok(news) = client.news(id) {
                    cache::save_news(id, &news);
                    send(AppMsg::NewsLoaded(id, news));
                }
                if let Ok(act) = client.activity_feed(id) {
                    cache::save_activity_feed(id, &act);
                    send(AppMsg::ActivityLoaded(id, act));
                }
            });
        }
    }

    pub fn jump_to_topic(&mut self, course_id: u64, topic_id: u64) {
        if let Some(course) = self.courses.iter().find(|c| c.id == course_id).cloned() {
            if self.course.as_ref().map(|c| c.id) != Some(course_id) {
                self.open_course(course);
            } else {
                self.view = View::Course;
                self.reader = None;
                self.close_doc_preview();
                self.assignment = None;
            }
            if let Some(toc) = self.toc.clone()
                && let Some(topic) = toc
                    .modules
                    .iter()
                    .find_map(|m| m.find_topic(topic_id))
                    .cloned()
            {
                self.open_topic(Arc::new(topic));
            }
        }
    }

    pub fn open_topic(&mut self, topic: Arc<Topic>) {
        if topic.is_locked {
            self.push_toast("This item is locked");
            return;
        }
        if let Some(folder_id) = topic.dropbox_folder_id()
            && let Some(course) = &self.course
        {
            self.open_assignment(course.id, folder_id, Some(topic));
            return;
        }
        if topic.url.contains("quizzing")
            && let Some(course) = &self.course
            && let Some(qid) = topic.tool_item_id.or_else(|| {
                topic.url.split("qi=").nth(1).and_then(|s| {
                    s.chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse::<u64>()
                        .ok()
                })
            })
        {
            self.open_quiz(course.id, qid);
            return;
        }
        let kind = topic.kind();
        if kind == "HTML" || kind == "HTM" {
            self.read_page(topic);
        } else if !topic.file() && !topic.url.is_empty() {
            self.open_url(&topic.url.clone());
        } else if preview::is_previewable(&kind) {
            self.open_doc_preview(topic);
        } else {
            self.resource(topic, true, false);
        }
    }

    pub fn open_url(&mut self, url: &str) {
        let full = if url.starts_with("http://") || url.starts_with("https://") {
            url.to_owned()
        } else {
            format!("{BASE}{url}")
        };
        if let Err(e) = platform::open_target(&full) {
            self.push_toast(format!("Could not open URL: {e}"));
        }
    }

    pub fn open_activity_attachment(&mut self, att: ActivityAttachment) {
        let is_content = att
            .url
            .starts_with("https://learningzone.dmu.ac.uk/content/")
            || att.url.starts_with("/content/")
            || att.url.starts_with("/d2l/");
        if is_content {
            let topic_id = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                att.url.hash(&mut h);
                h.finish()
            };
            let topic = Arc::new(Topic {
                topic_id,
                title: att.name,
                url: att.url,
                type_identifier: "File".into(),
                is_locked: false,
                is_hidden: false,
                last_modified_date: None,
                tool_item_id: None,
                activity_type: None,
                unread: None,
            });
            let kind = if !att.kind.is_empty() {
                att.kind.to_ascii_uppercase()
            } else {
                topic.kind()
            };
            if preview::is_previewable(&kind) || office::is_native_office(&kind) {
                self.open_doc_preview(topic);
            } else if kind == "HTML" || kind == "HTM" {
                self.read_page(topic);
            } else {
                self.resource(topic, true, false);
            }
        } else {
            self.open_url(&att.url);
        }
    }

    pub fn rebuild_visible_courses(&mut self) {
        let q = self.query().trim().to_lowercase();
        let mut list: Vec<Course> = self
            .courses
            .iter()
            .filter(|c| {
                if let Some(y) = self.year
                    && c.year() != Some(y)
                    && !self.state.is_course_pinned(c.id)
                {
                    return false;
                }
                if q.is_empty() {
                    true
                } else {
                    c.title().to_lowercase().contains(&q)
                        || c.label().to_lowercase().contains(&q)
                        || c.code.to_lowercase().contains(&q)
                }
            })
            .cloned()
            .collect();

        let resource_counts: HashMap<u64, usize> =
            if matches!(self.state.course_sort, cache::CourseSort::Resources) {
                list.iter()
                    .map(|c| {
                        let count = self
                            .content_cache
                            .get(&c.id)
                            .map_or(0, |t| t.all_topic_ids().len());
                        (c.id, count)
                    })
                    .collect()
            } else {
                HashMap::new()
            };

        list.sort_by(|a, b| {
            let pa = self.state.is_course_pinned(a.id);
            let pb = self.state.is_course_pinned(b.id);
            pb.cmp(&pa).then_with(|| match self.state.course_sort {
                cache::CourseSort::Year => b
                    .year()
                    .cmp(&a.year())
                    .then_with(|| a.title().cmp(b.title())),
                cache::CourseSort::Name => a.title().cmp(b.title()),
                cache::CourseSort::Resources => {
                    let ca = resource_counts.get(&a.id).copied().unwrap_or(0);
                    let cb = resource_counts.get(&b.id).copied().unwrap_or(0);
                    cb.cmp(&ca).then_with(|| a.title().cmp(b.title()))
                }
            })
        });
        self.visible_courses_cache = list;
        self.bump_data_rev();
        let visible_img_paths: Vec<PathBuf> = self
            .visible_courses_cache
            .iter()
            .filter_map(|c| self.images.get(&c.id).cloned())
            .collect();
        for p in visible_img_paths {
            self.ensure_course_image_loaded(p);
        }
    }

    pub fn rebuild_rows(&mut self) {
        self.rows.clear();
        self.available_kinds.clear();
        self.hidden_html_count = 0;

        let Some(toc) = self.toc.clone() else {
            return;
        };
        let q = self.query().trim().to_lowercase();
        let mut kinds_set = HashSet::new();
        let mut collected = Vec::new();

        fn walk(modules: &[Module], prefix: &str, out: &mut Vec<(Arc<Topic>, String)>) {
            for m in modules {
                let folder = if prefix.is_empty() {
                    m.title.clone()
                } else {
                    format!("{prefix} / {}", m.title)
                };
                for t in &m.topics {
                    out.push((Arc::new(t.clone()), folder.clone()));
                }
                walk(&m.modules, &folder, out);
            }
        }
        walk(&toc.modules, "", &mut collected);

        for (topic, folder) in collected {
            let kind = topic.kind();
            if kind == "HTML" || kind == "HTM" {
                self.hidden_html_count += 1;
            }
            kinds_set.insert(kind.clone());
            if let Some(ref filter) = self.resource_filter
                && &kind != filter
            {
                continue;
            }
            if !q.is_empty()
                && !topic.title.to_lowercase().contains(&q)
                && !folder.to_lowercase().contains(&q)
                && !kind.to_lowercase().contains(&q)
            {
                continue;
            }
            let rev = cache::topic_revision(&topic);
            let is_cached = self.cached_topics.contains(&topic.topic_id)
                || self.downloads.get_existing(topic.topic_id, &rev).is_some();
            if is_cached {
                self.cached_topics.insert(topic.topic_id);
            }
            self.rows.push(ResourceRow {
                title: topic.title.clone(),
                folder,
                kind,
                is_cached,
                topic,
            });
        }

        let mut kinds: Vec<String> = kinds_set.into_iter().collect();
        kinds.sort();
        self.available_kinds = kinds;

        match self.state.resource_sort {
            cache::ResourceSort::CourseOrder => {}
            cache::ResourceSort::Name => self.rows.sort_by(|a, b| a.title.cmp(&b.title)),
            cache::ResourceSort::Type => {
                self.rows
                    .sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.title.cmp(&b.title)));
            }
            cache::ResourceSort::Modified => {
                self.rows
                    .sort_by(|a, b| b.topic.last_modified_date.cmp(&a.topic.last_modified_date));
            }
        }
    }

    pub fn select_module(&mut self, id: Option<u64>) {
        self.module = id;
        self.content_selected = 0;
        self.ensure_content_preview_for_selected();
    }

    pub fn open_doc_preview(&mut self, topic: Arc<Topic>) {
        let mut kind = topic.kind();
        if (kind == "FILE" || kind == "LINK")
            && let Some(ext) = topic.title.rsplit('.').next()
            && !ext.is_empty()
            && ext.len() <= 6
            && ext != topic.title
        {
            kind = ext.to_ascii_uppercase();
        }
        self.navigation += 1;
        let nav = self.navigation;
        // Stop any competing inline content preview renders or previous DocPreview worker jobs
        // so PdfRenderer / CPU aren't contended during inspectAspects.
        self.content_preview_gen.fetch_add(1, Ordering::Relaxed);
        if let Some(prev) = &self.doc_preview {
            prev.active_render_gen.store(0, Ordering::Relaxed);
        }
        if let Some(worker) = &self.pdf_worker {
            worker.cancel();
        }
        if let Some(course) = &self.course {
            self.state.record_recent(cache::RecentTopic {
                course_id: course.id,
                course_title: course.title().to_owned(),
                topic_id: topic.topic_id,
                title: topic.title.clone(),
                kind: kind.clone(),
            });
            self.state.mark_topic_completed(topic.topic_id);
        }
        let (viewport_w, display_scale) = *self
            .preview_display
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let initial_raster_width = preview::preview_target_width_px(viewport_w, 1.0, display_scale);
        let active_render_gen = Arc::new(AtomicU64::new(1));
        self.doc_preview = Some(DocPreview {
            topic: Arc::clone(&topic),
            kind: kind.clone(),
            local_path: None,
            pdf_path: None,
            office: None,
            active_sheet: 0,
            text_mode: false,
            page_images: HashMap::new(),
            fresh_pages: HashSet::new(),
            in_flight_pages: (0..preview::INITIAL_RENDER_PAGES).collect(),
            failed_attempts: HashMap::new(),
            failed_pages: HashSet::new(),
            loaded_pages: 0,
            total_pages: 0,
            visible_range: (0, preview::INITIAL_RENDER_PAGES),
            desired_range: (0, preview::INITIAL_RENDER_PAGES),
            last_scroll_window: Arc::new(Mutex::new((0, preview::INITIAL_RENDER_PAGES))),
            page_label: LiveText::new(""),
            scroll_pos: Arc::new(Mutex::new(([0.0, 0.0], [1000.0, 700.0]))),
            page_texts: Vec::new(),
            page_layouts: Vec::new(),
            selection: None,
            drag_anchor: None,
            zoom: 1.0,
            zoom_target: 1.0,
            zoom_anchor: None,
            zoom_last_tick: None,
            zoom_reraster_at: None,
            raster_width: initial_raster_width,
            display_scale: preview::preview_display_scale(display_scale),
            zoom_gen: 1,
            render_gen: 1,
            active_render_gen: Arc::clone(&active_render_gen),
            match_index: 0,
            loading: true,
            loading_more: true,
            progress: Some(LoadProgress {
                label: format!("Opening {}…", kind),
                detail: None,
                fraction: Some(0.05),
            }),
            error: None,
        });

        let rev = cache::topic_revision(&topic);
        let existing = self.downloads.get_existing(topic.topic_id, &rev);
        let client = self.client.clone();
        let cache_limit = self.state.preview_cache_limit_mb;
        self.spawn_bg(move |tx, waker| {
            let send = |m: AppMsg| {
                let _ = tx.send_blocking(m);
                if let Some(w) = &waker {
                    w();
                }
            };
            let send_prog = |label: String, detail: Option<String>, fraction: Option<f32>| {
                send(AppMsg::DocPreviewProgress {
                    nav,
                    progress: LoadProgress {
                        label,
                        detail,
                        fraction,
                    },
                });
            };
            let local = match existing {
                Some(p) => {
                    send_prog(format!("Reading cached {}…", kind), None, Some(0.62));
                    Ok(p)
                }
                None => match client {
                    Some(c) if topic.url.starts_with("/d2l/api/le/") => {
                        let k = kind.clone();
                        c.download_assignment_file_with_progress(
                            &topic.title,
                            &topic.url,
                            false,
                            |dl, total| {
                                let detail = match total {
                                    Some(t) => Some(format!(
                                        "{} / {}",
                                        cache::format_bytes(dl),
                                        cache::format_bytes(t)
                                    )),
                                    None if dl > 0 => Some(cache::format_bytes(dl)),
                                    None => None,
                                };
                                let frac = total
                                    .filter(|&t| t > 0)
                                    .map(|t| (dl as f32 / t as f32).clamp(0.0, 1.0) * 0.65);
                                send_prog(format!("Downloading {k}…"), detail, frac);
                            },
                        )
                    }
                    Some(c) => {
                        let k = kind.clone();
                        c.download_with_progress(&topic, |dl, total| {
                            let detail = match total {
                                Some(t) => Some(format!(
                                    "{} / {}",
                                    cache::format_bytes(dl),
                                    cache::format_bytes(t)
                                )),
                                None if dl > 0 => Some(cache::format_bytes(dl)),
                                None => None,
                            };
                            let frac = total
                                .filter(|&t| t > 0)
                                .map(|t| (dl as f32 / t as f32).clamp(0.0, 1.0) * 0.65);
                            send_prog(format!("Downloading {k}…"), detail, frac);
                        })
                    }
                    None => Err(anyhow::anyhow!("Offline and file not cached locally")),
                },
            };
            let local_path = match local {
                Ok(p) => p,
                Err(e) => {
                    send(AppMsg::DocPreviewReady {
                        nav,
                        local_path: PathBuf::new(),
                        pdf_path: None,
                        office: None,
                        total_pages: 0,
                        layouts: Vec::new(),
                        error: Some(e.to_string()),
                    });
                    return;
                }
            };

            if office::is_native_office(&kind) {
                send_prog(format!("Parsing {} spreadsheet…", kind), None, Some(0.85));
                match office::parse_office_file(&local_path, topic.topic_id, &rev, &kind) {
                    Ok(doc) => {
                        send(AppMsg::DocPreviewReady {
                            nav,
                            local_path,
                            pdf_path: None,
                            office: Some(doc),
                            total_pages: 0,
                            layouts: Vec::new(),
                            error: None,
                        });
                    }
                    Err(e) => {
                        send(AppMsg::DocPreviewReady {
                            nav,
                            local_path,
                            pdf_path: None,
                            office: None,
                            total_pages: 0,
                            layouts: Vec::new(),
                            error: Some(e.to_string()),
                        });
                    }
                }
                return;
            }

            if kind != "PDF" {
                send_prog(
                    format!("Converting {} to PDF…", kind),
                    Some("Preparing document layout".into()),
                    Some(0.76),
                );
            } else {
                send_prog("Preparing PDF…".into(), None, Some(0.78));
            }
            let pdf_path = match preview::ensure_pdf_path(
                &local_path,
                topic.topic_id,
                &rev,
                &kind,
                cache_limit,
            ) {
                Ok(p) => p,
                Err(e) => {
                    send(AppMsg::DocPreviewReady {
                        nav,
                        local_path,
                        pdf_path: None,
                        office: None,
                        total_pages: 0,
                        layouts: Vec::new(),
                        error: Some(e.to_string()),
                    });
                    return;
                }
            };

            send_prog("Inspecting pages…".into(), None, Some(0.90));
            // Fast aspect-only pass first so the document opens immediately without blocking on
            // full text/link extraction across all pages.
            let (total_pages, aspects) = match preview::inspect_pdf_aspects(&pdf_path) {
                Ok(res) => res,
                Err(e) => {
                    send(AppMsg::DocPreviewReady {
                        nav,
                        local_path,
                        pdf_path: Some(pdf_path),
                        office: None,
                        total_pages: 0,
                        layouts: Vec::new(),
                        error: Some(e.to_string()),
                    });
                    return;
                }
            };
            let layouts: Vec<preview::PdfPageLayout> = aspects
                .into_iter()
                .map(|aspect| preview::PdfPageLayout {
                    aspect,
                    words: Vec::new(),
                    links: Vec::new(),
                })
                .collect();

            send(AppMsg::DocPreviewReady {
                nav,
                local_path,
                pdf_path: Some(pdf_path.clone()),
                office: None,
                total_pages,
                layouts,
                error: None,
            });

            let initial_end = total_pages.min(preview::INITIAL_RENDER_PAGES);
            let initial_pages: Vec<usize> = (0..initial_end).collect();
            let initial_w = initial_raster_width;
            let _ = preview::stream_pdf_page_indices(
                &pdf_path,
                &initial_pages,
                initial_w,
                || active_render_gen.load(Ordering::Relaxed) == 1,
                |ix, px, aspect| {
                    if active_render_gen.load(Ordering::Relaxed) != 1 {
                        return false;
                    }
                    send(AppMsg::DocPreviewPage {
                        nav,
                        zoom_gen: 1,
                        page_ix: ix,
                        pixels: px,
                        aspect,
                    });
                    true
                },
            );
            if active_render_gen.load(Ordering::Relaxed) == 1 {
                send(AppMsg::DocPreviewBatchDone {
                    nav,
                    render_gen: 1,
                    requested_pages: initial_pages,
                });
            }

            // On desktop, extract words and clickable links in the background AFTER initial pages
            // are already visible on screen.
            #[cfg(not(target_os = "android"))]
            if total_pages > 0
                && active_render_gen.load(Ordering::Relaxed) != 0
                && let Ok((_, full_layouts)) = preview::inspect_pdf_layouts(&pdf_path)
            {
                send(AppMsg::DocPreviewLayoutsReady {
                    nav,
                    layouts: full_layouts,
                });
            }
        });
    }

    /// Renders any missing or stale-zoom pages within the current visible + lookahead range.
    pub fn ensure_preview_pages(&mut self) {
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        if prev.total_pages == 0 {
            return;
        }
        let Some(pdf_path) = prev.pdf_path.clone() else {
            return;
        };
        let (viewport_w, display_scale) = *self
            .preview_display
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let requested_w = preview::preview_target_width_px(viewport_w, prev.zoom, display_scale);
        prev.display_scale = preview::preview_display_scale(display_scale);
        let zoom_settled =
            (prev.zoom_target - prev.zoom).abs() <= 0.0008 && prev.zoom_reraster_at.is_none();
        if zoom_settled && preview::preview_resolution_changed(prev.raster_width, requested_w) {
            // Keep existing images visible while replacing them at the new density.
            // Cancel old-size batches so they cannot overwrite the sharper pages.
            prev.zoom_gen += 1;
            prev.render_gen += 1;
            prev.active_render_gen
                .store(prev.render_gen, Ordering::Relaxed);
            prev.raster_width = requested_w;
            prev.fresh_pages.clear();
            prev.in_flight_pages.clear();
            prev.failed_attempts.clear();
            prev.failed_pages.clear();
            prev.loading_more = false;
        }
        let start = prev.desired_range.0.min(prev.total_pages);
        let end = prev.desired_range.1.min(prev.total_pages);
        let vis_start = prev.visible_range.0.min(prev.total_pages);
        let vis_end = prev.visible_range.1.min(prev.total_pages);
        let mut missing: Vec<usize> = (start..end)
            .filter(|ix| !prev.fresh_pages.contains(ix) && !prev.failed_pages.contains(ix))
            .collect();
        if missing.is_empty() {
            return;
        }
        // Prioritize currently visible pages closest to the viewport center, then lookahead pages.
        let vis_center = (vis_start + vis_end) / 2;
        missing.sort_by_key(|&ix| {
            let is_vis = ix >= vis_start && ix < vis_end;
            (!is_vis, ix.abs_diff(vis_center))
        });

        if prev.loading_more {
            // If all missing *visible* pages are already in flight, wait for the current batch.
            // Otherwise the user scrolled/zoomed away: preempt the stale offscreen batch!
            let needs_preempt = missing
                .iter()
                .any(|&ix| ix >= vis_start && ix < vis_end && !prev.in_flight_pages.contains(&ix));
            if !needs_preempt {
                return;
            }
            prev.render_gen += 1;
            prev.active_render_gen
                .store(prev.render_gen, Ordering::Relaxed);
            prev.in_flight_pages.clear();
        }

        prev.loading_more = true;
        prev.in_flight_pages = missing.iter().copied().collect();
        let nav = self.navigation;
        let zoom_gen = prev.zoom_gen;
        let render_gen = prev.render_gen;
        let active_gen = Arc::clone(&prev.active_render_gen);
        let target_w = prev.raster_width;
        let tx = self.tx_msg.clone();
        let waker = self.waker.clone();
        let worker = self
            .pdf_worker
            .get_or_insert_with(|| PdfRenderWorker::new(tx, waker));
        worker.submit(PdfRenderJob {
            nav,
            pdf_path,
            pages: missing,
            target_w,
            zoom_gen,
            render_gen,
            active_gen,
        });
    }

    /// Attaches pull-to-refresh on top-edge overscroll for touch / trackpad scroll containers.
    pub fn attach_pull_to_refresh(&self, target: El) -> El {
        let armed = Arc::clone(&self.pull_refresh_armed);
        let tx = self.tx_msg.clone();
        let waker = self.waker.clone();
        target.on_scroll_offset(move |pos: rune::ScrollPos| {
            if pos.source == rune::ScrollSource::Direct && pos.offset[1] < -52.0 {
                if !armed.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let _ = tx.try_send(AppMsg::PullRefresh);
                    if let Some(w) = &waker {
                        w();
                    }
                }
            } else if pos.offset[1] >= -8.0 {
                armed.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        })
    }

    /// Sets a new multiplicative zoom target (or resets to 1.0 when `factor <= 0.0`)
    /// and animates smoothly via `tick_preview_zoom` in `poll`.
    pub fn set_preview_zoom_target(&mut self, factor: f32, anchor: Option<(f32, f32)>) {
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        let next_target = if factor <= 0.0 {
            1.0
        } else {
            (prev.zoom_target * factor).clamp(0.25, 10.0)
        };
        if (next_target - prev.zoom_target).abs() < 0.0005
            && (next_target - prev.zoom).abs() < 0.0005
        {
            return;
        }
        prev.zoom_target = next_target;
        prev.zoom_anchor = anchor;
        if let Some(w) = &self.waker {
            w();
        }
    }

    /// Applies an immediate zoom step (for 1:1 native trackpad/touchscreen pinch gestures).
    /// Defers re-rasterization until the pinch settles (~160ms) so active pinches stay 60/120fps
    /// and never spawn overlapping render jobs.
    pub fn adjust_preview_zoom_immediate(
        &mut self,
        factor: f32,
        anchor: Option<(f32, f32)>,
        tx: &mut Tx,
    ) {
        let Some(prev) = &self.doc_preview else {
            return;
        };
        let next = if factor <= 0.0 {
            1.0
        } else {
            (prev.zoom * factor).clamp(0.25, 10.0)
        };
        if let Some(pr) = &mut self.doc_preview {
            pr.zoom_target = next;
            pr.zoom_anchor = anchor;
            pr.zoom_last_tick = None;
            pr.zoom_reraster_at = Some(Instant::now() + Duration::from_millis(160));
        }
        self.apply_preview_zoom_value(next, anchor, tx, false);
        if let Some(w) = &self.waker {
            w();
        }
    }

    /// Steps the smooth zoom animation toward `zoom_target` each frame in `poll`.
    fn tick_preview_zoom(&mut self, now_secs: f64, tx: &mut Tx) -> bool {
        let Some(prev) = &mut self.doc_preview else {
            return false;
        };
        let diff = prev.zoom_target - prev.zoom;
        if diff.abs() <= 0.0008 {
            prev.zoom_last_tick = None;
            if let Some(deadline) = prev.zoom_reraster_at {
                if Instant::now() >= deadline {
                    prev.zoom_reraster_at = None;
                    let settled_zoom = prev.zoom;
                    self.settle_preview_zoom_reraster(settled_zoom);
                    return true;
                }
                if let Some(w) = &self.waker {
                    w();
                }
            }
            return false;
        }
        let dt = prev
            .zoom_last_tick
            .map(|t| (now_secs - t).clamp(0.001, 0.05) as f32)
            .unwrap_or(1.0 / 60.0);
        prev.zoom_last_tick = Some(now_secs);
        let alpha = 1.0 - (-dt * 14.0).exp();
        let settled = diff.abs() < 0.002;
        let next = if settled {
            prev.zoom_target
        } else {
            prev.zoom + diff * alpha
        };
        let anchor = prev.zoom_anchor;
        if settled {
            prev.zoom_last_tick = None;
            prev.zoom_reraster_at = None;
        }
        self.apply_preview_zoom_value(next, anchor, tx, settled);
        if !settled && let Some(w) = &self.waker {
            w();
        }
        true
    }

    fn settle_preview_zoom_reraster(&mut self, _next: f32) {
        if let Some(prev) = &mut self.doc_preview {
            prev.sync_ranges_from_scroll();
        }
        // Refresh in either direction so settled text is rasterized at device size.
        self.ensure_preview_pages();
    }

    fn apply_preview_zoom_value(
        &mut self,
        next: f32,
        anchor: Option<(f32, f32)>,
        tx: &mut Tx,
        allow_reraster: bool,
    ) {
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        let old_zoom = prev.zoom;
        if (next - old_zoom).abs() < 0.0001 && !allow_reraster {
            return;
        }
        // Keep the document point under the cursor / viewport center pinned in place.
        if let Ok(mut guard) = prev.scroll_pos.lock() {
            let (offset, viewport) = *guard;
            let (ax, ay) = anchor.unwrap_or((viewport[0] * 0.5, viewport[1] * 0.5));
            let base_w = viewport[0].max(240.0);
            let old_w = preview::preview_page_width(base_w, old_zoom, prev.display_scale);
            let new_w = preview::preview_page_width(base_w, next, prev.display_scale);
            let ratio = new_w / old_w;
            let old_left = ((viewport[0] - old_w) * 0.5).max(0.0);
            let new_left = ((viewport[0] - new_w) * 0.5).max(0.0);
            let new_content_w = new_w.max(viewport[0]);
            let max_x = (new_content_w - viewport[0]).max(0.0);
            let page_x = offset[0] + ax - old_left;
            let new_x = (new_left + page_x * ratio - ax).clamp(0.0, max_x);
            let new_y = ((offset[1] + ay) * ratio - ay).max(0.0);
            *guard = ([new_x, new_y], viewport);
            tx.scroll_to_instant("scroll/preview", new_x, new_y);
        }

        prev.zoom = next;
        // Zooming out can bring additional pages into view even when the zoom delta is too small
        // to trigger a full re-raster; always resync visible/desired ranges and page label.
        prev.sync_ranges_from_scroll();
        if !allow_reraster {
            return;
        }
        self.settle_preview_zoom_reraster(next);
    }

    /// Smoothly scrolls the PDF viewer to the previous (`-1`) or next (`+1`) page.
    pub fn step_preview_page(&mut self, delta: isize, tx: &mut Tx) {
        let Some(prev) = &self.doc_preview else {
            return;
        };
        if prev.total_pages == 0 {
            return;
        }
        if let Ok(mut guard) = prev.scroll_pos.lock() {
            let (offset, viewport) = *guard;
            let base_w = viewport[0].max(240.0);
            let page_w = preview::preview_page_width(base_w, prev.zoom, prev.display_scale);
            let mut tops = Vec::with_capacity(prev.total_pages);
            let mut bottoms = Vec::with_capacity(prev.total_pages);
            let mut y = 0.0f32;
            for ix in 0..prev.total_pages {
                let aspect = prev.page_layouts.get(ix).map_or(1.414, |l| l.aspect);
                let h = preview::preview_page_height(page_w, aspect, prev.display_scale);
                tops.push(y);
                y += h;
                bottoms.push(y);
            }
            let cur_ix = preview::compute_page_indicator(offset[1], viewport[1], 0.0, &bottoms);
            let target_ix =
                (cur_ix as isize + delta).clamp(0, prev.total_pages as isize - 1) as usize;
            let target_y = tops[target_ix];
            guard.0[1] = target_y;
            tx.scroll_to("scroll/preview", offset[0], target_y);
        }
    }

    pub fn close_doc_preview(&mut self) {
        if let Some(prev) = &self.doc_preview {
            prev.active_render_gen.store(0, Ordering::Relaxed);
        }
        if let Some(worker) = &self.pdf_worker {
            worker.cancel();
        }
        self.doc_preview = None;
    }

    pub fn preview_selected_text(&self) -> Option<String> {
        let prev = self.doc_preview.as_ref()?;
        let sel = prev.selection?;
        let ((sp, _), (ep, _)) = sel.ordered();
        let mut parts = Vec::new();
        for page_ix in sp..=ep {
            let Some(layout) = prev.page_layouts.get(page_ix) else {
                continue;
            };
            if let Some((start, end)) = sel.page_range(page_ix, layout.words.len()) {
                let txt = layout.extract_text(start, end);
                if !txt.is_empty() {
                    parts.push(txt);
                }
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("\n\n"))
        }
    }

    pub fn select_all_preview_text(&mut self) -> bool {
        let Some(prev) = &mut self.doc_preview else {
            return false;
        };
        let first = prev
            .page_layouts
            .iter()
            .enumerate()
            .find(|(_, l)| !l.words.is_empty())
            .map(|(p, _)| (p, 0));
        let last = prev
            .page_layouts
            .iter()
            .enumerate()
            .rev()
            .find(|(_, l)| !l.words.is_empty())
            .map(|(p, l)| (p, l.words.len() - 1));
        if let (Some(anchor), Some(focus)) = (first, last) {
            prev.selection = Some(PdfSelection {
                anchor,
                focus,
                dragging: false,
            });
            true
        } else {
            false
        }
    }

    pub fn yank_file_to_clipboard(&mut self, path: &std::path::Path, label: &str) {
        match platform::copy_file_to_clipboard(path) {
            Ok(()) => self.push_toast(format!("Yanked {label} to clipboard")),
            Err(e) => self.push_toast(format!("Copy failed: {e}")),
        }
    }

    pub fn yank_topic_file(&mut self, topic: Arc<Topic>) {
        if !topic.file() {
            return;
        }
        let label = topic.title.clone();
        let rev = cache::topic_revision(&topic);
        if let Some(path) = self.downloads.get_existing(topic.topic_id, &rev) {
            self.yank_file_to_clipboard(&path, &label);
            return;
        }
        let Some(client) = self.client.clone() else {
            self.push_toast("Offline — file not cached locally");
            return;
        };
        let transfer_id = self.transfers.begin(label.clone());
        let topic_bg = Arc::clone(&topic);
        self.spawn_bg(move |tx, waker| {
            let msg = match client.download_with_progress(
                &topic_bg,
                transfer::reporter(transfer_id, tx.clone(), waker.clone()),
            ) {
                Ok(path) => match platform::copy_file_to_clipboard(&path) {
                    Ok(()) => format!("Yanked {label} to clipboard"),
                    Err(e) => format!("Copy failed: {e}"),
                },
                Err(e) => format!("Download failed: {e}"),
            };
            let _ = tx.send_blocking(AppMsg::TransferFinished {
                id: transfer_id,
                message: msg,
            });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn toggle_pin_topic_ui(&mut self, course_id: u64, topic_id: u64) {
        self.state.toggle_pin_topic(course_id, topic_id);
        self.state.save();
        self.bump_data_rev();
        let pinned = self.state.is_topic_pinned(course_id, topic_id);
        self.push_toast(if pinned {
            "Pinned file to dashboard"
        } else {
            "Unpinned file"
        });
    }

    pub fn yank_selected_file(&mut self) -> bool {
        if let Some(prev) = &self.doc_preview {
            let label = prev.topic.title.clone();
            if let Some(path) = prev.local_path.clone()
                && path.is_file()
            {
                self.yank_file_to_clipboard(&path, &label);
            } else if prev.loading {
                self.push_toast("Still loading file…");
            } else {
                self.push_toast("File is not available locally");
            }
            return true;
        }

        let topic = if self.view == View::Course
            && self.reader.is_none()
            && self.assignment.is_none()
            && self.quiz.is_none()
        {
            match self.course_tab {
                CourseTab::Content => self.selected_content_topic(),
                CourseTab::Files => self
                    .rows
                    .get(self.selected_index)
                    .map(|r| Arc::clone(&r.topic)),
                _ => None,
            }
        } else {
            None
        };

        let Some(topic) = topic else {
            return false;
        };
        if !topic.file() {
            return false;
        }
        let label = topic.title.clone();
        let rev = cache::topic_revision(&topic);
        if let Some(path) = self.downloads.get_existing(topic.topic_id, &rev) {
            self.yank_file_to_clipboard(&path, &label);
            return true;
        }
        let Some(client) = self.client.clone() else {
            self.push_toast("Offline — file not cached locally");
            return true;
        };
        let transfer_id = self.transfers.begin(label.clone());
        let topic_bg = Arc::clone(&topic);
        self.spawn_bg(move |tx, waker| {
            let msg = match client.download_with_progress(
                &topic_bg,
                transfer::reporter(transfer_id, tx.clone(), waker.clone()),
            ) {
                Ok(path) => match platform::copy_file_to_clipboard(&path) {
                    Ok(()) => format!("Yanked {label} to clipboard"),
                    Err(e) => format!("Copy failed: {e}"),
                },
                Err(e) => format!("Download failed: {e}"),
            };
            let _ = tx.send_blocking(AppMsg::TransferFinished {
                id: transfer_id,
                message: msg,
            });
            if let Some(w) = &waker {
                w();
            }
        });
        true
    }

    pub fn open_assignment(&mut self, course_id: u64, folder_id: u64, topic: Option<Arc<Topic>>) {
        self.navigation += 1;
        let nav = self.navigation;
        self.assessment_load_progress = None;
        self.assignment_comment_edit.clear();
        self.assignment = Some(AssignmentView {
            course_id,
            folder_id,
            topic,
            detail: None,
            instructions_doc: None,
            loading: true,
            submitting: false,
            error: None,
            success: None,
            selected_files: Vec::new(),
            show_submission_form: false,
        });
        let Some(client) = self.client.clone() else {
            if let Some(a) = &mut self.assignment {
                a.loading = false;
                a.error = Some("Offline — sign in to view assignment details.".into());
            }
            return;
        };
        self.spawn_bg(move |tx, waker| {
            let res = client
                .assignment_detail_with_progress(
                    course_id,
                    folder_id,
                    assessment_progress_reporter(nav, tx.clone(), waker.clone()),
                )
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::AssignmentLoaded { nav, result: res });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn close_assignment(&mut self) {
        self.assignment = None;
    }

    pub fn open_assignment_file(&mut self, name: String, url: String, save_to_downloads: bool) {
        let kind = name
            .rsplit('.')
            .next()
            .filter(|s| !s.is_empty() && s.len() <= 6 && *s != name)
            .unwrap_or("FILE")
            .to_ascii_uppercase();

        if !save_to_downloads && (preview::is_previewable(&kind) || office::is_native_office(&kind))
        {
            let topic_id = cache::assignment_file_id(&url);
            let topic = Arc::new(Topic {
                topic_id,
                title: name,
                url,
                type_identifier: "File".into(),
                is_locked: false,
                is_hidden: false,
                last_modified_date: None,
                tool_item_id: None,
                activity_type: None,
                unread: None,
            });
            self.open_doc_preview(topic);
            return;
        }

        let Some(client) = self.client.clone() else {
            self.push_toast("Offline — cannot download file");
            return;
        };
        let transfer_id = self.transfers.begin(name.clone());
        self.spawn_bg(move |tx, waker| {
            let msg = match client.download_assignment_file_with_progress(
                &name,
                &url,
                save_to_downloads,
                transfer::reporter(transfer_id, tx.clone(), waker.clone()),
            ) {
                Ok(path) => {
                    let _ = tx.send_blocking(AppMsg::AssignmentFileCached {
                        url: url.clone(),
                        path: path.clone(),
                    });
                    if save_to_downloads {
                        let _ = platform::show_in_folder(&path);
                        format!("Saved {name} to Downloads")
                    } else if let Err(e) = platform::open_target(&path) {
                        format!("Could not open {name}: {e}")
                    } else {
                        format!("Opened {name}")
                    }
                }
                Err(e) => format!("Download failed: {e}"),
            };
            let _ = tx.send_blocking(AppMsg::TransferFinished {
                id: transfer_id,
                message: msg,
            });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn open_submission_file(
        &mut self,
        course_id: u64,
        folder_id: u64,
        submission_id: u64,
        file_id: u64,
        name: String,
        save_to_downloads: bool,
    ) {
        let Some(client) = &self.client else {
            self.push_toast("Offline — cannot download file");
            return;
        };
        let url = client.submission_file_url(course_id, folder_id, submission_id, file_id);
        self.open_assignment_file(name, url, save_to_downloads);
    }

    fn assignment_file_context_action(&mut self, name: String, url: String, reveal: bool) {
        let cached_path = cache::assignment_file_cache_path(&cache::cache_dir(), &name, &url);
        let cached = self
            .downloads
            .get_existing(cache::assignment_file_id(&url), "")
            .or_else(|| cached_path.is_file().then_some(cached_path));
        let client = self.client.clone();
        if cached.is_none() && client.is_none() {
            self.push_toast("Offline — this file is not cached locally");
            return;
        }
        let transfer_id = cached.is_none().then(|| self.transfers.begin(name.clone()));
        self.spawn_bg(move |tx, waker| {
            let result = match cached {
                Some(path) => Ok(path),
                None => client
                    .expect("uncached attachments require a client")
                    .download_assignment_file_with_progress(
                        &name,
                        &url,
                        false,
                        transfer::reporter(
                            transfer_id.expect("uncached transfer"),
                            tx.clone(),
                            waker.clone(),
                        ),
                    ),
            };
            let message = match result {
                Ok(path) => {
                    let _ = tx.send_blocking(AppMsg::AssignmentFileCached {
                        url,
                        path: path.clone(),
                    });
                    let action = if reveal {
                        platform::show_in_folder(&path).map_err(anyhow::Error::from)
                    } else {
                        platform::copy_file_to_clipboard(&path)
                    };
                    match action {
                        Ok(()) => format!("{} {name}", if reveal { "Showing" } else { "Copied" }),
                        Err(error) => format!(
                            "Could not {} file: {error}",
                            if reveal { "show" } else { "copy" }
                        ),
                    }
                }
                Err(error) => format!("Download failed: {error}"),
            };
            let message = match transfer_id {
                Some(id) => AppMsg::TransferFinished { id, message },
                None => AppMsg::Toast(message),
            };
            let _ = tx.send_blocking(message);
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    pub fn paste_assignment_files(&mut self) -> usize {
        let pasted = platform::paste_files_from_clipboard();
        let mut added = 0;
        if let Some(av) = &mut self.assignment {
            for p in pasted {
                if !av.selected_files.contains(&p) {
                    av.selected_files.push(p);
                    added += 1;
                }
            }
        }
        if added > 0 {
            self.push_toast(format!(
                "Attached {added} file{} from clipboard",
                if added == 1 { "" } else { "s" }
            ));
        }
        added
    }

    pub fn open_quiz(&mut self, course_id: u64, quiz_id: u64) {
        self.navigation += 1;
        let nav = self.navigation;
        self.assessment_load_progress = None;
        self.reader = None;
        self.close_doc_preview();
        self.assignment = None;
        self.quiz_text_edit.clear();
        self.quiz = Some(views::quiz::QuizSession {
            course_id,
            quiz_id,
            summary: None,
            page_data: None,
            attempt_result: None,
            loading: true,
            saving: false,
            submitting: false,
            submitted: false,
            confirm_submit: false,
            focused_question: 0,
            started_at: None,
            error: None,
        });
        let Some(client) = self.client.clone() else {
            if let Some(q) = &mut self.quiz {
                q.loading = false;
                q.error = Some("Offline — sign in to take quizzes.".into());
            }
            return;
        };
        self.spawn_bg(move |tx, waker| {
            let res = client
                .quiz_summary(
                    course_id,
                    quiz_id,
                    assessment_progress_reporter(nav, tx.clone(), waker.clone()),
                )
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::QuizSummaryLoaded { nav, result: res });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn close_quiz(&mut self) {
        if let Some(qs) = &mut self.quiz
            && qs.attempt_result.is_some()
        {
            qs.attempt_result = None;
            qs.error = None;
            return;
        }
        self.quiz = None;
    }

    pub fn open_quiz_attempt_result(&mut self, attempt_id: u64) {
        let Some(qs) = &mut self.quiz else { return };
        let Some(client) = self.client.clone() else {
            qs.error = Some("Offline — cannot load attempt results.".into());
            return;
        };
        let course_id = qs.course_id;
        let quiz_id = qs.quiz_id;
        qs.loading = true;
        qs.error = None;
        self.navigation += 1;
        let nav = self.navigation;
        self.assessment_load_progress = None;
        self.spawn_bg(move |tx, waker| {
            let res = client
                .quiz_attempt_result(
                    course_id,
                    quiz_id,
                    attempt_id,
                    assessment_progress_reporter(nav, tx.clone(), waker.clone()),
                )
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::QuizAttemptResultLoaded { nav, result: res });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn close_quiz_attempt_result(&mut self) {
        if let Some(qs) = &mut self.quiz {
            qs.attempt_result = None;
            qs.error = None;
        }
    }

    pub fn start_or_continue_quiz(&mut self, page: usize) {
        let Some(qs) = &mut self.quiz else { return };
        let Some(client) = self.client.clone() else {
            qs.error = Some("Offline — cannot load quiz attempt.".into());
            return;
        };
        let course_id = qs.course_id;
        let quiz_id = qs.quiz_id;
        let attempt_id = qs
            .page_data
            .as_ref()
            .map(|d| d.attempt_id)
            .or_else(|| qs.summary.as_ref().and_then(|s| s.in_progress_attempt_id));
        qs.loading = true;
        qs.error = None;
        self.navigation += 1;
        let nav = self.navigation;
        self.assessment_load_progress = None;
        self.spawn_bg(move |tx, waker| {
            let res = client
                .quiz_load_page(
                    course_id,
                    quiz_id,
                    attempt_id,
                    page,
                    assessment_progress_reporter(nav, tx.clone(), waker.clone()),
                )
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::QuizPageLoaded { nav, result: res });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn select_quiz_option(&mut self, q_ix: usize, value: String) {
        let Some(qs) = &mut self.quiz else { return };
        qs.focused_question = q_ix;
        if let Some(data) = &mut qs.page_data
            && let Some(q) = data.questions.get_mut(q_ix)
        {
            match q.kind {
                quiz::QuestionKind::SingleChoice => {
                    q.selected_values.clear();
                    q.selected_values.push(value);
                }
                quiz::QuestionKind::MultiChoice => {
                    if let Some(pos) = q.selected_values.iter().position(|v| v == &value) {
                        q.selected_values.remove(pos);
                    } else {
                        q.selected_values.push(value);
                    }
                }
                quiz::QuestionKind::TextInput => {}
            }
            q.saved = false;
        }
        self.save_active_quiz_page(Some(q_ix));
    }

    pub fn toggle_quiz_flag(&mut self, q_ix: usize) {
        if let Some(qs) = &mut self.quiz
            && let Some(data) = &mut qs.page_data
            && let Some(q) = data.questions.get_mut(q_ix)
        {
            q.flagged = !q.flagged;
        }
    }

    pub fn toggle_quiz_eliminate(&mut self, q_ix: usize, value: String) {
        if let Some(qs) = &mut self.quiz
            && let Some(data) = &mut qs.page_data
            && let Some(q) = data.questions.get_mut(q_ix)
            && !q.eliminated.remove(&value)
        {
            q.eliminated.insert(value);
        }
    }

    pub fn commit_quiz_text_answer(&mut self, q_ix: usize) {
        let txt = self.quiz_text_edit.text.clone();
        if let Some(qs) = &mut self.quiz
            && let Some(data) = &mut qs.page_data
            && let Some(q) = data.questions.get_mut(q_ix)
        {
            q.text_answer = txt;
            q.saved = false;
        }
        self.save_active_quiz_page(Some(q_ix));
    }

    pub fn save_active_quiz_page(&mut self, question_ix: Option<usize>) {
        let Some(qs) = &mut self.quiz else { return };
        let Some(data) = qs.page_data.clone() else {
            return;
        };
        let Some(client) = self.client.clone() else {
            return;
        };
        qs.saving = true;
        let nav = self.navigation;
        self.spawn_bg(move |tx, waker| {
            let res = client
                .quiz_save_page(&data, question_ix, false)
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::QuizSaved { nav, result: res });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn submit_active_quiz(&mut self) {
        let Some(qs) = &mut self.quiz else { return };
        if qs.submitting {
            return;
        }
        let Some(data) = qs.page_data.clone() else {
            return;
        };
        let Some(client) = self.client.clone() else {
            qs.error = Some("Offline — cannot submit quiz.".into());
            return;
        };
        qs.submitting = true;
        qs.error = None;
        let nav = self.navigation;
        self.spawn_bg(move |tx, waker| {
            let res = client.quiz_submit(&data).map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::QuizSubmitted { nav, result: res });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn pick_assignment_files(&mut self, tx: &mut Tx) {
        tx.pick_files(
            rune::FileDialogOptions::default(),
            |s: &mut RustZone, res, _| {
                let Ok(Some(handles)) = res else {
                    return;
                };
                let Some(a) = &mut s.assignment else {
                    return;
                };
                let uploads_dir = cache::cache_dir().join("uploads");
                for handle in handles {
                    let path = if let Some(p) = handle.path() {
                        Some(p.to_path_buf())
                    } else if let Ok(mut reader) = handle.reader() {
                        let _ = api::private_dir(&uploads_dir);
                        let raw_name = handle.name();
                        let safe_name: String = if raw_name.is_empty() {
                            "attachment".into()
                        } else {
                            raw_name
                                .chars()
                                .map(|c| {
                                    if c == '/' || c == '\\' || c == '\0' {
                                        '_'
                                    } else {
                                        c
                                    }
                                })
                                .collect()
                        };
                        let dest = uploads_dir.join(safe_name);
                        if let Ok(mut out) = std::fs::File::create(&dest)
                            && std::io::copy(&mut reader, &mut out).is_ok()
                        {
                            Some(dest)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(p) = path
                        && !a.selected_files.contains(&p)
                    {
                        a.selected_files.push(p);
                    }
                }
                a.show_submission_form = true;
            },
        );
    }

    fn update_assignment_status(
        &mut self,
        course_id: u64,
        folder_id: u64,
        submitted: bool,
        score: Option<String>,
    ) {
        if let Some(list) = self.deadlines_cache.get_mut(&course_id)
            && let Some(deadline) = list
                .iter_mut()
                .find(|d| d.kind == api::DeadlineKind::Assignment && d.id == folder_id)
        {
            deadline.submitted = Some(submitted);
            if score.is_some() {
                deadline.score = score;
            }
            if !self.is_demo_scene {
                cache::save_deadlines(course_id, list);
            }
        }
        self.bump_data_rev();
    }

    pub fn submit_assignment_work(&mut self) {
        let Some(a) = &mut self.assignment else {
            return;
        };
        if a.submitting || a.selected_files.is_empty() {
            return;
        }
        let Some(client) = self.client.clone() else {
            a.error = Some("Not connected".into());
            return;
        };
        a.submitting = true;
        a.error = None;
        a.success = None;
        let nav = self.navigation;
        let course_id = a.course_id;
        let folder_id = a.folder_id;
        let files = a.selected_files.clone();
        let comment = self.assignment_comment_edit.text.clone();
        let label = if files.len() == 1 {
            files[0]
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            format!("{} files", files.len())
        };
        let transfer_id = self.transfers.begin_upload(label);
        self.spawn_bg(move |tx, waker| {
            let res = client
                .submit_assignment(
                    course_id,
                    folder_id,
                    &comment,
                    &files,
                    transfer::reporter(transfer_id, tx.clone(), waker.clone()),
                )
                .map_err(|e| e.to_string());
            let succeeded = res.is_ok();
            let message = match &res {
                Ok(()) => "Assignment submitted!".into(),
                Err(e) => format!("Assignment submission failed: {e}"),
            };
            let _ = tx.send_blocking(AppMsg::TransferFinished {
                id: transfer_id,
                message,
            });
            let _ = tx.send_blocking(AppMsg::AssignmentSubmitted {
                nav,
                course_id,
                folder_id,
                result: res,
            });
            if let Some(w) = &waker {
                w();
            }
            if succeeded {
                let result = client
                    .assignment_detail(course_id, folder_id)
                    .map_err(|e| e.to_string());
                let _ = tx.send_blocking(AppMsg::AssignmentSubmissionRefreshed {
                    course_id,
                    folder_id,
                    result,
                });
            }
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn resource(&mut self, topic: Arc<Topic>, open: bool, reveal: bool) {
        let rev = cache::topic_revision(&topic);
        if let Some(path) = self.downloads.get_existing(topic.topic_id, &rev) {
            if reveal {
                let _ = platform::show_in_folder(&path);
            } else if open {
                let _ = platform::open_target(&path);
            } else {
                self.push_toast(format!("Already downloaded: {}", topic.title));
            }
            return;
        }
        let Some(client) = self.client.clone() else {
            self.push_toast("Offline — cannot download file");
            return;
        };
        let topic_id = topic.topic_id;
        let title = topic.title.clone();
        self.downloading.insert(topic_id);
        let transfer_id = self.transfers.begin(title.clone());
        self.spawn_bg(move |tx, waker| {
            let res = client
                .download_with_progress(
                    &topic,
                    transfer::reporter(transfer_id, tx.clone(), waker.clone()),
                )
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(AppMsg::TopicDownloaded {
                transfer_id,
                topic_id,
                title,
                revision: rev,
                open,
                reveal,
                result: res,
            });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn download_visible_resources(&mut self) {
        let Some(client) = self.client.clone() else {
            self.push_toast("Offline — cannot download files");
            return;
        };
        let topics: Vec<Arc<Topic>> = self
            .rows
            .iter()
            .filter(|r| r.topic.file() && !r.is_cached)
            .map(|r| Arc::clone(&r.topic))
            .collect();
        if topics.is_empty() {
            self.push_toast("All visible files are already downloaded");
            return;
        }
        self.push_toast(format!("Downloading {} files…", topics.len()));
        self.spawn_bg(move |tx, waker| {
            let mut count = 0;
            let mut failed = 0;
            for t in topics {
                match client.download(&t) {
                    Ok(_) => count += 1,
                    Err(_) => failed += 1,
                }
            }
            let _ = tx.send_blocking(AppMsg::BatchDownloadDone { count, failed });
            if let Some(w) = &waker {
                w();
            }
        });
    }

    pub fn start_course_offline_sync(&mut self) {
        let Some(course) = &self.course else { return };
        let Some(toc) = self.toc.clone() else { return };
        let Some(client) = self.client.clone() else {
            self.push_toast("Offline — sign in to sync course");
            return;
        };
        let course_id = course.id;
        let mut topics = Vec::new();
        fn collect(ms: &[Module], out: &mut Vec<Topic>) {
            for m in ms {
                for t in &m.topics {
                    if t.file() && !t.is_locked {
                        out.push(t.clone());
                    }
                }
                collect(&m.modules, out);
            }
        }
        collect(&toc.modules, &mut topics);
        let total = topics.len();
        if total == 0 {
            self.push_toast("No downloadable files in this course");
            return;
        }
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.course_sync = Some(CourseSyncState {
            course_id,
            completed: 0,
            total,
            cancel: Arc::clone(&cancel),
        });
        self.spawn_bg(move |tx, waker| {
            let send = |m: AppMsg| {
                let _ = tx.send_blocking(m);
                if let Some(w) = &waker {
                    w();
                }
            };
            let mut completed = 0;
            for t in topics {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    send(AppMsg::SyncDone {
                        course_id,
                        completed,
                        cancelled: true,
                    });
                    return;
                }
                let rev = cache::topic_revision(&t);
                let saved = client.download(&t).ok().map(|p| (t.topic_id, p, rev));
                completed += 1;
                send(AppMsg::SyncProgress {
                    course_id,
                    completed,
                    total,
                    topic_id: saved,
                });
            }
            send(AppMsg::SyncDone {
                course_id,
                completed,
                cancelled: false,
            });
        });
    }

    pub fn cancel_course_offline_sync(&mut self) {
        if let Some(sync) = &self.course_sync {
            sync.cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn run_palette_action(&mut self, action: PaletteAction) {
        self.palette_open = false;
        self.palette_edit.clear();
        self.palette_selected = 0;
        match action {
            PaletteAction::View(v) => self.set_view(v),
            PaletteAction::Course(id) => {
                if let Some(c) = self.courses.iter().find(|c| c.id == id).cloned() {
                    self.open_course(c);
                }
            }
            PaletteAction::Topic(cid, tid) => self.jump_to_topic(cid, tid),
            PaletteAction::Refresh => self.refresh(),
            PaletteAction::BrowserLogin => self.start_browser_login(false),
            PaletteAction::CookieModal => self.cookie_modal = true,
            PaletteAction::Settings => self.open_settings(),
            PaletteAction::Onboarding => self.open_onboarding(),
            PaletteAction::ToggleProseFont => {
                self.state.reader_prose_font = !self.state.reader_prose_font;
                self.state.save();
            }
        }
    }

    fn poll(&mut self, now_secs: f64, tx: &mut Tx) -> bool {
        let mut changed = false;

        // A resize or monitor-density change can require sharper pages without
        // changing the scroll window or PDF zoom. The view wakes us with new metrics.
        if self.doc_preview.as_ref().is_some_and(|prev| {
            prev.pdf_path.is_some()
                && !prev.text_mode
                && (prev.zoom_target - prev.zoom).abs() <= 0.0008
                && prev.zoom_reraster_at.is_none()
        }) {
            self.ensure_preview_pages();
        }

        if self.ui_zoom.tick(now_secs) {
            // Ease the scale only; each frame's layout must follow it directly.
            tx.instant();
            changed = true;
            if self.ui_zoom.is_animating() {
                tx.wake_after(Duration::ZERO);
            } else {
                // Write once after the ease finishes, never on each wheel/frame.
                self.save_ui_zoom();
            }
        }

        if self.tick_preview_zoom(now_secs, tx) {
            changed = true;
        }

        // Re-render as soon as async ImageCache decodes finish (thumbnails, avatars, inline images)
        if !self.pending_image_decodes.is_empty() {
            let before = self.pending_image_decodes.len();
            self.pending_image_decodes.retain(|p| {
                self.decoded_images
                    .get(p)
                    .is_some_and(|img| !img.is_ready())
            });
            if self.pending_image_decodes.len() != before {
                changed = true;
            }
        }

        // Auto-dismiss toast after 4.0 seconds
        if let Some((_, at)) = &self.toast
            && at.elapsed() >= Duration::from_secs(4)
        {
            self.toast = None;
            changed = true;
        }

        // Poll system theme changes every ~2s using lightweight ThemeStamp (zero subprocesses on Linux)
        if now_secs - self.last_theme_poll >= 2.0 {
            self.last_theme_poll = now_secs;
            if self.state.theme_override.is_none() {
                let stamp = theme::ThemeStamp::current(&theme::theme_source_path());
                if stamp != self.theme_stamp {
                    self.theme_stamp = stamp;
                    let loaded = theme::Theme::load_with_overrides(
                        None,
                        self.state.ui_font_override.as_deref(),
                        self.state.ui_font_size,
                    );
                    if *palette() != loaded {
                        theme::apply(loaded);
                        changed = true;
                    }
                }
            }
        }

        while let Ok(msg) = self.rx_msg.try_recv() {
            changed = true;
            match msg {
                AppMsg::StartupCached(courses) => {
                    self.apply_cached_courses(courses);
                }
                AppMsg::StartupHydrated(h) => {
                    self.has_saved_credentials = h.has_saved_credentials;
                    for (cid, path) in h.images {
                        self.images.entry(cid).or_insert_with(|| path.clone());
                        if self.visible_courses_cache.iter().any(|c| c.id == cid) {
                            self.ensure_course_image_loaded(path);
                        }
                    }
                    for (cid, toc) in h.content {
                        self.content_cache.entry(cid).or_insert(toc);
                    }
                    for (cid, news) in h.news {
                        self.news_cache.entry(cid).or_insert(news);
                    }
                    for (cid, act) in h.activity {
                        self.activity_cache.entry(cid).or_insert(act);
                    }
                    for (cid, grades) in h.grades {
                        self.grades_cache.entry(cid).or_insert(grades);
                    }
                    for (cid, deadlines) in h.deadlines {
                        self.deadlines_cache.entry(cid).or_insert(deadlines);
                    }
                    self.bump_data_rev();
                    if let Some(cid) = self.course.as_ref().map(|c| c.id) {
                        if self.toc.is_none() {
                            self.toc = self.content_cache.get(&cid).cloned();
                            self.rebuild_rows();
                        }
                        if let Some(posts) = self.activity_cache.get(&cid) {
                            let avatar_paths: Vec<PathBuf> = posts
                                .iter()
                                .filter_map(|p| p.author_image.clone())
                                .collect();
                            for p in avatar_paths {
                                self.ensure_avatar_loaded(p);
                            }
                        }
                    }
                }
                AppMsg::LecturerManaged {
                    course_id,
                    generation,
                    result,
                } => {
                    self.finish_lecturer_management(course_id, generation, result);
                }
                AppMsg::LecturerPublished { course_id, result } => {
                    self.finish_lecturer_publish(course_id, result);
                }
                AppMsg::CoursesLoaded(client, courses) => {
                    if matches!(self.course_tab, CourseTab::Teaching(_))
                        && !self
                            .course
                            .as_ref()
                            .is_some_and(|c| client.is_lecturer(c.id))
                    {
                        self.course_tab = CourseTab::Activity;
                    }
                    self.client = Some(client);
                    self.courses = courses;
                    self.loading = false;
                    self.offline = false;
                    self.error = None;
                    self.silent_reauth_tried = false;
                    if self.year.is_none() {
                        self.year = self.courses.iter().filter_map(Course::year).max();
                    }
                    self.rebuild_visible_courses();
                    if let Some(cid) = self.initial_course.take()
                        && let Some(c) = self.courses.iter().find(|c| c.id == cid).cloned()
                    {
                        self.open_course(c);
                    }
                }
                AppMsg::CourseDataSynced {
                    course_id: id,
                    image,
                    toc,
                    news,
                    deadlines,
                    grades,
                } => {
                    if let Some(path) = image {
                        self.images.insert(id, path.clone());
                        if self.visible_courses_cache.iter().any(|c| c.id == id) {
                            self.ensure_course_image_loaded(path);
                        }
                    }
                    if let Some(toc) = toc {
                        self.content_cache.insert(id, Arc::clone(&toc));
                        if self.course.as_ref().map(|c| c.id) == Some(id) {
                            self.toc = Some(Arc::clone(&toc));
                            self.rebuild_rows();
                            self.ensure_content_preview_for_selected();
                            if let Some(pid) = self.initial_page.take()
                                && let Some(t) =
                                    toc.modules.iter().find_map(|m| m.find_topic(pid)).cloned()
                            {
                                self.read_page(Arc::new(t));
                            }
                        }
                    }
                    if let Some(news) = news {
                        for item in &news {
                            if !self.state.seen_announcements.contains(&item.id) {
                                self.new_announcements.insert(item.id);
                            }
                        }
                        self.news_cache.insert(id, news);
                    }
                    if let Some(deadlines) = deadlines {
                        self.deadlines_cache.insert(id, deadlines);
                    }
                    if let Some(grades) = grades {
                        self.grades_cache.insert(id, grades);
                    }
                    self.bump_data_rev();
                }
                AppMsg::CourseImage(id, path) => {
                    self.images.insert(id, path.clone());
                    self.ensure_course_image_loaded(path);
                }
                AppMsg::ContentLoaded(id, toc) => {
                    self.content_cache.insert(id, Arc::clone(&toc));
                    self.bump_data_rev();
                    if self.course.as_ref().map(|c| c.id) == Some(id) {
                        self.toc = Some(Arc::clone(&toc));
                        self.rebuild_rows();
                        self.ensure_content_preview_for_selected();
                        if let Some(pid) = self.initial_page.take()
                            && let Some(t) =
                                toc.modules.iter().find_map(|m| m.find_topic(pid)).cloned()
                        {
                            self.read_page(Arc::new(t));
                        }
                    }
                }
                AppMsg::NewsLoaded(id, news) => {
                    for item in &news {
                        if !self.state.seen_announcements.contains(&item.id) {
                            self.new_announcements.insert(item.id);
                        }
                    }
                    self.news_cache.insert(id, news);
                    self.bump_data_rev();
                }
                AppMsg::ActivityLoaded(id, items) => {
                    if self.course.as_ref().map(|c| c.id) == Some(id) {
                        for post in &items {
                            if let Some(p) = &post.author_image {
                                self.ensure_avatar_loaded(p.clone());
                            }
                        }
                    }
                    self.activity_cache.insert(id, items);
                }
                AppMsg::GradesLoaded(id, grades) => {
                    self.grades_cache.insert(id, grades);
                    self.bump_data_rev();
                }
                AppMsg::DeadlinesLoaded(id, deadlines) => {
                    self.deadlines_cache.insert(id, deadlines);
                    self.bump_data_rev();
                }
                AppMsg::AuthFinished { silent, result } => {
                    self.auth_in_progress = false;
                    self.status_message = None;
                    match result {
                        Ok(auth::LoginOutcome::SignedIn) => {
                            self.cookie_modal = false;
                            self.cookie_modal_error = None;
                            self.error = None;
                            self.onboarding_signed_in = true;
                            if self.onboarding_open && self.onboarding_step == 1 {
                                self.onboarding_step = 2;
                            }
                            self.push_toast("Signed in to LearningZone");
                            self.refresh();
                        }
                        Ok(auth::LoginOutcome::InvalidCredentials) => {
                            let msg = "Saved DMU credentials were rejected. Update them in Settings or sign in via browser.".to_owned();
                            self.error = Some(msg.clone());
                            self.cookie_modal = true;
                            self.cookie_modal_error = Some(msg);
                        }
                        Ok(auth::LoginOutcome::MfaRequired) => {
                            if silent {
                                self.start_browser_login(false);
                                self.status_message =
                                    Some("MFA approval needed — complete in browser…".into());
                            } else {
                                self.cookie_modal_error =
                                    Some("MFA approval did not complete.".into());
                            }
                        }
                        Ok(auth::LoginOutcome::NeedsInteractive(reason)) => {
                            if silent {
                                if self.has_saved_credentials {
                                    self.start_browser_login(false);
                                    self.status_message =
                                        Some(format!("Auto sign-in needs browser ({reason})…"));
                                } else {
                                    self.error = Some(
                                        "Your DMU session needs sign-in. Click Sign in to continue."
                                            .into(),
                                    );
                                }
                            } else {
                                self.cookie_modal_error =
                                    Some(format!("Browser sign-in did not complete ({reason})."));
                            }
                        }
                        Err(e) => {
                            if !silent {
                                self.cookie_modal_error = Some(e.clone());
                            }
                            self.error = Some(e);
                        }
                    }
                }
                AppMsg::ReaderPageLoaded { nav, key, result } => {
                    if nav == self.navigation {
                        match result {
                            Ok(doc) => {
                                if self.page_cache.len() >= 24
                                    && let Some(evict) = self.page_cache.keys().next().cloned()
                                {
                                    self.page_cache.remove(&evict);
                                }
                                self.page_cache.insert(key, Arc::clone(&doc));
                                let imgs: Vec<String> = doc
                                    .blocks
                                    .iter()
                                    .filter_map(|b| match b {
                                        reader::Block::Image { url, .. } => Some(url.clone()),
                                        _ => None,
                                    })
                                    .collect();
                                if let Some(r) = &mut self.reader {
                                    r.document = Some(doc);
                                    r.loading = false;
                                    r.error = None;
                                }
                                if !imgs.is_empty() {
                                    self.fetch_reader_images(imgs);
                                }
                            }
                            Err(e) => {
                                if let Some(r) = &mut self.reader {
                                    r.loading = false;
                                    r.error = Some(e);
                                }
                            }
                        }
                    }
                }
                AppMsg::ReaderImageLoaded { url, path } => {
                    self.page_images.insert(url, path.clone());
                    self.ensure_image_loaded(path);
                }
                AppMsg::DocPreviewProgress { nav, progress } => {
                    if nav == self.navigation
                        && let Some(prev) = &mut self.doc_preview
                    {
                        prev.progress = Some(progress);
                    }
                }
                AppMsg::DocPreviewReady {
                    nav,
                    local_path,
                    pdf_path,
                    office,
                    total_pages,
                    layouts,
                    error,
                } => {
                    if nav == self.navigation
                        && let Some(prev) = &mut self.doc_preview
                    {
                        if !local_path.as_os_str().is_empty() {
                            let rev = cache::topic_revision(&prev.topic);
                            self.downloads
                                .record(prev.topic.topic_id, local_path.clone(), rev);
                            self.cached_topics.insert(prev.topic.topic_id);
                            prev.local_path = Some(local_path);
                        }
                        prev.pdf_path = pdf_path;
                        prev.office = office;
                        prev.total_pages = total_pages;
                        let init_end = total_pages.min(preview::INITIAL_RENDER_PAGES);
                        prev.in_flight_pages = (0..init_end).collect();
                        prev.page_texts = layouts
                            .iter()
                            .map(preview::PdfPageLayout::plain_text)
                            .collect();
                        prev.page_layouts = layouts;
                        prev.sync_ranges_from_scroll();
                        if total_pages > 0 {
                            prev.page_label.set(format!("1 / {total_pages}"));
                        }
                        prev.loading = false;
                        prev.progress = None;
                        if prev.pdf_path.is_none() || total_pages == 0 || error.is_some() {
                            prev.loading_more = false;
                            prev.in_flight_pages.clear();
                        }
                        prev.error = error;
                    }
                }
                AppMsg::DocPreviewLayoutsReady { nav, layouts } => {
                    if nav == self.navigation
                        && let Some(prev) = &mut self.doc_preview
                        && layouts.len() == prev.total_pages
                    {
                        prev.page_texts = layouts
                            .iter()
                            .map(preview::PdfPageLayout::plain_text)
                            .collect();
                        prev.page_layouts = layouts;
                    }
                }
                AppMsg::DocPreviewPage {
                    nav,
                    zoom_gen,
                    page_ix,
                    pixels,
                    aspect,
                } => {
                    if nav == self.navigation
                        && let Some(prev) = &mut self.doc_preview
                        && prev.zoom_gen == zoom_gen
                    {
                        if let Some(layout) = prev.page_layouts.get_mut(page_ix)
                            && (layout.aspect - aspect).abs() > 0.01
                        {
                            layout.aspect = aspect;
                        }
                        prev.page_images.insert(page_ix, pixels);
                        prev.fresh_pages.insert(page_ix);
                        prev.in_flight_pages.remove(&page_ix);
                        prev.failed_attempts.remove(&page_ix);
                        prev.failed_pages.remove(&page_ix);
                        let image_bytes = |pixels: &Pixels| {
                            let (w, h) = pixels.size();
                            // Include the filtered mip chain (about 1/3 extra).
                            w as usize * h as usize * 4 * 4 / 3
                        };
                        let mut cached_bytes: usize =
                            prev.page_images.values().map(image_bytes).sum();
                        while prev.page_images.len() > preview::MAX_CACHED_PREVIEW_PAGES
                            || cached_bytes > preview::MAX_CACHED_PREVIEW_BYTES
                        {
                            let center = (prev.desired_range.0 + prev.desired_range.1) / 2;
                            let Some(evict_ix) = prev
                                .page_images
                                .keys()
                                .copied()
                                .filter(|&k| {
                                    k != page_ix
                                        && !(prev.desired_range.0..prev.desired_range.1)
                                            .contains(&k)
                                })
                                .max_by_key(|&k| k.abs_diff(center))
                            else {
                                break;
                            };
                            if let Some(pixels) = prev.page_images.remove(&evict_ix) {
                                cached_bytes = cached_bytes.saturating_sub(image_bytes(&pixels));
                            }
                            prev.fresh_pages.remove(&evict_ix);
                        }
                        prev.loaded_pages = prev.page_images.len();
                    }
                }
                AppMsg::DocPreviewBatchDone {
                    nav,
                    render_gen,
                    requested_pages,
                } => {
                    if nav == self.navigation
                        && let Some(prev) = &mut self.doc_preview
                        && prev.render_gen == render_gen
                    {
                        prev.loading_more = false;
                        prev.in_flight_pages.clear();
                        for ix in requested_pages {
                            if !prev.fresh_pages.contains(&ix) {
                                let attempts = prev.failed_attempts.entry(ix).or_insert(0);
                                *attempts = attempts.saturating_add(1);
                                if *attempts >= 2 {
                                    prev.failed_pages.insert(ix);
                                }
                            }
                        }
                        self.ensure_preview_pages();
                    }
                }
                AppMsg::DocPreviewEnsurePages {
                    nav,
                    vis_start,
                    vis_end,
                    start,
                    end,
                } => {
                    if nav == self.navigation
                        && let Some(prev) = &mut self.doc_preview
                    {
                        prev.visible_range = (
                            vis_start.min(prev.total_pages),
                            vis_end.min(prev.total_pages),
                        );
                        prev.desired_range =
                            (start.min(prev.total_pages), end.min(prev.total_pages));
                        self.ensure_preview_pages();
                    }
                }
                AppMsg::ContentPreviewProgress { topic_id, progress } => {
                    self.content_preview_progress.insert(topic_id, progress);
                }
                AppMsg::ContentPreviewCached {
                    topic_id,
                    rev,
                    path,
                } => {
                    self.downloads.record(topic_id, path, rev);
                    self.cached_topics.insert(topic_id);
                }
                AppMsg::ContentPreviewReady { topic_id, preview } => {
                    self.content_preview_pending.remove(&topic_id);
                    self.content_preview_progress.remove(&topic_id);
                    if self.content_previews.len() >= 6
                        && let Some(evict) = self
                            .content_previews
                            .keys()
                            .find(|&&k| k != topic_id)
                            .copied()
                    {
                        self.content_previews.remove(&evict);
                    }
                    self.content_previews.insert(topic_id, preview);
                }
                AppMsg::ContentPreviewLoadMore { topic_id } => {
                    self.load_more_content_preview_pages(topic_id);
                }
                AppMsg::ContentPreviewMorePages {
                    topic_id,
                    pages,
                    done,
                } => {
                    if let Some(ContentPreview::Pdf {
                        pages: existing,
                        loading_more,
                        ..
                    }) = self.content_previews.get_mut(&topic_id)
                    {
                        existing.extend(pages);
                        if done {
                            *loading_more = false;
                        }
                    }
                }
                AppMsg::AssessmentLoadProgress { nav, progress } => {
                    if nav == self.navigation {
                        self.assessment_load_progress = Some(progress);
                    }
                }
                AppMsg::AssignmentLoaded { nav, result } => {
                    if let Ok(detail) = &result {
                        self.update_assignment_status(
                            detail.course_id,
                            detail.id,
                            detail.submitted,
                            detail.score.clone(),
                        );
                    }
                    if nav == self.navigation
                        && let Some(a) = &mut self.assignment
                    {
                        a.loading = false;
                        match result {
                            Ok(detail) => {
                                if !detail.instructions_html.is_empty() {
                                    let base = url::Url::parse(BASE).unwrap();
                                    a.instructions_doc = Some(Arc::new(reader::Document::parse(
                                        &detail.instructions_html,
                                        base,
                                    )));
                                }
                                a.detail = Some(detail);
                            }
                            Err(e) => a.error = Some(e),
                        }
                    }
                }
                AppMsg::AssignmentSubmitted {
                    nav,
                    course_id,
                    folder_id,
                    result,
                } => {
                    // The upload belongs to the assignment, even if the user navigated away.
                    let active = nav == self.navigation
                        && self
                            .assignment
                            .as_ref()
                            .is_some_and(|a| a.course_id == course_id && a.folder_id == folder_id);
                    if active && let Some(a) = &mut self.assignment {
                        a.submitting = false;
                    }
                    match result {
                        Ok(()) => {
                            self.update_assignment_status(course_id, folder_id, true, None);
                            if let Some(a) = &mut self.assignment
                                && a.course_id == course_id
                                && a.folder_id == folder_id
                            {
                                if let Some(detail) = &mut a.detail {
                                    detail.submitted = true;
                                }
                                if active {
                                    a.success = Some(
                                        "Assignment submitted! Refreshing submission history…"
                                            .into(),
                                    );
                                    a.selected_files.clear();
                                    a.show_submission_form = false;
                                    self.assignment_comment_edit.clear();
                                }
                            }
                            self.push_toast("Assignment submitted!");
                        }
                        Err(e) => {
                            if active && let Some(a) = &mut self.assignment {
                                a.error = Some(e);
                            } else {
                                self.push_toast(format!("Assignment submission failed: {e}"));
                            }
                        }
                    }
                }
                AppMsg::AssignmentSubmissionRefreshed {
                    course_id,
                    folder_id,
                    result,
                } => {
                    match result {
                        Ok(mut detail) => {
                            // A successful POST confirms submission even if the history endpoint
                            // has not caught up yet.
                            detail.submitted = true;
                            self.update_assignment_status(
                                course_id,
                                folder_id,
                                true,
                                detail.score.clone(),
                            );
                            if let Some(a) = &mut self.assignment
                                && a.course_id == course_id
                                && a.folder_id == folder_id
                            {
                                a.detail = Some(detail);
                                a.success = Some("Assignment submitted successfully!".into());
                            }
                        }
                        Err(e) => {
                            if let Some(a) = &mut self.assignment
                                && a.course_id == course_id
                                && a.folder_id == folder_id
                            {
                                a.success = Some(format!(
                                    "Assignment submitted, but submission history could not be refreshed: {e}"
                                ));
                            }
                            self.push_toast(
                                "Assignment submitted; could not refresh submission history.",
                            );
                        }
                    }
                }
                AppMsg::QuizSummaryLoaded { nav, result } => {
                    if nav == self.navigation
                        && let Some(qs) = &mut self.quiz
                    {
                        qs.loading = false;
                        match result {
                            Ok(summary) => qs.summary = Some(summary),
                            Err(e) => qs.error = Some(e),
                        }
                    }
                }
                AppMsg::QuizPageLoaded { nav, result } => {
                    if nav == self.navigation
                        && let Some(qs) = &mut self.quiz
                    {
                        qs.loading = false;
                        match result {
                            Ok(data) => {
                                let imgs: Vec<String> = data
                                    .questions
                                    .iter()
                                    .filter_map(|q| q.prompt_doc.as_ref())
                                    .flat_map(|d| d.blocks.iter())
                                    .filter_map(|b| match b {
                                        reader::Block::Image { url, .. } => Some(url.clone()),
                                        _ => None,
                                    })
                                    .collect();
                                if qs.started_at.is_none() {
                                    qs.started_at = Some(Instant::now());
                                }
                                qs.focused_question = 0;
                                if let Some(first) = data.questions.first()
                                    && first.kind == quiz::QuestionKind::TextInput
                                {
                                    self.quiz_text_edit = TextEdit::new(&first.text_answer);
                                }
                                qs.page_data = Some(data);
                                qs.error = None;
                                if !imgs.is_empty() {
                                    self.fetch_reader_images(imgs);
                                }
                            }
                            Err(e) => qs.error = Some(e),
                        }
                    }
                }
                AppMsg::QuizSaved { nav, result } => {
                    if nav == self.navigation
                        && let Some(qs) = &mut self.quiz
                    {
                        qs.saving = false;
                        match result {
                            Ok(()) => {
                                if let Some(data) = &mut qs.page_data {
                                    for q in &mut data.questions {
                                        if q.is_answered() {
                                            q.saved = true;
                                        }
                                    }
                                }
                            }
                            Err(e) => self.push_toast(format!("Auto-save error: {e}")),
                        }
                    }
                }
                AppMsg::QuizSubmitted { nav, result } => {
                    if nav == self.navigation
                        && let Some(qs) = &mut self.quiz
                    {
                        qs.submitting = false;
                        qs.confirm_submit = false;
                        match result {
                            Ok(()) => {
                                qs.submitted = true;
                                self.push_toast("Quiz submitted!");
                            }
                            Err(e) => {
                                qs.error = Some(e.clone());
                                self.push_toast(format!("Submit failed: {e}"));
                            }
                        }
                    }
                }
                AppMsg::CourseQuizzesLoaded { course_id, items } => {
                    self.course_quizzes_loading.remove(&course_id);
                    self.course_quizzes.insert(course_id, items);
                }
                AppMsg::QuizAttemptResultLoaded { nav, result } => {
                    if nav == self.navigation
                        && let Some(qs) = &mut self.quiz
                    {
                        qs.loading = false;
                        match result {
                            Ok(res) => {
                                let imgs: Vec<String> = res
                                    .questions
                                    .iter()
                                    .filter_map(|q| q.prompt_doc.as_ref())
                                    .flat_map(|d| d.blocks.iter())
                                    .filter_map(|b| match b {
                                        reader::Block::Image { url, .. } => Some(url.clone()),
                                        _ => None,
                                    })
                                    .collect();
                                qs.attempt_result = Some(res);
                                qs.error = None;
                                if !imgs.is_empty() {
                                    self.fetch_reader_images(imgs);
                                }
                            }
                            Err(e) => qs.error = Some(e),
                        }
                    }
                }
                AppMsg::TopicDownloaded {
                    transfer_id,
                    topic_id,
                    title,
                    revision,
                    open,
                    reveal,
                    result,
                } => {
                    self.transfers.finish(transfer_id);
                    self.downloading.remove(&topic_id);
                    match result {
                        Ok(path) => {
                            self.downloads.record(topic_id, path.clone(), revision);
                            self.cached_topics.insert(topic_id);
                            self.rebuild_rows();
                            if reveal {
                                let _ = platform::show_in_folder(&path);
                                self.push_toast(format!("Showing {title}"));
                            } else if open {
                                let _ = platform::open_target(&path);
                                self.push_toast(format!("Opened {title}"));
                            } else {
                                self.push_toast(format!("Downloaded {title}"));
                            }
                        }
                        Err(e) => self.push_toast(format!("Download failed: {e}")),
                    }
                }
                AppMsg::BatchDownloadDone { count, failed } => {
                    self.rebuild_rows();
                    if failed == 0 {
                        self.push_toast(format!("Downloaded {count} files"));
                    } else {
                        self.push_toast(format!("Downloaded {count} files ({failed} failed)"));
                    }
                }
                AppMsg::SyncProgress {
                    course_id,
                    completed,
                    total,
                    topic_id,
                } => {
                    if let Some((tid, path, rev)) = topic_id {
                        self.downloads.record_unsaved(tid, path, rev);
                        self.cached_topics.insert(tid);
                    }
                    if let Some(sync) = &mut self.course_sync
                        && sync.course_id == course_id
                    {
                        sync.completed = completed;
                        sync.total = total;
                    }
                }
                AppMsg::SyncDone {
                    course_id: _,
                    completed,
                    cancelled,
                } => {
                    self.downloads.save();
                    self.course_sync = None;
                    self.rebuild_rows();
                    self.push_toast(if cancelled {
                        format!("Sync cancelled after {completed} files")
                    } else {
                        format!("Offline sync complete ({completed} files)")
                    });
                }
                AppMsg::UpdateChecked { manual, result } => {
                    self.update_checking = false;
                    match result {
                        Ok(updater::UpdateCheckResult::Available(info)) => {
                            let ver = info.version.clone();
                            self.update_status = Some(format!("RustZone v{ver} is available"));
                            self.update_available = Some(info);
                            if manual {
                                self.update_dismissed = false;
                                self.push_toast(format!("RustZone v{ver} is available"));
                            }
                        }
                        Ok(updater::UpdateCheckResult::UpToDate) => {
                            self.update_available = None;
                            if manual {
                                self.update_status = Some(format!(
                                    "You're up to date (v{})",
                                    updater::CURRENT_VERSION
                                ));
                                self.push_toast(format!(
                                    "RustZone v{} is up to date",
                                    updater::CURRENT_VERSION
                                ));
                            }
                        }
                        Err(e) => {
                            if manual {
                                self.update_status = Some(format!("Update check failed: {e}"));
                                self.push_toast("Could not check for updates");
                            }
                        }
                    }
                }
                AppMsg::UpdateProgress(progress) => {
                    let detail = match progress.total {
                        Some(t) if progress.downloaded > 0 => format!(
                            " ({} / {})",
                            cache::format_bytes(progress.downloaded),
                            cache::format_bytes(t)
                        ),
                        _ if progress.downloaded > 0 => {
                            format!(" ({})", cache::format_bytes(progress.downloaded))
                        }
                        _ => String::new(),
                    };
                    self.update_status = Some(format!("{}{}", progress.stage, detail));
                    self.update_progress = Some(progress);
                }
                AppMsg::UpdateInstallFinished(result) => {
                    self.update_installing = false;
                    self.update_progress = None;
                    self.status_message = None;
                    match result {
                        Ok(updater::InstallOutcome::Restarting(msg)) => {
                            self.update_status = Some(msg.clone());
                            self.push_toast(msg);
                            std::thread::spawn(|| {
                                std::thread::sleep(Duration::from_millis(350));
                                std::process::exit(0);
                            });
                        }
                        Ok(updater::InstallOutcome::ManualAction(msg)) => {
                            self.update_status = Some(msg.clone());
                            self.push_toast(msg);
                        }
                        Err(e) => {
                            self.update_status = Some(format!("Update failed: {e}"));
                            self.push_toast(format!("Update failed: {e}"));
                        }
                    }
                }
                AppMsg::SettingsInfoLoaded {
                    themes,
                    fonts,
                    cache_stats,
                    has_saved_credentials,
                } => {
                    self.available_themes = themes;
                    if let Some(f) = fonts {
                        self.available_fonts = f;
                    }
                    self.cache_stats = cache_stats;
                    self.has_saved_credentials = has_saved_credentials;
                }
                AppMsg::PullRefresh => {
                    if !self.loading && !self.auth_in_progress {
                        self.refresh();
                    }
                }
                AppMsg::AssignmentFileCached { url, path } => {
                    self.downloads
                        .record(cache::assignment_file_id(&url), path, String::new());
                }
                AppMsg::TransferProgress {
                    id,
                    downloaded,
                    total,
                } => {
                    self.transfers.update(id, downloaded, total);
                }
                AppMsg::TransferFinished { id, message } => {
                    if self.transfers.finish(id) {
                        self.push_toast(message);
                    }
                }
                AppMsg::Toast(msg) => self.push_toast(msg),
                AppMsg::SilentReauthCheckResult {
                    can_reauth,
                    original_error,
                } => {
                    if can_reauth && !self.auth_in_progress {
                        self.error = None;
                        self.start_browser_login(true);
                    } else {
                        self.error = Some(original_error);
                    }
                }
                AppMsg::Error(e) => {
                    self.loading = false;
                    self.offline = true;
                    if looks_like_auth_error(&e)
                        && !self.silent_reauth_tried
                        && !self.auth_in_progress
                    {
                        self.silent_reauth_tried = true;
                        if self.has_saved_credentials {
                            self.error = None;
                            self.start_browser_login(true);
                        } else {
                            // Check saved WebView/browser profile off the UI thread so Android
                            // CookieManager.getInstance() never cold-loads Chromium on the main thread.
                            let orig = e;
                            self.spawn_bg(move |tx, waker| {
                                let can_reauth = auth::has_saved_profile();
                                let _ = tx.send_blocking(AppMsg::SilentReauthCheckResult {
                                    can_reauth,
                                    original_error: orig,
                                });
                                if let Some(w) = waker {
                                    w();
                                }
                            });
                        }
                    } else {
                        self.error = Some(e);
                    }
                }
            }
        }
        changed
    }

    fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.lecturer.content_add_open && self.content_add_key(event, tx) { return true; }
        if self.view == View::Course
            && (matches!(self.course_tab, CourseTab::Teaching(_))
                || (self.course_tab == CourseTab::Content
                    && matches!(self.lecturer.content_mode, lecturer::ContentMode::Create | lecturer::ContentMode::Manage)))
            && self.doc_preview.is_none()
            && self.reader.is_none()
            && event.is_command('s')
        {
            match self.lecturer.manage.tab {
                lecturer_manage::ManageTab::Create => self.save_lecturer_draft(),
                lecturer_manage::ManageTab::Items => self.save_lecturer_changes(),
                lecturer_manage::ManageTab::Marking => self.save_lecturer_feedback(false),
                lecturer_manage::ManageTab::Classlist => {}
            }
            return true;
        }
        if self.context_menu.is_some() {
            return self.context_key(event, tx);
        }
        if event.is_command('v') && self.paste_lecturer_attachments() { return true; }
        // Global Cmd/Ctrl shortcuts
        if event.is_command('v')
            && self.assignment.is_some()
            && self.doc_preview.is_none()
            && self.reader.is_none()
            && !self.palette_open
        {
            let added = self.paste_assignment_files();
            if added > 0 {
                return true;
            }
            if !tx.text_focused() {
                self.push_toast("No file on clipboard to attach");
                return true;
            }
        }

        // Copy / Select-All for rendered PDF preview
        if event.is_command('c')
            && self.doc_preview.is_some()
            && !self.palette_open
            && !tx.text_focused()
            && let Some(selected) = self.preview_selected_text()
        {
            tx.copy(selected);
            self.push_toast("Copied to clipboard");
            return true;
        }
        if event.is_command('a')
            && self
                .doc_preview
                .as_ref()
                .is_some_and(|p| !p.text_mode && p.office.is_none())
            && !self.palette_open
            && !tx.text_focused()
            && self.select_all_preview_text()
        {
            return true;
        }

        if event.is_command('k') {
            self.palette_open = !self.palette_open;
            if self.palette_open {
                self.palette_edit.clear();
                self.palette_selected = 0;
                tx.focus("palette/input", false);
            } else {
                tx.blur();
            }
            return true;
        }
        if event.is_command('r') {
            self.refresh();
            return true;
        }
        if event.is_command(',') {
            self.open_settings();
            return true;
        }
        if event.is_command('s') && self.note_editor.is_some() {
            self.save_and_close_note_editor();
            return true;
        }
        if event.is_command('+') || event.is_command('=') {
            if self.doc_preview.is_some() {
                self.set_preview_zoom_target(1.18, None);
            } else {
                self.adjust_ui_font_size(1.0);
            }
            return true;
        }
        if event.is_command('-') {
            if self.doc_preview.is_some() {
                self.set_preview_zoom_target(1.0 / 1.18, None);
            } else {
                self.adjust_ui_font_size(-1.0);
            }
            return true;
        }
        if event.is_command('0') {
            if self.doc_preview.is_some() {
                self.set_preview_zoom_target(0.0, None);
            } else {
                self.reset_ui_font_size();
            }
            return true;
        }

        // Escape dismisses topmost overlay / modal / viewer
        if event.key == Key::Escape {
            if self.lightbox_image.is_some() {
                self.lightbox_image = None;
                return true;
            }
            if self.palette_open {
                self.palette_open = false;
                tx.blur();
                return true;
            }
            if self.help_open {
                self.help_open = false;
                return true;
            }
            if self.note_editor.is_some() {
                self.save_and_close_note_editor();
                return true;
            }
            if self.settings_modal {
                self.settings_modal = false;
                return true;
            }
            if self.cookie_modal {
                self.cookie_modal = false;
                return true;
            }
            if self.searching {
                self.searching = false;
                self.search_edit.clear();
                self.rebuild_visible_courses();
                self.rebuild_rows();
                tx.blur();
                return true;
            }
            if let Some(prev) = &mut self.doc_preview {
                if prev.selection.take().is_some() {
                    prev.drag_anchor = None;
                    return true;
                }
                self.close_doc_preview();
                return true;
            }
            if self.reader.is_some() {
                self.close_reader();
                return true;
            }
            if let Some(qs) = &mut self.quiz {
                if qs.confirm_submit {
                    qs.confirm_submit = false;
                } else {
                    self.close_quiz();
                }
                return true;
            }
            if self.assignment.is_some() {
                self.close_assignment();
                return true;
            }
            if self.onboarding_open {
                self.onboarding_open = false;
                return true;
            }
            if self.view == View::Course {
                self.home();
                return true;
            }
            if self.view != View::Courses {
                self.set_view(View::Courses);
                return true;
            }
            return false;
        }

        // Command palette navigation
        if self.palette_open {
            match &event.key {
                Key::Down => {
                    let results = self.palette_results();
                    if !results.is_empty() {
                        self.palette_selected = (self.palette_selected + 1) % results.len();
                    }
                    return true;
                }
                Key::Up => {
                    let results = self.palette_results();
                    if !results.is_empty() {
                        self.palette_selected =
                            (self.palette_selected + results.len() - 1) % results.len();
                    }
                    return true;
                }
                Key::Enter => {
                    let results = self.palette_results();
                    if let Some(item) = results.get(self.palette_selected) {
                        self.run_palette_action(item.action.clone());
                    }
                    return true;
                }
                _ => return false,
            }
        }

        // Ignore single-key shortcuts while typing in a text field
        if tx.text_focused() {
            return false;
        }

        // Quiz keyboard-first navigation (j/k, a-e / 1-9 to pick option, f to flag)
        if let Some(qs) = &mut self.quiz
            && let Some(data) = &qs.page_data
            && !qs.confirm_submit
            && !qs.submitted
        {
            let q_count = data.questions.len();
            if q_count > 0 {
                match &event.key {
                    Key::Down | Key::Text(_)
                        if matches!(&event.key, Key::Down)
                            || matches!(&event.key, Key::Text(t) if t == "j") =>
                    {
                        qs.focused_question = (qs.focused_question + 1).min(q_count - 1);
                        let ix = qs.focused_question;
                        tx.scroll_into_view(format!("quiz/q/{ix}"));
                        return true;
                    }
                    Key::Up | Key::Text(_)
                        if matches!(&event.key, Key::Up)
                            || matches!(&event.key, Key::Text(t) if t == "k") =>
                    {
                        qs.focused_question = qs.focused_question.saturating_sub(1);
                        let ix = qs.focused_question;
                        tx.scroll_into_view(format!("quiz/q/{ix}"));
                        return true;
                    }
                    Key::Text(t) if t == "f" => {
                        let ix = qs.focused_question;
                        self.toggle_quiz_flag(ix);
                        return true;
                    }
                    Key::Text(t) if t.len() == 1 => {
                        let ch = t.chars().next().unwrap();
                        let opt_ix = if ('1'..='9').contains(&ch) {
                            Some((ch as u8 - b'1') as usize)
                        } else {
                            None
                        };
                        if let Some(o_ix) = opt_ix {
                            let q_ix = qs.focused_question;
                            if let Some(val) = data
                                .questions
                                .get(q_ix)
                                .and_then(|q| q.options.get(o_ix))
                                .map(|o| o.value.clone())
                            {
                                self.select_quiz_option(q_ix, val);
                                return true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // PDF preview scroll & zoom shortcuts (j/k, arrows, Space/PgUp/PgDn, Shift+K/J, +, -, 0)
        if let Some(prev) = &self.doc_preview {
            let scroll_key = if prev.text_mode {
                "scroll/preview-text"
            } else {
                "scroll/preview"
            };
            match &event.key {
                Key::Down | Key::Text(_)
                    if matches!(&event.key, Key::Down)
                        || matches!(&event.key, Key::Text(t) if t == "j") =>
                {
                    if let Ok(mut g) = prev.scroll_pos.lock() {
                        g.0[1] += 180.0;
                        tx.scroll_to(scroll_key, g.0[0], g.0[1]);
                    }
                    return true;
                }
                Key::Up | Key::Text(_)
                    if matches!(&event.key, Key::Up)
                        || matches!(&event.key, Key::Text(t) if t == "k") =>
                {
                    if let Ok(mut g) = prev.scroll_pos.lock() {
                        g.0[1] = (g.0[1] - 180.0).max(0.0);
                        tx.scroll_to(scroll_key, g.0[0], g.0[1]);
                    }
                    return true;
                }
                Key::Right => {
                    if let Ok(mut g) = prev.scroll_pos.lock() {
                        g.0[0] += 140.0;
                        tx.scroll_to(scroll_key, g.0[0], g.0[1]);
                    }
                    return true;
                }
                Key::Left => {
                    if let Ok(mut g) = prev.scroll_pos.lock() {
                        g.0[0] = (g.0[0] - 140.0).max(0.0);
                        tx.scroll_to(scroll_key, g.0[0], g.0[1]);
                    }
                    return true;
                }
                Key::PageDown | Key::Text(_)
                    if matches!(&event.key, Key::PageDown)
                        || matches!(&event.key, Key::Text(t) if t == " ") =>
                {
                    if let Ok(mut g) = prev.scroll_pos.lock() {
                        let step = (g.1[1] * 0.85).max(360.0);
                        g.0[1] += step;
                        tx.scroll_to(scroll_key, g.0[0], g.0[1]);
                    }
                    return true;
                }
                Key::PageUp => {
                    if let Ok(mut g) = prev.scroll_pos.lock() {
                        let step = (g.1[1] * 0.85).max(360.0);
                        g.0[1] = (g.0[1] - step).max(0.0);
                        tx.scroll_to(scroll_key, g.0[0], g.0[1]);
                    }
                    return true;
                }
                Key::Text(t) if t == "K" || t == "+" || t == "=" => {
                    self.set_preview_zoom_target(1.18, None);
                    return true;
                }
                Key::Text(t) if t == "J" || t == "-" => {
                    self.set_preview_zoom_target(1.0 / 1.18, None);
                    return true;
                }
                Key::Text(t) if t == "0" => {
                    self.set_preview_zoom_target(0.0, None);
                    return true;
                }
                _ => {}
            }
        }

        match &event.key {
            Key::Text(t) if t == "/" => {
                self.searching = true;
                tx.focus("topbar/search", false);
                true
            }
            Key::Text(t) if t == "?" => {
                self.help_open = !self.help_open;
                true
            }
            Key::Text(t) if t == "1" => {
                if self.view == View::Course && self.reader.is_none() && self.doc_preview.is_none()
                {
                    self.set_course_tab(CourseTab::Activity);
                } else {
                    self.set_view(View::Courses);
                }
                true
            }
            Key::Text(t) if t == "2" => {
                if self.view == View::Course && self.reader.is_none() && self.doc_preview.is_none()
                {
                    self.set_course_tab(CourseTab::Content);
                } else {
                    self.set_view(View::Deadlines);
                }
                true
            }
            Key::Text(t) if t == "3" => {
                if self.view == View::Course && self.reader.is_none() && self.doc_preview.is_none()
                {
                    self.set_course_tab(CourseTab::Files);
                } else {
                    self.set_view(View::Announcements);
                }
                true
            }
            Key::Text(t) if t == "4" => {
                if self.view == View::Course && self.reader.is_none() && self.doc_preview.is_none()
                {
                    self.set_course_tab(CourseTab::Quizzes);
                } else {
                    self.set_view(View::Grades);
                }
                true
            }
            Key::Text(t) if t == "5" => {
                if self.view == View::Course && self.reader.is_none() && self.doc_preview.is_none()
                {
                    self.set_course_tab(CourseTab::Grades);
                    return true;
                }
                false
            }
            Key::Text(t) if t == "r" => {
                self.refresh();
                true
            }
            Key::Text(t) if t == "y" => self.yank_selected_file(),
            Key::Backspace => {
                if self.doc_preview.is_some() {
                    self.close_doc_preview();
                    true
                } else if self.reader.is_some() {
                    self.close_reader();
                    true
                } else if self.assignment.is_some() {
                    self.close_assignment();
                    true
                } else if self.view == View::Course {
                    self.home();
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn header(
        &self,
        is_mobile: bool,
        safe_top: f32,
        safe_left: f32,
        safe_right: f32,
        chrome_insets: rune::ChromeInsets,
    ) -> El {
        let p = palette();
        let nav_pill = |key: &str, label: &str, icon_name: &str, active: bool, target: View| {
            let fg = if active {
                contrast_text(p.accent)
            } else {
                rgb(p.muted)
            };
            motion::interactive(
                row()
                    .key(key)
                    .role("tab")
                    .px(12.0)
                    .py(6.5)
                    .items_center()
                    .gap(6.0)
                    .radius(r_md())
                    .continuous_corners()
                    .fill(if active {
                        rgb(p.accent)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if active {
                        rgb(p.accent)
                    } else {
                        tint(p.foreground, 0x10)
                    })
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.set_view(target))
                    .child(icon(icon_name, 14.0, fg))
                    .child(
                        text(label)
                            .font(font_ui(12.5, if active { 600.0 } else { 500.0 }))
                            .color(fg),
                    ),
            )
        };

        let has_subview = self.doc_preview.is_some()
            || self.reader.is_some()
            || self.quiz.is_some()
            || self.assignment.is_some();

        let left = if let Some(course) = &self.course
            && (self.view == View::Course || has_subview)
        {
            let back_hint = if has_subview {
                "Back to course (Esc)"
            } else {
                "Back to courses (Esc)"
            };
            row()
                .items_center()
                .gap(8.0)
                .grow(1.0)
                .min_w(0.0)
                .child(if is_mobile {
                    ui::glass_circle_button("header/back", "back", back_hint)
                        .on_press(|s: &mut RustZone| s.navigate_back())
                } else {
                    icon_button("header/back", "back", back_hint)
                        .on_press(|s: &mut RustZone| s.navigate_back())
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(course.title())
                                .font(font_ui(13.5, 600.0))
                                .color(rgb(p.foreground))
                                .truncate(),
                        )
                        .child(
                            text(course.label())
                                .font(font_ui(11.0, 400.0))
                                .color(rgb(p.muted))
                                .truncate(),
                        ),
                )
        } else if has_subview {
            let subview_title: Option<(String, Option<String>)> = if let Some(a) = &self.assignment
            {
                let t = a
                    .detail
                    .as_ref()
                    .map(|d| d.name.clone())
                    .or_else(|| a.topic.as_ref().map(|t| t.title.clone()))
                    .unwrap_or_else(|| "Assignment".into());
                let sub = self
                    .courses
                    .iter()
                    .find(|c| c.id == a.course_id)
                    .map(|c| c.title().to_owned());
                Some((t, sub))
            } else if let Some(q) = &self.quiz {
                self.courses
                    .iter()
                    .find(|c| c.id == q.course_id)
                    .map(|c| (c.title().to_owned(), Some(c.label().to_owned())))
            } else {
                None
            };

            let mut r = row()
                .items_center()
                .gap(10.0)
                .grow(1.0)
                .min_w(0.0)
                .child(if is_mobile {
                    ui::glass_circle_button("header/back", "back", "Back (Esc)")
                        .on_press(|s: &mut RustZone| s.navigate_back())
                } else {
                    icon_button("header/back", "back", "Back (Esc)")
                        .on_press(|s: &mut RustZone| s.navigate_back())
                });
            if let Some((title, subtitle)) = subview_title {
                let mut title_col = col().grow(1.0).min_w(0.0).gap(1.0).child(
                    text(title)
                        .font(font_ui(13.5, 600.0))
                        .color(rgb(p.foreground))
                        .truncate(),
                );
                if let Some(sub) = subtitle {
                    title_col = title_col.child(
                        text(sub)
                            .font(font_ui(11.0, 400.0))
                            .color(rgb(p.muted))
                            .truncate(),
                    );
                }
                r = r.child(title_col);
            }
            r
        } else if is_mobile {
            let title = match self.view {
                View::Courses => "Courses",
                View::Deadlines => "Deadlines",
                View::Announcements => "News",
                View::Grades => "Grades",
                View::Course => "Course",
            };
            text(title)
                .font(font_ui(26.0, 700.0))
                .color(rgb(p.foreground))
        } else {
            row()
                .items_center()
                .gap(4.0)
                .child(nav_pill(
                    "nav/courses",
                    "Courses",
                    "grid",
                    self.view == View::Courses,
                    View::Courses,
                ))
                .child(nav_pill(
                    "nav/deadlines",
                    "Deadlines",
                    "calendar",
                    self.view == View::Deadlines,
                    View::Deadlines,
                ))
                .child(nav_pill(
                    "nav/announcements",
                    "News",
                    "bell",
                    self.view == View::Announcements,
                    View::Announcements,
                ))
                .child(nav_pill(
                    "nav/grades",
                    "Grades",
                    "award",
                    self.view == View::Grades,
                    View::Grades,
                ))
        };

        let search_box = if self.searching || !self.query().is_empty() {
            row()
                .key("topbar/search-wrap")
                .w(if is_mobile { 156.0 } else { 240.0 })
                .h(34.0)
                .px(10.0)
                .items_center()
                .gap(6.0)
                .radius(r_md())
                .continuous_corners()
                .fill(rgb(p.panel))
                .border(1.0, tint(p.accent, 0x80))
                .motion(motion::SNAPPY)
                .child(icon("search", 13.5, rgb(p.muted)))
                .child(
                    text_input(&self.search_edit, font_ui(12.5, 400.0))
                        .key("topbar/search")
                        .label("Filter courses or resources")
                        .single_line()
                        .grow(1.0)
                        .color(rgb(p.foreground))
                        .placeholder("Filter…", rgb(p.muted))
                        .on_edit(|s: &mut RustZone| &mut s.search_edit),
                )
                .child(
                    el().key("topbar/search-clear")
                        .size(22.0, 22.0)
                        .center()
                        .radius(4.0)
                        .cursor(Cursor::Pointer)
                        .hover_fill(tint(p.foreground, 0x16))
                        .on_press_tx(|s: &mut RustZone, tx: &mut Tx| {
                            s.searching = false;
                            s.search_edit.clear();
                            s.rebuild_visible_courses();
                            s.rebuild_rows();
                            tx.blur();
                        })
                        .child(icon("close", 12.0, rgb(p.muted))),
                )
        } else if is_mobile {
            icon_button("topbar/palette-trigger", "search", "Search").on_press_tx(
                |s: &mut RustZone, tx: &mut Tx| {
                    s.palette_open = true;
                    s.palette_edit.clear();
                    s.palette_selected = 0;
                    tx.focus("palette/input", false);
                },
            )
        } else {
            motion::interactive(
                row()
                    .key("topbar/palette-trigger")
                    .h(32.0)
                    .px(10.0)
                    .items_center()
                    .gap(8.0)
                    .radius(r_md())
                    .continuous_corners()
                    .fill(rgb(p.panel))
                    .border(1.0, tint(p.foreground, 0x16))
                    .hover_fill(tint(p.foreground, 0x10))
                    .cursor(Cursor::Pointer)
                    .on_press_tx(|s: &mut RustZone, tx: &mut Tx| {
                        s.palette_open = true;
                        s.palette_edit.clear();
                        s.palette_selected = 0;
                        tx.focus("palette/input", false);
                    })
                    .child(icon("search", 13.5, rgb(p.muted)))
                    .child(
                        text("Jump or search…")
                            .font(font_ui(12.0, 400.0))
                            .color(rgb(p.muted)),
                    )
                    .child(kbd(format!("{}K", platform::MOD_PREFIX))),
            )
        };

        let is_refreshing = self.loading
            || self.auth_in_progress
            || self.reader.as_ref().is_some_and(|r| r.loading)
            || self.doc_preview.as_ref().is_some_and(|p| p.loading)
            || self.assignment.as_ref().is_some_and(|a| a.loading)
            || self.quiz.as_ref().is_some_and(|q| q.loading);
        let mut refresh_icon = icon(
            "refresh",
            16.0,
            rgb(if is_refreshing {
                p.accent
            } else {
                p.foreground
            }),
        )
        .key("header/refresh-icon");
        if is_refreshing {
            refresh_icon = refresh_icon.looping(LoopSpec::rotation(0.9));
        }

        let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
            + (((p.background >> 8) & 0xff) as f32 * 0.587)
            + ((p.background & 0xff) as f32 * 0.114);
        let is_light = bg_luma > 128.0;
        let glass_fill = if is_light {
            tint(p.panel, 0xCC)
        } else {
            tint(p.panel, 0xB8)
        };
        let glass_rim = if is_light {
            tint(0xffffff, 0x90)
        } else {
            tint(0xffffff, 0x24)
        };
        let glass_shadow = if is_light {
            tint(0x000000, 0x1A)
        } else {
            tint(0x000000, 0x3C)
        };

        let right = if is_mobile {
            let mut glass_group = row()
                .h(36.0)
                .px(4.0)
                .items_center()
                .gap(2.0)
                .radius(18.0)
                .continuous_corners()
                .fill(glass_fill)
                .border(1.0, glass_rim)
                .shadow(4.0, 14.0, glass_shadow)
                .child(search_box);
            if self.offline {
                glass_group = glass_group.child(motion::interactive(
                    row()
                        .key("header/signin")
                        .px(9.0)
                        .py(5.0)
                        .items_center()
                        .gap(5.0)
                        .radius(14.0)
                        .continuous_corners()
                        .fill(tint(p.yellow, 0x26))
                        .border(1.0, tint(p.yellow, 0x55))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut RustZone| s.cookie_modal = true)
                        .child(icon("key", 13.0, rgb(p.yellow)))
                        .child(
                            text("Sign in")
                                .font(font_ui(11.5, 600.0))
                                .color(rgb(p.yellow)),
                        ),
                ));
            }
            glass_group
                .child(
                    icon_control("header/refresh", "Refresh (R)", refresh_icon)
                        .on_press(|s: &mut RustZone| s.refresh()),
                )
                .child(
                    icon_button("header/settings", "settings", "Settings")
                        .on_press(|s: &mut RustZone| s.open_settings()),
                )
        } else {
            let mut r = row().items_center().gap(6.0).child(search_box);
            if self.offline {
                r = r.child(motion::interactive(
                    row()
                        .key("header/signin")
                        .px(10.0)
                        .py(6.0)
                        .items_center()
                        .gap(6.0)
                        .radius(r_md())
                        .continuous_corners()
                        .fill(tint(p.yellow, 0x26))
                        .border(1.0, tint(p.yellow, 0x55))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut RustZone| s.cookie_modal = true)
                        .child(icon("key", 13.5, rgb(p.yellow)))
                        .child(
                            text("Sign in")
                                .font(font_ui(12.0, 600.0))
                                .color(rgb(p.yellow)),
                        ),
                ));
            }
            r.child(
                icon_control("header/refresh", "Refresh (R)", refresh_icon)
                    .on_press(|s: &mut RustZone| s.refresh()),
            )
            .child(
                icon_button("header/settings", "settings", "Settings")
                    .on_press(|s: &mut RustZone| s.open_settings()),
            )
            .child(
                icon_button("header/help", "help", "Keyboard shortcuts (?)")
                    .on_press(|s: &mut RustZone| s.help_open = !s.help_open),
            )
        };

        let desktop_course_actions = if !is_mobile
            && !has_subview
            && self.view == View::Course
            && let Some(course) = &self.course
        {
            let course_id = course.id;
            let sync_btn = if let Some(sync) = &self.course_sync
                && sync.course_id == course_id
            {
                let pct = if sync.total > 0 {
                    (sync.completed as f32 / sync.total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                row()
                    .key("header/course-sync-progress")
                    .px(10.0)
                    .py(5.0)
                    .items_center()
                    .gap(8.0)
                    .radius(r_md())
                    .continuous_corners()
                    .fill(tint(p.accent, 0x1a))
                    .border(1.0, tint(p.accent, 0x44))
                    .child(
                        text(format!("Syncing {}/{}", sync.completed, sync.total))
                            .font(font_ui(11.5, 600.0))
                            .color(rgb(p.accent)),
                    )
                    .child(
                        el().w(48.0)
                            .h(4.0)
                            .radius(2.0)
                            .fill(tint(p.foreground, 0x1a))
                            .child(
                                el().h(4.0)
                                    .w_frac(pct)
                                    .radius(2.0)
                                    .fill(rgb(p.accent))
                                    .motion(motion::SMOOTH),
                            ),
                    )
            } else {
                icon_button("course/sync", "download", "Sync course offline")
                    .on_press(|s: &mut RustZone| s.start_course_offline_sync())
            };

            Some(row().items_center().gap(4.0).child(sync_btn).child(
                icon_button("course/web", "external", "Open in LearningZone").on_press(
                    move |s: &mut RustZone| {
                        s.open_url(&format!("/d2l/home/{course_id}"));
                    },
                ),
            ))
        } else {
            None
        };

        let mut hdr = col()
            .key("app/header")
            .w_full()
            .pt(safe_top)
            .pl(safe_left)
            .pr(safe_right)
            .window_drag();
        if is_mobile {
            hdr = hdr.fill(rgb(p.background)).child(
                row()
                    .w_full()
                    .pt(10.0)
                    .pb(6.0)
                    .pl(16.0 + chrome_insets.leading)
                    .pr(16.0 + chrome_insets.trailing)
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .child(left)
                    .child(right),
            );
        } else if let Some(course_actions) = desktop_course_actions {
            hdr = hdr
                .fill(rgb(p.sidebar))
                .border_sides([0.0, 0.0, 1.0, 0.0], divider_color())
                .child(
                    row()
                        .w_full()
                        .h(52.0)
                        .pl(16.0 + chrome_insets.leading)
                        .pr(16.0 + chrome_insets.trailing)
                        .items_center()
                        .justify_between()
                        .gap(12.0)
                        .child(left)
                        .child(
                            row()
                                .items_center()
                                .gap(6.0)
                                .shrink_by(0.0)
                                .child(course_actions)
                                .child(el().w(1.0).h(18.0).mx(2.0).fill(ui::divider_subtle()))
                                .child(right),
                        ),
                );
        } else {
            hdr = hdr
                .fill(rgb(p.sidebar))
                .border_sides([0.0, 0.0, 1.0, 0.0], divider_color())
                .child(
                    row()
                        .w_full()
                        .h(52.0)
                        .pl(16.0 + chrome_insets.leading)
                        .pr(16.0 + chrome_insets.trailing)
                        .items_center()
                        .justify_between()
                        .gap(12.0)
                        .child(left)
                        .child(right.shrink_by(0.0)),
                );
        }
        hdr
    }

    fn mobile_bottom_nav(
        &self,
        viewport_w: f32,
        viewport_h: f32,
        safe_bottom: f32,
        safe_left: f32,
        safe_right: f32,
    ) -> El {
        let p = palette();
        let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
            + (((p.background >> 8) & 0xff) as f32 * 0.587)
            + ((p.background & 0xff) as f32 * 0.114);
        let is_light = bg_luma > 128.0;

        let bar_h = 62.0;
        let horiz_margin = 16.0;
        let inner_w_avail = (viewport_w - safe_left - safe_right).max(1.0);
        let bar_w = (inner_w_avail - horiz_margin * 2.0).clamp(1.0, 392.0);
        let bar_left = safe_left + ((inner_w_avail - bar_w) * 0.5).max(horiz_margin);
        let bar_bottom_gap = safe_bottom.max(10.0) + 10.0;
        let bar_top = (viewport_h - bar_h - bar_bottom_gap).max(0.0);

        let pad = 5.0;
        let tab_w = (bar_w - pad * 2.0) / 4.0;
        let pill_h = bar_h - pad * 2.0;
        let active_ix = match self.view {
            View::Courses => 0,
            View::Deadlines => 1,
            View::Announcements => 2,
            View::Grades => 3,
            View::Course => 0,
        };
        let pill_x = pad + active_ix as f32 * tab_w;
        let liquid_spring = rune::Spring::new(0.34, 0.18);

        let tab = |key: &str, label: &str, icon_name: &str, active: bool, target: View| {
            let fg = if active { rgb(p.accent) } else { rgb(p.muted) };
            motion::interactive(
                col()
                    .key(key)
                    .role("tab")
                    .w(tab_w)
                    .h(pill_h)
                    .center()
                    .gap(2.5)
                    .radius(pill_h * 0.5)
                    .continuous_corners()
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.set_view(target))
                    .child(icon(icon_name, 17.5, fg))
                    .child(
                        text(label)
                            .max_w((tab_w - 8.0).max(1.0))
                            .truncate()
                            .font(font_ui(10.5, if active { 600.0 } else { 500.0 }))
                            .color(fg),
                    ),
            )
        };

        let glass_fill = if cfg!(target_os = "android") {
            if is_light {
                tint(p.panel, 0xEC)
            } else {
                tint(p.panel, 0xE6)
            }
        } else if is_light {
            tint(p.panel, 0xBC)
        } else {
            tint(p.panel, 0x9C)
        };
        let glass_rim = if is_light {
            tint(0xffffff, 0x8C)
        } else {
            tint(0xffffff, 0x28)
        };
        let glass_shadow = if is_light {
            tint(0x000000, 0x24)
        } else {
            tint(0x000000, 0x5C)
        };
        let pill_fill = if is_light {
            tint(p.accent, 0x26)
        } else {
            tint(p.accent, 0x24)
        };
        let pill_rim = if is_light {
            tint(p.accent, 0x4A)
        } else {
            tint(p.accent, 0x52)
        };

        ui::adaptive_backdrop_blur(
            el().key("app/mobile-bottom-nav")
                .absolute(bar_left, bar_top)
                .size(bar_w, bar_h)
                .radius(bar_h * 0.5)
                .continuous_corners(),
            26.0,
        )
        .fill(glass_fill)
        .border(1.0, glass_rim)
        .shadow(10.0, 28.0, glass_shadow)
        .clip_rounded(bar_h * 0.5)
        .transition(motion::toast_transition())
        .transition_motion(motion::POP, motion::SNAPPY)
        .child(
            el().key("mnav/active-pill")
                .absolute(pill_x, pad)
                .size(tab_w, pill_h)
                .radius(pill_h * 0.5)
                .continuous_corners()
                .fill(pill_fill)
                .border(1.0, pill_rim)
                .motion(liquid_spring),
        )
        .child(
            row()
                .w_full()
                .h_full()
                .px(pad)
                .items_center()
                .child(tab(
                    "mnav/courses",
                    "Courses",
                    "grid",
                    self.view == View::Courses,
                    View::Courses,
                ))
                .child(tab(
                    "mnav/deadlines",
                    "Deadlines",
                    "calendar",
                    self.view == View::Deadlines,
                    View::Deadlines,
                ))
                .child(tab(
                    "mnav/announcements",
                    "News",
                    "bell",
                    self.view == View::Announcements,
                    View::Announcements,
                ))
                .child(tab(
                    "mnav/grades",
                    "Grades",
                    "award",
                    self.view == View::Grades,
                    View::Grades,
                )),
        )
    }

    fn course_bottom_nav(
        &self,
        viewport_w: f32,
        viewport_h: f32,
        safe_bottom: f32,
        safe_left: f32,
        safe_right: f32,
    ) -> El {
        let p = palette();
        let bg_luma = (((p.background >> 16) & 0xff) as f32 * 0.299)
            + (((p.background >> 8) & 0xff) as f32 * 0.587)
            + ((p.background & 0xff) as f32 * 0.114);
        let is_light = bg_luma > 128.0;

        let teaching = self
            .course
            .as_ref()
            .is_some_and(|c| self.has_teaching_access(c.id));
        let mut tabs = vec![
            ("cmnav/activity", "Activity", "bell", CourseTab::Activity),
            ("cmnav/content", "Content", "layers", CourseTab::Content),
            ("cmnav/files", "Files", "folder", CourseTab::Files),
            (
                "cmnav/quizzes",
                "Quizzes",
                "clipboard-check",
                CourseTab::Quizzes,
            ),
            ("cmnav/grades", "Grades", "award", CourseTab::Grades),
        ];
        if teaching {
            tabs.extend([
                (
                    "cmnav/create",
                    "Create",
                    "plus",
                    CourseTab::Teaching(lecturer_manage::ManageTab::Create),
                ),
                (
                    "cmnav/marking",
                    "Marking",
                    "check",
                    CourseTab::Teaching(lecturer_manage::ManageTab::Marking),
                ),
                (
                    "cmnav/classlist",
                    "Classlist",
                    "cap",
                    CourseTab::Teaching(lecturer_manage::ManageTab::Classlist),
                ),
            ]);
        }
        let horiz_margin = 12.0;
        let inner_w_avail = (viewport_w - safe_left - safe_right).max(1.0);
        let two_rows = teaching && inner_w_avail < 660.0;
        let columns = if two_rows { 5 } else { tabs.len() };
        let bar_h = if two_rows { 114.0 } else { 62.0 };
        let bar_radius = if two_rows { 28.0 } else { 31.0 };
        let max_width = if teaching { 756.0 } else { 420.0 };
        let bar_w = (inner_w_avail - horiz_margin * 2.0).clamp(1.0, max_width);
        let bar_left = safe_left + ((inner_w_avail - bar_w) * 0.5).max(horiz_margin);
        let status_lift = if self.status_message.is_some() {
            34.0
        } else {
            0.0
        };
        let bar_bottom_gap = safe_bottom.max(10.0) + 10.0 + status_lift;
        let bar_top = (viewport_h - bar_h - bar_bottom_gap).max(0.0);
        let pad = 5.0;
        let tab_w = (bar_w - pad * 2.0) / columns as f32;
        let pill_h = 52.0;
        let tab_radius = pill_h * 0.5;
        let active_ix = tabs
            .iter()
            .position(|entry| entry.3 == self.course_tab)
            .unwrap_or(0);
        let pill_x = pad + (active_ix % columns) as f32 * tab_w;
        let pill_y = pad + (active_ix / columns) as f32 * pill_h;
        let liquid_spring = rune::Spring::new(0.34, 0.18);

        let tab = |key: &str, label: &str, icon_name: &str, target: CourseTab| {
            let active = self.course_tab == target;
            let fg = if active { rgb(p.accent) } else { rgb(p.muted) };
            motion::interactive(
                col()
                    .key(key)
                    .role("tab")
                    .w(tab_w)
                    .h(pill_h)
                    .center()
                    .gap(2.5)
                    .radius(tab_radius)
                    .continuous_corners()
                    .hover_fill(if active {
                        Color::TRANSPARENT
                    } else {
                        tint(p.foreground, 0x0d)
                    })
                    .motion(motion::SNAPPY)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut RustZone| s.set_course_tab(target))
                    .child(icon(icon_name, 16.5, fg))
                    .child(
                        text(label)
                            .max_w((tab_w - 8.0).max(1.0))
                            .truncate()
                            .font(font_ui(10.0, if active { 600.0 } else { 500.0 }))
                            .color(fg),
                    ),
            )
        };

        let glass_fill = if cfg!(target_os = "android") {
            if is_light {
                tint(p.panel, 0xEC)
            } else {
                tint(p.panel, 0xE6)
            }
        } else if is_light {
            tint(p.panel, 0xBC)
        } else {
            tint(p.panel, 0x9C)
        };
        let glass_rim = if is_light {
            tint(0xffffff, 0x8C)
        } else {
            tint(0xffffff, 0x28)
        };
        let glass_shadow = if is_light {
            tint(0x000000, 0x24)
        } else {
            tint(0x000000, 0x5C)
        };
        let pill_fill = if is_light {
            tint(p.accent, 0x26)
        } else {
            tint(p.accent, 0x24)
        };
        let pill_rim = if is_light {
            tint(p.accent, 0x4A)
        } else {
            tint(p.accent, 0x52)
        };

        let mut tab_rows = col().w_full().h_full().px(pad).py(pad);
        for chunk in tabs.chunks(columns) {
            let mut tab_row = row().w_full().items_center();
            for (key, label, icon_name, target) in chunk {
                tab_row = tab_row.child(tab(key, label, icon_name, *target));
            }
            tab_rows = tab_rows.child(tab_row);
        }
        ui::adaptive_backdrop_blur(
            el().key("app/mobile-course-nav")
                .absolute(bar_left, bar_top)
                .size(bar_w, bar_h)
                .radius(bar_radius)
                .continuous_corners(),
            26.0,
        )
        .fill(glass_fill)
        .border(1.0, glass_rim)
        .shadow(10.0, 28.0, glass_shadow)
        .clip_rounded(bar_radius)
        .transition(motion::toast_transition())
        .transition_motion(motion::POP, motion::SNAPPY)
        .child(
            el().key("cmnav/active-pill")
                .absolute(pill_x, pill_y)
                .size(tab_w, pill_h)
                .radius(tab_radius)
                .continuous_corners()
                .fill(pill_fill)
                .border(1.0, pill_rim)
                .motion(liquid_spring),
        )
        .child(tab_rows)
    }

    fn save_ui_zoom(&mut self) {
        let scale = self.ui_zoom.value();
        if self.state.ui_zoom != scale {
            self.state.ui_zoom = scale;
            if !self.is_demo_scene {
                self.state.save();
            }
        }
    }

    fn adjust_ui_zoom(&mut self, factor: f32, tx: &mut Tx) {
        // The PDF canvas owns document zoom; gestures elsewhere in its view must
        // not resize the surrounding application chrome.
        let in_pdf = self.doc_preview.as_ref().is_some_and(|preview| {
            preview.kind.eq_ignore_ascii_case("pdf") || preview.pdf_path.is_some()
        });
        if in_pdf || !factor.is_finite() || factor <= 0.0 {
            tx.live_only();
            return;
        }
        if self.ui_zoom.retarget(factor) {
            tx.request_poll();
        }
        tx.live_only();
    }

    fn with_ui_zoom(target: El) -> El {
        target
            .on_magnify(|s: &mut RustZone, ev: rune::MagnifyEvent, tx: &mut Tx| {
                if !ev.wheel {
                    return false;
                }
                s.adjust_ui_zoom(1.0 + ev.delta, tx);
                true
            })
            .on_wheel(|s: &mut RustZone, ev: rune::WheelEvent, tx: &mut Tx| {
                if !ev.mods.ctrl && !ev.mods.cmd {
                    return false;
                }
                let factor = match ev.ticks {
                    Some(ticks) => 1.2_f32.powf(ticks),
                    None => (ev.dy * 0.0045).clamp(-0.16, 0.16).exp(),
                };
                s.adjust_ui_zoom(factor, tx);
                true
            })
    }

    fn render_view(&self, cx: &mut Cx<Self>) -> El {
        cx.zoom(self.ui_zoom.value());
        let p = palette();

        let (viewport_w, viewport_h) = cx.window_size();
        let metrics = (viewport_w, cx.env().scale);
        let display_changed = {
            let mut display = self
                .preview_display
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let changed = *display != metrics;
            *display = metrics;
            changed
        };
        if display_changed
            && self.doc_preview.is_some()
            && let Some(waker) = &self.waker
        {
            waker();
        }
        let chrome_insets = cx.chrome_insets();
        cx.caption_color(rgb(p.foreground));
        let [safe_top, safe_right, safe_bottom, safe_left] = cx.safe_area();
        let kb_inset = cx.keyboard_inset();
        let bottom_inset = safe_bottom.max(kb_inset);
        let is_mobile = cfg!(target_os = "android") || (viewport_w > 0.0 && viewport_w < 720.0);
        let has_subview = self.quiz.is_some()
            || self.doc_preview.is_some()
            || self.reader.is_some()
            || self.assignment.is_some();
        let show_mobile_nav =
            is_mobile && !has_subview && self.view != View::Course && kb_inset <= 0.0;
        let show_course_nav = !has_subview && self.view == View::Course && kb_inset <= 0.0;

        // Main workspace body
        let safe_area = [safe_top, safe_right, safe_bottom, safe_left];
        let (body_key, body_content) = if self.quiz.is_some() {
            (
                "body/quiz",
                self.quiz_view(is_mobile, safe_area, chrome_insets),
            )
        } else if self.doc_preview.is_some() {
            (
                "body/doc-preview",
                self.doc_preview_view(viewport_w, viewport_h, is_mobile, safe_area, chrome_insets),
            )
        } else if self.reader.is_some() {
            (
                "body/reader",
                self.reader_view(is_mobile, safe_area, chrome_insets),
            )
        } else if self.assignment.is_some() {
            (
                "body/assignment",
                self.assignment_view(is_mobile, safe_area),
            )
        } else {
            match self.view {
                View::Courses => ("body/courses", self.dashboard(viewport_w)),
                View::Deadlines => ("body/deadlines", self.deadlines_view(is_mobile, viewport_w)),
                View::Announcements => (
                    "body/announcements",
                    self.announcements_view(is_mobile, viewport_w),
                ),
                View::Grades => ("body/grades", self.all_grades_view(is_mobile, viewport_w)),
                View::Course => ("body/course", self.course_view(is_mobile, viewport_w)),
            }
        };

        let animated_body = col()
            .key(body_key)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .transition(motion::view_transition())
            .transition_motion(motion::SMOOTH, motion::SNAPPY)
            .child(body_content);

        let subview_has_own_bar =
            self.quiz.is_some() || self.doc_preview.is_some() || self.reader.is_some();
        let mut root = col()
            .key("app/root")
            .w_full()
            .h_full()
            .fill(rgb(p.background))
            .motion(motion::SMOOTH);
        if !(is_mobile && has_subview) && !subview_has_own_bar {
            root =
                root.child(self.header(is_mobile, safe_top, safe_left, safe_right, chrome_insets));
        }

        // Dismissible update banner when a newer GitHub Release is available
        if let Some(info) = &self.update_available
            && !self.update_dismissed
        {
            let release_url = info.html_url.clone();
            let installing = self.update_installing;
            let update_prog = self.update_progress.as_ref();
            let prog_frac = update_prog.and_then(|pr| pr.fraction);
            let prog_stage = update_prog
                .map(|pr| pr.stage.clone())
                .unwrap_or_else(|| format!("Updating to v{}…", info.version));
            let prog_bytes = update_prog.and_then(|pr| match pr.total {
                Some(t) if pr.downloaded > 0 => Some(format!(
                    "{} / {}",
                    cache::format_bytes(pr.downloaded),
                    cache::format_bytes(t)
                )),
                _ if pr.downloaded > 0 => Some(cache::format_bytes(pr.downloaded)),
                _ => None,
            });
            let prog_pct =
                prog_frac.map(|f| format!("{}%", (f.clamp(0.0, 1.0) * 100.0).round() as u32));

            let banner = if installing {
                let mut header_row = row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                icon("loader", 14.0, rgb(p.accent))
                                    .key("update/banner-spin")
                                    .looping(LoopSpec::rotation(0.9)),
                            )
                            .child(
                                text(prog_stage)
                                    .font(font_ui(12.5, 600.0))
                                    .color(rgb(p.foreground))
                                    .truncate(),
                            ),
                    );
                let mut meta = row().items_center().gap(8.0).shrink_by(0.0);
                if let Some(bytes) = prog_bytes {
                    meta = meta.child(ui::caption(bytes));
                }
                if let Some(pct) = prog_pct {
                    meta = meta.child(
                        el().px(7.0)
                            .py(2.0)
                            .radius(ui::r_pill())
                            .continuous_corners()
                            .fill(tint(p.accent, 0x28))
                            .child(
                                text(pct)
                                    .font(ui::font_mono(11.0, 600.0))
                                    .color(rgb(p.accent)),
                            ),
                    );
                }
                header_row = header_row.child(meta);
                col()
                    .key("app/update-banner")
                    .w_full()
                    .px(if is_mobile { 12.0 } else { 16.0 })
                    .py(8.0)
                    .gap(7.0)
                    .fill(tint(p.accent, 0x1e))
                    .border_sides([0.0, 0.0, 1.0, 0.0], tint(p.accent, 0x44))
                    .child(header_row)
                    .child(ui::progress_bar("update/banner-bar", prog_frac, 6.0))
            } else if is_mobile {
                col()
                    .key("app/update-banner")
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .gap(8.0)
                    .fill(tint(p.accent, 0x22))
                    .border_sides([0.0, 0.0, 1.0, 0.0], tint(p.accent, 0x44))
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap(8.0)
                            .child(
                                row()
                                    .items_center()
                                    .gap(8.0)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(icon("download", 14.0, rgb(p.accent)))
                                    .child(
                                        text(format!("RustZone v{} is available", info.version))
                                            .font(font_ui(12.5, 600.0))
                                            .color(rgb(p.foreground))
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .truncate(),
                                    ),
                            )
                            .child(icon_button("update/dismiss", "close", "Dismiss").on_press(
                                |s: &mut RustZone| {
                                    s.update_dismissed = true;
                                },
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(8.0)
                            .child(
                                ui::button_accent(
                                    "update/install",
                                    format!("Update to v{}", info.version),
                                )
                                .grow(1.0)
                                .justify_center()
                                .on_press(|s: &mut RustZone| s.install_available_update()),
                            )
                            .child(
                                ui::button_icon("update/notes", "external", "Notes").on_press(
                                    move |_: &mut RustZone| {
                                        let _ = platform::open_target(&release_url);
                                    },
                                ),
                            ),
                    )
            } else {
                row()
                    .key("app/update-banner")
                    .w_full()
                    .px(16.0)
                    .py(7.0)
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .fill(tint(p.accent, 0x22))
                    .border_sides([0.0, 0.0, 1.0, 0.0], tint(p.accent, 0x44))
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(icon("download", 14.0, rgb(p.accent)))
                            .child(
                                text(format!(
                                    "RustZone v{} is available (current v{})",
                                    info.version,
                                    updater::CURRENT_VERSION
                                ))
                                .font(font_ui(12.5, 600.0))
                                .color(rgb(p.foreground))
                                .truncate(),
                            ),
                    )
                    .child(
                        row()
                            .items_center()
                            .gap(6.0)
                            .child(
                                ui::button_accent(
                                    "update/install",
                                    format!("Update to v{}", info.version),
                                )
                                .on_press(|s: &mut RustZone| s.install_available_update()),
                            )
                            .child(
                                ui::button_icon("update/notes", "external", "Notes").on_press(
                                    move |_: &mut RustZone| {
                                        let _ = platform::open_target(&release_url);
                                    },
                                ),
                            )
                            .child(icon_button("update/dismiss", "close", "Dismiss").on_press(
                                |s: &mut RustZone| {
                                    s.update_dismissed = true;
                                },
                            )),
                    )
            };
            root = root.child(banner);
        }

        let body_bottom_pad = if show_mobile_nav || show_course_nav || self.status_message.is_some()
        {
            0.0
        } else {
            bottom_inset
        };
        root = root.child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pl(safe_left)
                .pr(safe_right)
                .pb(body_bottom_pad)
                .child(animated_body),
        );

        // Status banner (auth in progress or offline sync)
        if let Some(status) = &self.status_message {
            root = root.child(
                row()
                    .key("app/status-bar")
                    .w_full()
                    .pl(16.0 + safe_left)
                    .pr(16.0 + safe_right)
                    .pt(6.0)
                    .pb(if show_mobile_nav {
                        6.0
                    } else {
                        6.0 + bottom_inset
                    })
                    .items_center()
                    .gap(8.0)
                    .fill(tint(p.accent, 0x20))
                    .border_sides([1.0, 0.0, 0.0, 0.0], tint(p.accent, 0x44))
                    .child(
                        text(status.as_str())
                            .font(font_ui(12.0, 500.0))
                            .color(rgb(p.foreground)),
                    ),
            );
        }

        // Modals & Overlays (with frosted backdrop + spring pop, respecting safe areas & keyboard)
        let mut shell = el()
            .key("app/shell")
            .w_full()
            .h_full()
            .on_secondary_press_local(|s: &mut RustZone, point, tx| {
                s.open_workspace_context(point, tx)
            })
            .child(root);
        if show_mobile_nav && viewport_h > 0.0 {
            shell = shell.child(self.mobile_bottom_nav(
                viewport_w,
                viewport_h,
                safe_bottom,
                safe_left,
                safe_right,
            ));
        } else if show_course_nav && viewport_h > 0.0 {
            shell = shell.child(self.course_bottom_nav(
                viewport_w,
                viewport_h,
                safe_bottom,
                safe_left,
                safe_right,
            ));
        }
        // Mount modals directly on `shell` (no fading wrapper ancestor) so each modal's
        // `backdrop_blur` blurs the live app content from frame 1 instead of being isolated
        // behind a parent opacity transition.
        let safe_pad = |modal: El| {
            modal
                .pt(safe_top + 16.0)
                .pr(safe_right + 16.0)
                .pb(bottom_inset + 16.0)
                .pl(safe_left + 16.0)
        };
        if self.palette_open {
            shell = shell.child(safe_pad(self.palette_modal()));
        }
        if self.settings_modal {
            shell = shell.child(safe_pad(self.settings_modal(is_mobile)));
        }
        if self.cookie_modal {
            shell = shell.child(safe_pad(self.cookie_modal(is_mobile)));
        }
        if self.note_editor.is_some() {
            shell = shell.child(safe_pad(self.note_modal()));
        }
        if self.help_open {
            shell = shell.child(safe_pad(self.help_modal()));
        }
        if self.onboarding_open {
            shell = shell.child(safe_pad(self.onboarding_modal()));
        }
        if let Some(lightbox) = self.image_lightbox() {
            shell = shell.child(lightbox);
        }

        // Respect side safe areas as well as the keyboard and bottom controls.
        let toast_bottom = bottom_inset
            + if show_mobile_nav || show_course_nav {
                88.0
            } else if self.doc_preview.is_some() {
                76.0
            } else {
                24.0
            };
        let toast_width = (viewport_w - safe_left - safe_right).max(1.0);
        let toast_height = (viewport_h - safe_top - toast_bottom - 12.0).max(1.0);
        if let Some(card) = self.notification_pill(toast_width, toast_height) {
            shell = shell.child(
                row()
                    .key("app/toast-wrap")
                    .pin(Some(0.0), None, Some(0.0), Some(toast_bottom))
                    .pl(16.0 + safe_left)
                    .pr(16.0 + safe_right)
                    .justify_center()
                    .child(card),
            );
        }

        if let Some(menu) = self.content_add_menu() { shell = shell.child(menu); }
        if let Some(menu) = self.context_menu_view(
            [viewport_w, viewport_h],
            [safe_top, safe_right, bottom_inset, safe_left],
            is_mobile,
        ) {
            shell = shell.child(menu);
        }
        let shell = if self.attachment_target().is_some() {
            shell.on_drop_file_handles(|s: &mut RustZone, handles, _| { s.add_lecturer_attachment_handles(handles); })
                .on_drop_hover_within(|s: &mut RustZone, active, _| s.lecturer.attachment_hover = active)
        } else { shell };
        Self::with_ui_zoom(shell)
    }
}

fn demo_scene_populate(s: &mut RustZone) {
    s.is_demo_scene = true;
    s.loading = false;
    s.offline = false;
    s.courses = vec![
        Course {
            id: 101,
            name: "COMP3401 Operating Systems - 2026_27".into(),
            code: "COMP3401".into(),
            image_url: String::new(),
        },
        Course {
            id: 102,
            name: "COMP3402 Distributed Systems - 2026_27".into(),
            code: "COMP3402".into(),
            image_url: String::new(),
        },
        Course {
            id: 103,
            name: "COMP3403 Compiler Construction - 2026_27".into(),
            code: "COMP3403".into(),
            image_url: String::new(),
        },
        Course {
            id: 104,
            name: "COMP3404 Machine Learning - 2026_27".into(),
            code: "COMP3404".into(),
            image_url: String::new(),
        },
    ];
    s.year = Some(2026);
    s.state.pinned_courses = vec![101];
    s.state.recent_topics = vec![
        cache::RecentTopic {
            course_id: 101,
            course_title: "COMP3401 Operating Systems".into(),
            topic_id: 1001,
            title: "Week 4 — Virtual Memory & Page Tables".into(),
            kind: "PDF".into(),
        },
        cache::RecentTopic {
            course_id: 102,
            course_title: "COMP3402 Distributed Systems".into(),
            topic_id: 2001,
            title: "Raft Consensus Walkthrough".into(),
            kind: "HTML".into(),
        },
    ];
    s.content_cache.insert(
        101,
        Arc::new(Toc {
            modules: vec![
                Module {
                    module_id: 1,
                    title: "Week 1 — Processes & Scheduling".into(),
                    is_locked: false,
                    is_hidden: false,
                    description: Default::default(),
                    modules: vec![],
                    topics: vec![
                        Topic {
                            topic_id: 1001,
                            title: "Lecture 1 Slides — Kernel Threads.pdf".into(),
                            url: "/d2l/file/1001.pdf".into(),
                            type_identifier: "File".into(),
                            is_locked: false,
                            is_hidden: false,
                            last_modified_date: Some("2026-10-05T10:00:00Z".into()),
                            tool_item_id: None,
                            activity_type: None,
                            unread: Some(false),
                        },
                        Topic {
                            topic_id: 1002,
                            title: "Lab 1 — Process Scheduler Overview".into(),
                            url: "/d2l/page/1002.html".into(),
                            type_identifier: "File".into(),
                            is_locked: false,
                            is_hidden: false,
                            last_modified_date: Some("2026-10-06T12:00:00Z".into()),
                            tool_item_id: None,
                            activity_type: None,
                            unread: Some(true),
                        },
                    ],
                },
                Module {
                    module_id: 2,
                    title: "Week 2 — Virtual Memory".into(),
                    is_locked: false,
                    is_hidden: false,
                    description: Default::default(),
                    modules: vec![],
                    topics: vec![Topic {
                        topic_id: 1003,
                        title: "Coursework 1 — Memory Allocator".into(),
                        url: "/d2l/lms/dropbox/user/folder_submit_files.d2l?db=501".into(),
                        type_identifier: "Link".into(),
                        is_locked: false,
                        is_hidden: false,
                        last_modified_date: Some("2026-10-12T09:00:00Z".into()),
                        tool_item_id: Some(501),
                        activity_type: Some(3),
                        unread: Some(true),
                    }],
                },
            ],
        }),
    );
    s.rebuild_visible_courses();
}

fn init_state() -> RustZone {
    let options = CLI_OPTIONS
        .get()
        .and_then(|m| m.lock().ok())
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| cli::CliOptions {
            cookie: cache::default_cookie_path(),
            initial_course: None,
            initial_page: None,
            benchmark: false,
            scroll_check: false,
            onboarding: false,
        });
    #[cfg(debug_assertions)]
    if std::env::args().any(|a| a == "--lecturer-ui") {
        let mut app = RustZone::from_state(
            options,
            cache::AppState {
                onboarded: true,
                ..Default::default()
            },
        );
        app.populate_lecturer_debug_ui();
        return app;
    }
    RustZone::new(options)
}

fn view(s: &RustZone, cx: &mut Cx<RustZone>) -> El {
    s.render_view(cx)
}

fn build_app_spec() -> AppSpec<RustZone> {
    AppSpec::<RustZone> {
        title: "RustZone",
        size: (1240.0, 820.0),
        min_size: Some((780.0, 560.0)),
        init: init_state,
        view,
        setup: Some(|s, waker| s.setup(waker)),
        poll: Some(|s, now, tx| s.poll(now, tx)),
        on_key: Some(|s, ev, tx| s.on_key(ev, tx)),
        scenes: &[
            ("demo", demo_scene_populate),
            ("download-progress", |s| {
                demo_scene_populate(s);
                let id = s.transfers.begin("Case 2 — submission.zip".into());
                s.transfers.update(id, 851_968, Some(2_302_616));
            }),
            ("course", |s| {
                demo_scene_populate(s);
                if let Some(c) = s.courses.first().cloned() {
                    s.open_course(c);
                }
            }),
            ("palette", |s| {
                demo_scene_populate(s);
                s.palette_open = true;
            }),
            ("settings", |s| {
                demo_scene_populate(s);
                s.open_settings();
            }),
            ("quiz", |s| {
                demo_scene_populate(s);
                s.quiz = Some(views::quiz::QuizSession {
                    course_id: 101,
                    quiz_id: 443997,
                    summary: Some(quiz::QuizSummary {
                        course_id: 101,
                        quiz_id: 443997,
                        name: "CTEC2711 Mock Quiz — Stacks & Big O".into(),
                        description: String::new(),
                        instructions: String::new(),
                        start_date: None,
                        end_date: None,
                        due_date: Some("2026-12-08T16:59:00Z".into()),
                        time_limit_minutes: Some(35),
                        attempts_allowed: Some(1),
                        unlimited_attempts: false,
                        in_progress_attempt_id: Some(657918),
                        completed_attempts: 0,
                        attempts: vec![],
                        overall_grade: None,
                        requires_password: false,
                        availability: quiz::QuizAvailability::Open,
                        can_take: true,
                        retake_incorrect_only: false,
                        retake_questions_count: None,
                    }),
                    page_data: Some(quiz::QuizPageData {
                        course_id: 101,
                        quiz_id: 443997,
                        attempt_id: 657918,
                        page: 1,
                        total_pages: 1,
                        questions: vec![
                            quiz::QuizQuestion {
                                number: 1,
                                object_id: "1".into(),
                                tid: "1".into(),
                                tvid: "1".into(),
                                points: "4 points".into(),
                                prompt: "What is the time complexity of pushing an element onto an array-backed stack (amortised)?".into(),
                                prompt_doc: None,
                                kind: quiz::QuestionKind::SingleChoice,
                                options: vec![
                                    quiz::QuizOption { input_name: "t1".into(), value: "o1".into(), label: "O(1)".into() },
                                    quiz::QuizOption { input_name: "t1".into(), value: "o2".into(), label: "O(log n)".into() },
                                    quiz::QuizOption { input_name: "t1".into(), value: "o3".into(), label: "O(n)".into() },
                                ],
                                text_input_name: None,
                                selected_values: vec!["o1".into()],
                                text_answer: String::new(),
                                saved: true,
                                flagged: false,
                                is_retake: false,
                                eliminated: HashSet::new(),
                            },
                            quiz::QuizQuestion {
                                number: 2,
                                object_id: "2".into(),
                                tid: "2".into(),
                                tvid: "2".into(),
                                points: "4 points".into(),
                                prompt: "Which data structure follows Last-In, First-Out (LIFO) ordering?".into(),
                                prompt_doc: None,
                                kind: quiz::QuestionKind::SingleChoice,
                                options: vec![
                                    quiz::QuizOption { input_name: "t2".into(), value: "o1".into(), label: "Queue".into() },
                                    quiz::QuizOption { input_name: "t2".into(), value: "o2".into(), label: "Stack".into() },
                                    quiz::QuizOption { input_name: "t2".into(), value: "o3".into(), label: "Hash Map".into() },
                                ],
                                text_input_name: None,
                                selected_values: vec![],
                                text_answer: String::new(),
                                saved: false,
                                flagged: true,
                                is_retake: false,
                                eliminated: HashSet::from(["o1".into()]),
                            },
                        ],
                        nav_slots: vec![
                            quiz::QuizNavSlot { number: 1, question_ix: Some(0) },
                            quiz::QuizNavSlot { number: 2, question_ix: Some(1) },
                        ],
                        retake_incorrect_only: false,
                        hidden_fields: vec![],
                        xsrf_token: String::new(),
                        hit_code_seed: String::new(),
                    }),
                    attempt_result: None,
                    loading: false,
                    saving: false,
                    submitting: false,
                    submitted: false,
                    confirm_submit: false,
                    focused_question: 1,
                    started_at: Some(Instant::now()),
                    error: None,
                });
            }),
        ],
        ..AppSpec::new("RustZone", (1240.0, 820.0), init_state, view)
    }
}

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
fn is_tiling_linux_desktop() -> bool {
    for var in [
        "HYPRLAND_INSTANCE_SIGNATURE",
        "SWAYSOCK",
        "I3SOCK",
        "NIRI_SOCKET",
    ] {
        if std::env::var_os(var).is_some_and(|v| !v.is_empty()) {
            return true;
        }
    }
    for var in ["XDG_CURRENT_DESKTOP", "DESKTOP_SESSION"] {
        if let Ok(val) = std::env::var(var) {
            let lower = val.to_ascii_lowercase();
            if [
                "hyprland",
                "sway",
                "niri",
                "i3",
                "bspwm",
                "river",
                "awesome",
                "dwm",
                "qtile",
                "xmonad",
                "herbstluftwm",
                "leftwm",
                "spectrwm",
            ]
            .iter()
            .any(|wm| lower.contains(wm))
            {
                return true;
            }
        }
    }
    false
}

pub fn main_desktop() -> anyhow::Result<()> {
    startup::init();

    // Only run RustZone's own CLI flags when not invoked with Rune headless flags (--snap, --tree, --scene, etc.)
    let args: Vec<String> = std::env::args().collect();
    cli::validate_lecturer_ui_flag(&args)?;
    let is_rune_tooling = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--snap" | "--tree" | "--scene" | "--list-scenes" | "--script" | "--trace" | "--video"
        )
    });

    if !is_rune_tooling {
        match cli::parse_and_maybe_run()? {
            cli::CliAction::Exit => return Ok(()),
            cli::CliAction::RunGui(opts) => {
                let _ = CLI_OPTIONS.set(Mutex::new(Some(opts)));
            }
        }
    }

    rune::prewarm_gpu();
    let mut titlebar = rune::Titlebar::new(52.0);
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    if !is_tiling_linux_desktop() {
        titlebar = titlebar.own_frame(true);
    }
    rune::App::new(build_app_spec()).titlebar(titlebar).run();
    Ok(())
}

#[cfg(target_os = "android")]
pub fn android_entry() {
    startup::init();
    rune::run(build_app_spec());
}

#[cfg(target_os = "android")]
rune::android_main!(android_entry);

#[cfg(test)]
mod assignment_submission_tests {
    use super::*;

    fn runtime() -> rune::Runtime<RustZone> {
        let mut state = RustZone::from_state(
            cli::CliOptions {
                cookie: PathBuf::from("/tmp/rustzone-submission-test-no-cookie"),
                initial_course: None,
                initial_page: None,
                benchmark: false,
                scroll_check: false,
                onboarding: false,
            },
            cache::AppState {
                onboarded: true,
                ..Default::default()
            },
        );
        demo_scene_populate(&mut state);
        state.deadlines_cache.insert(
            101,
            vec![api::Deadline {
                id: 42,
                course_id: 101,
                kind: api::DeadlineKind::Assignment,
                title: "Assignment".into(),
                due_date: None,
                url: String::new(),
                submitted: Some(false),
                score: None,
            }],
        );
        state.assignment = Some(AssignmentView {
            course_id: 101,
            folder_id: 42,
            topic: None,
            detail: Some(AssignmentDetail {
                id: 42,
                course_id: 101,
                ..Default::default()
            }),
            instructions_doc: None,
            loading: false,
            submitting: true,
            error: None,
            success: None,
            selected_files: vec![PathBuf::from("work.pdf")],
            show_submission_form: true,
        });
        rune::Runtime::new(
            state,
            crate::view,
            (800.0, 600.0),
            rune::Env::new(true, 1.0),
        )
    }

    #[test]
    fn assessment_loading_shows_reported_stages_and_ignores_old_navigation() {
        let mut rt = runtime();
        rt.update(|s, tx| {
            s.assignment.as_mut().unwrap().loading = true;
            let mut report = assessment_progress_reporter(s.navigation, s.tx_msg.clone(), None);
            report("Loading submission history…", 1, 3);
            s.poll(0.0, tx);
        });
        rt.frame(0.0);
        assert!(rt.find("loading/assignment/circle").is_some());
        let progress = rt.state.assessment_load_progress.as_ref().unwrap();
        assert_eq!(progress.label, "Loading submission history…");
        assert_eq!(progress.fraction, Some(1.0 / 3.0));
        rt.update(|s, tx| {
            let mut stale = assessment_progress_reporter(s.navigation - 1, s.tx_msg.clone(), None);
            stale("Outdated quiz", 2, 3);
            s.poll(1.0, tx);
        });
        assert_eq!(
            rt.state.assessment_load_progress.as_ref().unwrap().label,
            "Loading submission history…"
        );
        rt.update(|s, tx| {
            s.tx_msg
                .try_send(AppMsg::AssignmentLoaded {
                    nav: s.navigation,
                    result: Err("Connection failed".into()),
                })
                .unwrap();
            s.poll(2.0, tx);
        });
        rt.frame(2.0);
        assert!(!rt.state.assignment.as_ref().unwrap().loading);
        assert!(rt.find("loading/assignment/circle").is_none());
    }

    #[test]
    fn upload_bar_shows_progress_until_server_completion() {
        let mut rt = runtime();
        let id = rt.state.transfers.begin_upload("work.pdf".into());
        rt.update(|s, tx| {
            s.tx_msg
                .try_send(AppMsg::TransferProgress {
                    id,
                    downloaded: 512,
                    total: Some(1024),
                })
                .unwrap();
            s.poll(0.0, tx);
        });
        rt.frame(0.0);
        assert!(rt.find("upload/percent").is_some());
        assert!(rt.find(&format!("upload/progress/{id}/track")).is_some());
        rt.update(|s, tx| {
            s.tx_msg
                .try_send(AppMsg::TransferProgress {
                    id,
                    downloaded: 1024,
                    total: Some(1024),
                })
                .unwrap();
            s.poll(1.0, tx);
        });
        rt.frame(1.0);
        assert!(rt.find("upload/percent").is_some());
        rt.update(|s, tx| {
            s.tx_msg
                .try_send(AppMsg::TransferFinished {
                    id,
                    message: "Assignment submitted!".into(),
                })
                .unwrap();
            s.poll(2.0, tx);
        });
        rt.frame(2.0);
        assert!(rt.find("upload/percent").is_none());
        assert_eq!(rt.state.toast.as_ref().unwrap().0, "Assignment submitted!");
    }

    #[test]
    fn successful_upload_updates_status_then_displays_refreshed_history() {
        let mut rt = runtime();
        let rev = rt.state.data_rev;
        rt.update(|s, tx| {
            s.tx_msg
                .try_send(AppMsg::AssignmentSubmitted {
                    nav: s.navigation,
                    course_id: 101,
                    folder_id: 42,
                    result: Ok(()),
                })
                .unwrap();
            s.poll(0.0, tx);
        });
        assert_eq!(rt.state.deadlines_cache[&101][0].submitted, Some(true));
        assert!(rt.state.data_rev > rev);
        let a = rt.state.assignment.as_ref().unwrap();
        assert!(a.detail.as_ref().unwrap().submitted);
        assert!(a.selected_files.is_empty());
        assert!(!a.submitting);
        rt.update(|s, tx| {
            s.tx_msg
                .try_send(AppMsg::AssignmentSubmissionRefreshed {
                    course_id: 101,
                    folder_id: 42,
                    result: Ok(AssignmentDetail {
                        id: 42,
                        course_id: 101,
                        submissions: vec![api::SubmissionRecord {
                            id: 7,
                            files: vec![api::SubmissionFile {
                                file_id: 9,
                                file_name: "work.pdf".into(),
                                ..Default::default()
                            }],
                            ..Default::default()
                        }],
                        ..Default::default()
                    }),
                })
                .unwrap();
            s.poll(1.0, tx);
        });
        let detail = rt
            .state
            .assignment
            .as_ref()
            .unwrap()
            .detail
            .as_ref()
            .unwrap();
        assert!(detail.submitted);
        assert_eq!(detail.submissions[0].files[0].file_name, "work.pdf");
    }

    #[test]
    fn completion_after_navigation_updates_shared_status_without_clearing_another_form() {
        let mut rt = runtime();
        rt.update(|s, tx| {
            let nav = s.navigation;
            s.navigation += 1;
            s.assignment.as_mut().unwrap().folder_id = 99;
            s.tx_msg
                .try_send(AppMsg::AssignmentSubmitted {
                    nav,
                    course_id: 101,
                    folder_id: 42,
                    result: Ok(()),
                })
                .unwrap();
            s.tx_msg
                .try_send(AppMsg::AssignmentSubmissionRefreshed {
                    course_id: 101,
                    folder_id: 42,
                    result: Err("Offline".into()),
                })
                .unwrap();
            s.poll(0.0, tx);
        });
        assert_eq!(rt.state.deadlines_cache[&101][0].submitted, Some(true));
        let a = rt.state.assignment.as_ref().unwrap();
        assert_eq!(a.folder_id, 99);
        assert_eq!(a.selected_files.len(), 1);
        assert!(!a.detail.as_ref().unwrap().submitted);
    }
}
