mod api;
mod assets;
mod auth;
mod cache;
mod cli;
mod motion;
mod note_editor;
mod office;
mod platform;
mod preview;
mod reader;
mod reader_ui;
mod scroll;
mod startup;
mod theme;
mod ui;
mod views;

use api::{
    ActivityAttachment, ActivityPost, AssignmentDetail, BASE, Client, Course, Deadline, GradeValue,
    Module, NewsItem, Toc, Topic,
};
use gpui::{div, prelude::*, px, rgb, *};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use theme::palette;
use ui::{fs, icon, icon_control, r_lg, r_md, r_pill, r_sm, tint};

actions!(rustzone, [QuitApp, HideApp, CloseWindow]);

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

pub use note_editor::NoteEditor;

#[derive(Clone, Debug)]
pub struct CourseSyncState {
    pub course_id: u64,
    pub completed: usize,
    pub total: usize,
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseTab {
    Content,
    Activity,
    Files,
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
    pub title: SharedString,
    pub folder: SharedString,
    pub kind: SharedString,
    pub is_cached: bool,
}

#[derive(Default)]
struct FrameProbe {
    scroll_check: bool,
    scroll_injected: bool,
    scroll_positions: Vec<f32>,
    started: Option<Instant>,
    last: Option<Instant>,
    intervals_ms: Vec<f64>,
    render_ms: Vec<f64>,
    reported: bool,
}

enum Load {
    Courses(Client, Vec<Course>),
    Image(u64, PathBuf),
    Content(u64, Arc<Toc>),
    News(u64, Vec<NewsItem>),
    Activity(u64, Vec<ActivityPost>),
    Deadlines(u64, Vec<Deadline>),
    Error(String),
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
    pub comment: String,
    pub editing_comment: bool,
    pub show_submission_form: bool,
    pub scroll: ScrollHandle,
}

pub enum ContentPreview {
    Text(String),
    Pdf {
        pdf_path: PathBuf,
        pages: Vec<(Arc<RenderImage>, f32)>,
        total: usize,
        loading_more: bool,
    },
    Workbook(office::NativeOfficeDoc),
    Error(String),
}

pub struct DocPreview {
    pub topic: Arc<Topic>,
    pub kind: String,
    pub local_path: Option<PathBuf>,
    pub pdf_path: Option<PathBuf>,
    pub office: Option<office::NativeOfficeDoc>,
    pub active_sheet: usize,
    pub text_mode: bool,
    pub page_images: HashMap<usize, Arc<RenderImage>>,
    pub loaded_pages: usize,
    pub total_pages: usize,
    pub page_texts: Vec<String>,
    pub page_layouts: Vec<preview::PdfPageLayout>,
    pub page_bounds: std::rc::Rc<std::cell::RefCell<HashMap<usize, Bounds<Pixels>>>>,
    pub viewport_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub pdf_selection: Option<(usize, usize, usize)>,
    pub pdf_dragging: bool,
    pub selected_blocks: Option<(usize, usize)>,
    pub zoom: f32,
    pub rendered_zoom: f32,
    pub render_gen: u64,
    pub match_index: usize,
    pub loading: bool,
    pub loading_more: bool,
    pub error: Option<String>,
    pub pdf_scroll: ScrollHandle,
    pub office_scroll: ScrollHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredField {
    Username,
    Password,
}

pub struct RustZone {
    pub scroll_motion: HashMap<scroll::Area, scroll::Motion>,
    pub dashboard_scroll: UniformListScrollHandle,
    pub module_scroll: ScrollHandle,
    pub feed_scroll: ScrollHandle,
    pub visible_courses_cache: Vec<Course>,
    pub reader: Option<reader_ui::Reader>,
    pub doc_preview: Option<DocPreview>,
    pub assignment: Option<AssignmentView>,
    pub reader_history: Vec<Arc<Topic>>,
    pub reader_forward: Vec<Arc<Topic>>,
    pub lightbox_image: Option<(PathBuf, String)>,
    pub page_cache: HashMap<String, Arc<reader::Document>>,
    pub page_images: HashMap<String, PathBuf>,
    pub cookie_file: PathBuf,
    pub client: Option<Client>,
    pub courses: Vec<Course>,
    pub images: HashMap<u64, PathBuf>,
    pub year: Option<u32>,
    pub view: View,
    pub course: Option<Course>,
    pub course_tab: CourseTab,
    pub toc: Option<Arc<Toc>>,
    pub content_cache: HashMap<u64, Arc<Toc>>,
    pub news_cache: HashMap<u64, Vec<NewsItem>>,
    pub activity_cache: HashMap<u64, Vec<ActivityPost>>,
    pub grades_cache: HashMap<u64, Vec<GradeValue>>,
    pub deadlines_cache: HashMap<u64, Vec<Deadline>>,
    pub module_desc_cache: HashMap<u64, Arc<reader::Document>>,
    pub rows: Vec<ResourceRow>,
    pub resource_scroll: UniformListScrollHandle,
    pub expanded: HashSet<u64>,
    pub downloading: HashSet<u64>,
    pub cached_topics: HashSet<u64>,
    pub selected_index: usize,
    pub keyboard_nav: bool,
    pub state: cache::AppState,
    pub downloads: cache::DownloadManifest,
    pub navigation: u64,
    initial_course: Option<u64>,
    initial_page: Option<u64>,
    benchmark: Option<FrameProbe>,
    pub visible_rows: usize,
    pub module: Option<u64>,
    pub content_selected: usize,
    pub content_scroll: ScrollHandle,
    pub content_preview_scroll: ScrollHandle,
    pub content_preview_zoom: f32,
    pub content_previews: HashMap<u64, ContentPreview>,
    pub content_preview_pending: HashSet<u64>,
    pub resource_filter: Option<String>,
    pub resource_filters_open: bool,
    pub available_kinds: Vec<String>,
    pub hidden_html_count: usize,
    pub query: String,
    pub searching: bool,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_selected: usize,
    pub palette_scroll: UniformListScrollHandle,
    pub cookie_modal: bool,
    pub cookie_modal_error: Option<String>,
    pub settings_modal: bool,
    pub settings_scroll: ScrollHandle,
    pub cache_stats: cache::CacheStats,
    pub deadline_filter: DeadlineFilter,
    pub note_editor: Option<NoteEditor>,
    pub course_sync: Option<CourseSyncState>,
    pub new_topics: HashSet<u64>,
    pub new_announcements: HashSet<u64>,
    pub new_grades: HashSet<(u64, String)>,
    pub available_themes: Vec<theme::ThemeEntry>,
    pub has_saved_credentials: bool,
    credentials_ready: bool,
    auth_error_pending: bool,
    pub cred_username: String,
    pub cred_password: String,
    pub cred_field: Option<CredField>,
    pub auth_in_progress: bool,
    silent_reauth_tried: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub status: String,
    pub help: bool,
    pub resizing_sidebar: bool,
    pub viewport_width: f32,
    pub generation: u64,
    pub focus: FocusHandle,
}

impl RustZone {
    fn new(options: cli::CliOptions, cx: &mut Context<Self>) -> Self {
        startup::record("window initialization started");
        let state = cache::AppState::load();
        // Load theme synchronously once (respecting any Settings override), then watch Omarchy's theme file.
        theme::apply(theme::Theme::load_with_overrides(
            state.theme_override.as_deref(),
            state.ui_font_size,
        ));
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let source = theme::theme_source_path();
            let mut stamp = theme::ThemeStamp::current(&source);
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if tx.is_closed() {
                    break;
                }
                let next_stamp = theme::ThemeStamp::current(&source);
                if next_stamp != stamp {
                    stamp = next_stamp;
                    if tx.send_blocking(()).is_err() {
                        break;
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while rx.recv().await.is_ok() {
                if this
                    .update(cx, |this, cx| {
                        if this.state.theme_override.is_none() {
                            this.reload_theme(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        // Hydrate from disk cache for instant startup & offline browsing.
        let cached_courses = cache::load_courses().unwrap_or_default();
        let cached_year = cached_courses.iter().filter_map(Course::year).max();
        let mut images = HashMap::new();
        for c in &cached_courses {
            if let Some(img_path) = cache::cached_course_image(c.id) {
                images.insert(c.id, img_path);
            }
        }
        let has_cache = !cached_courses.is_empty();

        let mut app = Self {
            scroll_motion: HashMap::new(),
            dashboard_scroll: UniformListScrollHandle::new(),
            module_scroll: ScrollHandle::new(),
            feed_scroll: ScrollHandle::new(),
            visible_courses_cache: Vec::new(),
            reader: None,
            doc_preview: None,
            assignment: None,
            reader_history: Vec::new(),
            reader_forward: Vec::new(),
            lightbox_image: None,
            page_cache: HashMap::new(),
            page_images: HashMap::new(),
            cookie_file: options.cookie,
            client: None,
            courses: cached_courses,
            images,
            year: cached_year,
            view: View::Courses,
            course: None,
            course_tab: CourseTab::Content,
            toc: None,
            content_cache: HashMap::new(),
            news_cache: HashMap::new(),
            activity_cache: HashMap::new(),
            grades_cache: HashMap::new(),
            deadlines_cache: HashMap::new(),
            module_desc_cache: HashMap::new(),
            rows: vec![],
            resource_scroll: UniformListScrollHandle::new(),
            expanded: HashSet::new(),
            downloading: HashSet::new(),
            cached_topics: HashSet::new(),
            selected_index: 0,
            keyboard_nav: false,
            state,
            downloads: cache::DownloadManifest::load(),
            navigation: 0,
            initial_course: options.initial_course,
            initial_page: options.initial_page,
            benchmark: options.benchmark.then(|| FrameProbe {
                scroll_check: options.scroll_check,
                ..Default::default()
            }),
            visible_rows: 0,
            module: None,
            content_selected: 0,
            content_scroll: ScrollHandle::new(),
            content_preview_scroll: ScrollHandle::new(),
            content_preview_zoom: 1.0,
            content_previews: HashMap::new(),
            content_preview_pending: HashSet::new(),
            resource_filter: None,
            resource_filters_open: false,
            available_kinds: Vec::new(),
            hidden_html_count: 0,
            query: String::new(),
            searching: false,
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            palette_scroll: UniformListScrollHandle::new(),
            cookie_modal: false,
            cookie_modal_error: None,
            settings_modal: false,
            settings_scroll: ScrollHandle::new(),
            cache_stats: cache::CacheStats::default(),
            deadline_filter: DeadlineFilter::All,
            note_editor: None,
            course_sync: None,
            new_topics: HashSet::new(),
            new_announcements: HashSet::new(),
            new_grades: HashSet::new(),
            available_themes: Vec::new(),
            has_saved_credentials: false,
            credentials_ready: false,
            auth_error_pending: false,
            cred_username: String::new(),
            cred_password: String::new(),
            cred_field: None,
            auth_in_progress: false,
            silent_reauth_tried: false,
            loading: !has_cache,
            error: None,
            status: if has_cache {
                "Loaded from cache · Syncing…".into()
            } else {
                "Connecting…".into()
            },
            help: false,
            resizing_sidebar: false,
            viewport_width: 1280.0,
            generation: 0,
            focus: cx.focus_handle(),
        };
        app.rebuild_visible_courses();
        app.load_startup_data(cx);
        app.refresh(cx);
        startup::record("window initialization finished");
        app
    }

    fn load_startup_data(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<_> = self.courses.iter().map(|course| course.id).collect();
        let (tx, rx) = async_channel::bounded(1);
        let credentials_tx = tx.clone();
        std::thread::spawn(move || {
            let _ = credentials_tx
                .send_blocking(startup::Loaded::Credentials(auth::has_saved_credentials()));
        });
        std::thread::spawn(move || {
            for id in ids {
                if tx.is_closed()
                    || tx
                        .send_blocking(startup::Loaded::Course(startup::CachedCourse::load(id)))
                        .is_err()
                {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(loaded) = rx.recv().await {
                if this
                    .update(cx, |this, cx| {
                        match loaded {
                            startup::Loaded::Credentials(saved) => {
                                // A user may have saved or cleared credentials while the lookup ran.
                                if !this.credentials_ready {
                                    this.has_saved_credentials = saved;
                                    this.credentials_ready = true;
                                    this.retry_startup_auth(cx);
                                }
                            }
                            startup::Loaded::Course(cached) => {
                                let id = cached.id;
                                // Live requests may finish before disk hydration; keep their newer data.
                                if let Some(toc) = cached.toc {
                                    this.content_cache
                                        .entry(id)
                                        .or_insert_with(|| Arc::new(toc));
                                    if this.course.as_ref().map(|course| course.id) == Some(id)
                                        && this.toc.is_none()
                                    {
                                        this.toc = this.content_cache.get(&id).cloned();
                                        this.module = this
                                            .toc
                                            .as_ref()
                                            .and_then(|toc| toc.modules.first())
                                            .map(|m| m.module_id);
                                        if let Some(mid) = this.module {
                                            this.expanded.insert(mid);
                                            this.warm_module_description(mid, cx);
                                        }
                                        this.rebuild_rows();
                                        this.loading = false;
                                        this.open_initial_page(cx);
                                    }
                                }
                                if let Some(news) = cached.news {
                                    this.news_cache.entry(id).or_insert(news);
                                }
                                if let Some(activity) = cached.activity {
                                    this.activity_cache.entry(id).or_insert(activity);
                                }
                                if let Some(grades) = cached.grades {
                                    this.grades_cache.entry(id).or_insert(grades);
                                }
                                if let Some(deadlines) = cached.deadlines {
                                    this.deadlines_cache.entry(id).or_insert(deadlines);
                                }
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
            startup::record("background cache and credential loading finished");
        })
        .detach();
    }

    fn retry_startup_auth(&mut self, cx: &mut Context<Self>) {
        if !self.auth_error_pending || !self.credentials_ready {
            return;
        }
        self.auth_error_pending = false;
        if !self.silent_reauth_tried
            && !self.auth_in_progress
            && (auth::has_saved_profile() || self.has_saved_credentials)
        {
            self.silent_reauth_tried = true;
            self.error = None;
            self.start_browser_login(true, cx);
        } else {
            self.error = Some("Sign in to DMU LearningZone to sync your courses.".into());
        }
    }

    pub(crate) fn drop_gpu_images(&self, images: Vec<Arc<RenderImage>>, cx: &mut Context<Self>) {
        if images.is_empty() {
            return;
        }
        // Delay dropping GPU textures until the next few frames have finished presenting.
        // GPUI 0.2's BladeAtlas::remove() destroys Vulkan VkImages immediately without
        // waiting for in-flight command buffers or pending uploads, which triggers
        // VK_ERROR_DEVICE_LOST on NVIDIA if called on the same frame the image was drawn.
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = cx.update(|cx| {
                for image in images {
                    cx.drop_image(image, None);
                }
            });
        })
        .detach();
    }

    pub(crate) fn clear_doc_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.doc_preview.take() {
            self.drop_gpu_images(prev.page_images.into_values().collect(), cx);
        }
    }

    pub(crate) fn clear_content_previews(&mut self, cx: &mut Context<Self>) {
        let mut images = Vec::new();
        for (_, preview) in self.content_previews.drain() {
            if let ContentPreview::Pdf { pages, .. } = preview {
                images.extend(pages.into_iter().map(|(img, _)| img));
            }
        }
        self.drop_gpu_images(images, cx);
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.page_cache.clear();
        self.clear_content_previews(cx);
        self.content_preview_pending.clear();
        let generation = self.generation;
        self.loading = true;
        self.error = None;
        self.auth_error_pending = false;
        self.status = "Connecting…".into();
        let cookie = self.cookie_file.clone();
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let client = Client::connect(&cookie)?;
                let courses = client.courses()?;
                cache::save_courses(&courses);
                tx.send_blocking(Load::Courses(client.clone(), courses.clone()))?;
                let newest = courses.iter().filter_map(Course::year).max();
                let warm_courses: Vec<_> = courses
                    .iter()
                    .filter(|c| c.year() == newest)
                    .cloned()
                    .collect();
                let warm_client = client.clone();
                let warm_tx = tx.clone();
                std::thread::spawn(move || {
                    for course in warm_courses {
                        if warm_tx.is_closed() {
                            break;
                        }
                        if let Ok(toc) = warm_client.toc(course.id) {
                            cache::save_toc(course.id, &toc);
                            if warm_tx
                                .send_blocking(Load::Content(course.id, Arc::new(toc)))
                                .is_err()
                            {
                                break;
                            }
                        }
                        if let Ok(news) = warm_client.news(course.id) {
                            cache::save_news(course.id, &news);
                            let _ = warm_tx.send_blocking(Load::News(course.id, news));
                        }
                        if let Ok(posts) = warm_client.activity_feed(course.id) {
                            cache::save_activity_feed(course.id, &posts);
                            let _ = warm_tx.send_blocking(Load::Activity(course.id, posts));
                        }
                        let deadlines = warm_client.deadlines(course.id);
                        cache::save_deadlines(course.id, &deadlines);
                        let _ = warm_tx.send_blocking(Load::Deadlines(course.id, deadlines));
                    }
                });
                for course in courses {
                    if !course.image_url.is_empty()
                        && let Ok(image) = client.image(&course)
                        && tx.send_blocking(Load::Image(course.id, image)).is_err()
                    {
                        break;
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                let _ = tx.send_blocking(Load::Error(error.to_string()));
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(message) = rx.recv().await {
                if this
                    .update(cx, |this, cx| {
                        if this.generation != generation {
                            return;
                        }
                        match message {
                            Load::Courses(client, courses) => {
                                this.auth_error_pending = false;
                                this.client = Some(client);
                                this.silent_reauth_tried = false;
                                if this.year.is_none() {
                                    this.year = courses.iter().filter_map(Course::year).max();
                                }
                                this.courses = courses;
                                let selected_index = this.selected_index;
                                let dashboard_scroll = this.dashboard_scroll.0.borrow().clone();
                                this.rebuild_visible_courses();
                                *this.dashboard_scroll.0.borrow_mut() = dashboard_scroll;
                                if this.view != View::Courses {
                                    this.selected_index = selected_index;
                                }
                                this.loading = false;
                                this.status = format!("{} courses", this.courses.len());
                                let requested = this.initial_course.take().and_then(|id| {
                                    this.courses.iter().find(|c| c.id == id).cloned()
                                });
                                // Refresh metadata in place. Opening the course is navigation:
                                // it resets the tab, module, filters, and active document.
                                if let Some(current) = &mut this.course {
                                    if let Some(updated) = this.courses.iter().find(|c| c.id == current.id) {
                                        *current = updated.clone();
                                    }
                                } else if let Some(course) = requested {
                                    this.open_course(course, cx);
                                }
                            }
                            Load::Image(id, path) => {
                                this.images.insert(id, path);
                            }
                            Load::Content(id, toc) => {
                                let incoming_ids: HashSet<u64> =
                                    toc.all_topic_ids().into_iter().collect();
                                if let Some(prev_seen) = this.state.seen_topics.get(&id) {
                                    let added: Vec<u64> = incoming_ids
                                        .difference(prev_seen)
                                        .copied()
                                        .collect();
                                    if !added.is_empty() {
                                        for tid in &added {
                                            this.new_topics.insert(*tid);
                                        }
                                        if this.state.notifications_enabled {
                                            let course_name = this
                                                .courses
                                                .iter()
                                                .find(|c| c.id == id)
                                                .map(|c| c.title().to_owned())
                                                .unwrap_or_else(|| "Course".into());
                                            cache::send_desktop_notification(
                                                &format!("New content in {course_name}"),
                                                &format!(
                                                    "{} new item{} added",
                                                    added.len(),
                                                    if added.len() == 1 { "" } else { "s" }
                                                ),
                                            );
                                        }
                                    }
                                }
                                this.state.seen_topics.insert(id, incoming_ids);
                                this.state.save();
                                this.content_cache.insert(id, Arc::clone(&toc));
                                if this.course.as_ref().map(|c| c.id) == Some(id) {
                                    this.toc = Some(toc);
                                    this.rebuild_rows_preserving_location();
                                    this.warm_content_selection(cx);
                                }
                            }
                            Load::News(id, items) => {
                                let had_seen = !this.state.seen_announcements.is_empty();
                                let mut newly_added = 0usize;
                                let mut first_title = String::new();
                                for item in &items {
                                    if !this.state.seen_announcements.contains(&item.id) {
                                        if had_seen {
                                            this.new_announcements.insert(item.id);
                                            newly_added += 1;
                                            if first_title.is_empty() {
                                                first_title = item.title.clone();
                                            }
                                        } else {
                                            this.state.seen_announcements.insert(item.id);
                                        }
                                    }
                                }
                                if !had_seen && !items.is_empty() {
                                    this.state.save();
                                } else if newly_added > 0 && this.state.notifications_enabled {
                                    cache::send_desktop_notification(
                                        &format!(
                                            "{newly_added} new announcement{}",
                                            if newly_added == 1 { "" } else { "s" }
                                        ),
                                        &first_title,
                                    );
                                }
                                this.news_cache.insert(id, items);
                            }
                            Load::Activity(id, items) => {
                                this.activity_cache.insert(id, items);
                            }
                            Load::Deadlines(id, items) => {
                                this.deadlines_cache.insert(id, items);
                            }
                            Load::Error(error) => {
                                let looks_like_auth = error.contains("expired")
                                    || error.contains("sign-in")
                                    || error.contains("Cannot read session file")
                                    || error.contains("denied access")
                                    || error.contains("Cookie");
                                this.error = Some(error);
                                this.loading = false;
                                this.status = if this.courses.is_empty() {
                                    "Connection needs attention".into()
                                } else {
                                    "Offline mode (showing cached courses)".into()
                                };
                                if looks_like_auth {
                                    this.auth_error_pending = true;
                                    this.retry_startup_auth(cx);
                                }
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub fn start_browser_login(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.auth_in_progress {
            return;
        }
        self.auth_in_progress = true;
        self.cookie_modal_error = None;
        self.status = if silent {
            "Renewing DMU session in background…".into()
        } else {
            "Sign in with DMU in the popup window…".into()
        };
        let cookie_file = self.cookie_file.clone();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = auth::browser_login(&cookie_file, silent).map_err(|e| e.to_string());
            let _ = tx.send_blocking(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.auth_in_progress = false;
                    match result {
                        Ok(auth::LoginOutcome::SignedIn) => {
                            this.cookie_modal = false;
                            this.cookie_modal_error = None;
                            this.cred_field = None;
                            this.cred_password.clear();
                            this.error = None;
                            this.status = "Signed in · Loading courses…".into();
                            this.refresh(cx);
                        }
                        Ok(auth::LoginOutcome::NeedsInteractive) => {
                            if silent {
                                if this.has_saved_credentials {
                                    this.status = "MFA approval needed — complete in popup…".into();
                                    this.start_browser_login(false, cx);
                                } else {
                                    this.error = Some(
                                        "Your DMU session needs sign-in. Click Sign in with DMU."
                                            .into(),
                                    );
                                    this.status = "Session expired — click Sign in with DMU".into();
                                }
                            }
                        }
                        Ok(auth::LoginOutcome::InvalidCredentials) => {
                            let msg = "Saved DMU username or password was rejected. Update or forget it in Sign in.".to_owned();
                            this.error = Some(msg.clone());
                            this.cookie_modal_error = Some(msg);
                            this.status = "Saved DMU login rejected".into();
                        }
                        Err(err) => {
                            if !silent {
                                this.error = Some(err.clone());
                            }
                            this.cookie_modal_error = Some(err);
                            this.status = "Sign-in did not complete".into();
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn reload_theme(&mut self, cx: &mut Context<Self>) {
        theme::apply(theme::Theme::load_with_overrides(
            self.state.theme_override.as_deref(),
            self.state.ui_font_size,
        ));
        cx.notify();
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        if self.available_themes.is_empty() {
            self.available_themes = theme::available_themes();
        }
        self.settings_modal = true;
        self.refresh_cache_stats();
        cx.notify();
    }

    pub fn set_theme_override(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.state.theme_override = name;
        self.state.save();
        self.reload_theme(cx);
    }

    pub fn adjust_ui_font_size(&mut self, delta: f32, cx: &mut Context<Self>) {
        let current = self.state.ui_font_size.unwrap_or_else(|| palette().font_size);
        let next = (current + delta).clamp(12.0, 22.0);
        self.state.ui_font_size = Some(next);
        self.state.save();
        self.reload_theme(cx);
    }

    pub fn reset_ui_font_size(&mut self, cx: &mut Context<Self>) {
        self.state.ui_font_size = None;
        self.state.save();
        self.reload_theme(cx);
    }

    pub fn save_dmu_credentials(&mut self, cx: &mut Context<Self>) {
        match auth::save_credentials(&self.cred_username, &self.cred_password) {
            Ok(()) => {
                self.cred_password.clear();
                self.cred_field = None;
                self.has_saved_credentials = true;
                self.credentials_ready = true;
                self.cookie_modal_error = None;
                self.silent_reauth_tried = false;
                self.status = "DMU login saved to keyring · Signing in…".into();
                self.start_browser_login(true, cx);
            }
            Err(err) => {
                self.cookie_modal_error = Some(err.to_string());
                cx.notify();
            }
        }
    }

    pub fn clear_dmu_credentials(&mut self, cx: &mut Context<Self>) {
        match auth::clear_credentials() {
            Ok(()) => {
                self.cred_username.clear();
                self.cred_password.clear();
                self.cred_field = None;
                self.has_saved_credentials = false;
                self.credentials_ready = true;
                self.cookie_modal_error = None;
                self.status = "Removed saved DMU login from system keyring".into();
            }
            Err(err) => {
                self.cookie_modal_error = Some(err.to_string());
            }
        }
        cx.notify();
    }

    pub fn paste_cookie_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(raw) = cx.read_from_clipboard().and_then(|c| c.text()) else {
            self.cookie_modal_error = Some("Clipboard is empty.".into());
            cx.notify();
            return;
        };
        match cache::save_cookie_atomic(&self.cookie_file, &raw) {
            Ok(()) => {
                self.cookie_modal = false;
                self.cookie_modal_error = None;
                self.status = "Cookie saved · Reconnecting…".into();
                self.refresh(cx);
            }
            Err(err) => {
                self.cookie_modal_error = Some(err.to_string());
                cx.notify();
            }
        }
    }

    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.save_reader_scroll();
        self.scroll_motion.clear();
        self.reader = None;
        self.clear_doc_preview(cx);
        self.assignment = None;
        self.lightbox_image = None;
        self.view = view;
        if view != View::Course {
            self.course = None;
            self.toc = None;
            self.rows.clear();
            self.module = None;
            self.clear_content_previews(cx);
            self.content_preview_pending.clear();
        }
        if view == View::Grades {
            self.fetch_all_grades(cx);
        }
        self.query.clear();
        self.searching = false;
        self.selected_index = 0;
        self.keyboard_nav = false;
        self.navigation += 1;
        if view == View::Courses {
            self.rebuild_visible_courses();
        }
        cx.notify();
    }

    pub fn home(&mut self, cx: &mut Context<Self>) {
        self.set_view(View::Courses, cx);
    }

    pub fn set_course_tab(&mut self, tab: CourseTab, cx: &mut Context<Self>) {
        if self.course_tab != tab {
            self.navigation += 1;
        }
        self.course_tab = tab;
        if tab != CourseTab::Content {
            self.save_reader_scroll();
            self.reader = None;
            self.clear_doc_preview(cx);
            self.assignment = None;
        }
        self.query.clear();
        self.searching = false;
        self.selected_index = 0;
        if let Some(course) = &self.course {
            let id = course.id;
            match tab {
                CourseTab::Activity => {
                    if !self.news_cache.contains_key(&id) {
                        self.fetch_course_news(id, cx);
                    }
                    if !self.activity_cache.contains_key(&id) {
                        self.fetch_course_activity(id, cx);
                    }
                }
                CourseTab::Grades if !self.grades_cache.contains_key(&id) => {
                    self.fetch_course_grades(id, cx);
                }
                CourseTab::Files => {
                    self.module = None;
                    self.rebuild_rows();
                }
                CourseTab::Content => {
                    if self.module.is_none()
                        && let Some(first_id) = self
                            .toc
                            .as_ref()
                            .and_then(|t| t.modules.first())
                            .map(|m| m.module_id)
                    {
                        self.module = Some(first_id);
                        self.warm_module_description(first_id, cx);
                    }
                }
                _ => {}
            }
        }
        cx.notify();
    }

    fn fetch_course_activity(&mut self, course_id: u64, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let generation = self.generation;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = client.activity_feed(course_id);
            if let Ok(ref items) = res {
                cache::save_activity_feed(course_id, items);
            }
            let _ = tx.send_blocking(res.map_err(|e| e.to_string()));
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(items)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation == generation {
                        this.activity_cache.insert(course_id, items);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn warm_module_description(&mut self, module_id: u64, cx: &mut Context<Self>) {
        let Some(toc) = &self.toc else {
            return;
        };
        let Some(module) = toc.modules.iter().find_map(|m| m.find(module_id)) else {
            return;
        };
        let html = module.description.html.trim();
        if html.is_empty() {
            return;
        }
        let doc = if let Some(existing) = self.module_desc_cache.get(&module_id) {
            Arc::clone(existing)
        } else {
            let base = url::Url::parse(BASE).unwrap();
            let parsed = Arc::new(reader::Document::parse(html, base));
            self.module_desc_cache.insert(module_id, Arc::clone(&parsed));
            parsed
        };
        let images: Vec<String> = doc
            .blocks
            .iter()
            .filter_map(|b| match b {
                reader::Block::Image { url, .. } if !self.page_images.contains_key(url) => {
                    Some(url.clone())
                }
                _ => None,
            })
            .collect();
        if images.is_empty() {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        let (tx, rx) = async_channel::unbounded();
        for img_url in images {
            let client = client.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Ok(path) = client.page_image(&img_url) {
                    let _ = tx.send_blocking((img_url, path));
                }
            });
        }
        drop(tx);
        cx.spawn(async move |this, cx| {
            while let Ok((url, path)) = rx.recv().await {
                if this
                    .update(cx, |this, cx| {
                        this.page_images.insert(url, path);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn open_activity_attachment(&mut self, att: ActivityAttachment, cx: &mut Context<Self>) {
        if att.url.starts_with("https://learningzone.dmu.ac.uk/content/") {
            let topic = Arc::new(Topic {
                topic_id: {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    att.url.hash(&mut h);
                    h.finish()
                },
                title: att.name,
                url: att.url,
                type_identifier: "File".into(),
                is_locked: false,
                last_modified_date: None,
                tool_item_id: None,
                activity_type: None,
                unread: None,
            });
            self.resource(topic, true, cx);
        } else {
            self.open_url(&att.url, cx);
        }
    }

    fn fetch_course_news(&mut self, course_id: u64, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let generation = self.generation;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = client.news(course_id);
            if let Ok(ref items) = res {
                cache::save_news(course_id, items);
            }
            let _ = tx.send_blocking(res.map_err(|e| e.to_string()));
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(items)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation == generation {
                        this.news_cache.insert(course_id, items);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn fetch_course_grades(&mut self, course_id: u64, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let generation = self.generation;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = client.grades(course_id);
            if let Ok(ref items) = res {
                cache::save_grades(course_id, items);
            }
            let _ = tx.send_blocking(res.map_err(|e| e.to_string()));
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(items)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation == generation {
                        let incoming: HashSet<String> = items
                            .iter()
                            .map(|g| format!("{}:{}", g.grade_object_name, g.display_score()))
                            .collect();
                        if let Some(prev) = this.state.seen_grades.get(&course_id) {
                            let added: Vec<String> = incoming.difference(prev).cloned().collect();
                            if !added.is_empty() {
                                for key in &added {
                                    this.new_grades.insert((course_id, key.clone()));
                                }
                                if this.state.notifications_enabled {
                                    let course_name = this
                                        .courses
                                        .iter()
                                        .find(|c| c.id == course_id)
                                        .map(|c| c.title().to_owned())
                                        .unwrap_or_else(|| "Course".into());
                                    cache::send_desktop_notification(
                                        &format!("New grade in {course_name}"),
                                        &added[0],
                                    );
                                }
                            }
                        }
                        if !incoming.is_empty() {
                            this.state.seen_grades.insert(course_id, incoming);
                            this.state.save();
                        }
                        this.grades_cache.insert(course_id, items);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn fetch_all_grades(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self
            .courses
            .iter()
            .filter(|c| self.year.is_none() || c.year() == self.year)
            .map(|c| c.id)
            .collect();
        for id in ids {
            self.fetch_course_grades(id, cx);
        }
    }

    pub fn export_deadlines_ics(&mut self, cx: &mut Context<Self>) {
        let mut all = Vec::new();
        for course in &self.courses {
            if let Some(items) = self.deadlines_cache.get(&course.id) {
                all.extend(items.iter().cloned());
            }
        }
        let ics = api::export_deadlines_ics(&all, &self.courses);
        let dir = cache::downloads_dir();
        if let Err(err) = api::private_dir(&dir) {
            self.error = Some(format!("Could not create downloads folder: {err}"));
            cx.notify();
            return;
        }
        let target = dir.join("deadlines.ics");
        match std::fs::write(&target, ics) {
            Ok(()) => {
                self.status = format!("Exported deadlines to {}", target.display());
            }
            Err(err) => {
                self.error = Some(format!("Failed to write {}: {err}", target.display()));
            }
        }
        cx.notify();
    }

    pub fn open_note_editor(
        &mut self,
        course_id: u64,
        topic_id: u64,
        title: String,
        cx: &mut Context<Self>,
    ) {
        let content = cache::load_topic_note(course_id, topic_id);
        self.note_editor = Some(NoteEditor::new(course_id, topic_id, title, content));
        cx.notify();
    }

    pub fn save_and_close_note_editor(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.note_editor.take() {
            match cache::save_topic_note(editor.course_id, editor.topic_id, &editor.content) {
                Ok(()) => {
                    self.status = if editor.content.trim().is_empty() {
                        format!("Cleared note for {}", editor.title)
                    } else {
                        format!("Saved note for {}", editor.title)
                    };
                }
                Err(err) => {
                    self.error = Some(format!("Could not save note: {err}"));
                }
            }
        }
        cx.notify();
    }

    pub fn jump_next_unread(&mut self, cx: &mut Context<Self>) {
        let Some(toc) = self.toc.clone() else {
            return;
        };
        fn find_first_unread(modules: &[Module]) -> Option<Topic> {
            for m in modules {
                for t in &m.topics {
                    if !t.is_locked && !t.is_completed() {
                        return Some(t.clone());
                    }
                }
                if let Some(found) = find_first_unread(&m.modules) {
                    return Some(found);
                }
            }
            None
        }
        if let Some(topic) = find_first_unread(&toc.modules) {
            self.resource(Arc::new(topic), true, cx);
        } else {
            self.status = "All items in this course are completed!".into();
            cx.notify();
        }
    }

    pub fn start_course_offline_sync(&mut self, cx: &mut Context<Self>) {
        let Some(course) = self.course.clone() else {
            return;
        };
        let Some(toc) = self.toc.clone() else {
            return;
        };
        let Some(client) = self.client.clone() else {
            self.error = Some("Connect to LearningZone to sync this course offline.".into());
            cx.notify();
            return;
        };
        if self.course_sync.is_some() {
            return;
        }
        let mut targets: Vec<(String, Topic)> = Vec::new();
        fn collect_uncached(
            modules: &[Module],
            manifest: &cache::DownloadManifest,
            out: &mut Vec<(String, Topic)>,
        ) {
            for m in modules {
                for t in &m.topics {
                    if t.file()
                        && !t.is_locked
                        && cache::cached_resource_path_with_manifest(t, manifest).is_none()
                    {
                        out.push((m.title.clone(), t.clone()));
                    }
                }
                collect_uncached(&m.modules, manifest, out);
            }
        }
        collect_uncached(&toc.modules, &self.downloads, &mut targets);
        if targets.is_empty() {
            self.status = "All files in this course are already available offline.".into();
            cx.notify();
            return;
        }
        let total = targets.len();
        let course_id = course.id;
        let course_title = course.title().to_owned();
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_bg = Arc::clone(&cancel);
        let manifest_snapshot = self.downloads.clone();
        self.course_sync = Some(CourseSyncState {
            course_id,
            completed: 0,
            total,
            cancel,
        });
        self.status = format!("Syncing 0/{total} files for offline access…");
        cx.notify();

        let (tx, rx) = async_channel::unbounded::<(u64, Option<(PathBuf, String)>)>();
        std::thread::spawn(move || {
            let base = cache::downloads_dir();
            for (module_title, topic) in targets {
                if cancel_bg.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let kind = topic.kind();
                let res = if kind == "HTML" || kind == "HTM" {
                    client.download(&topic).ok().map(|p| (p, cache::topic_revision(&topic)))
                } else if let Some(target) = cache::library_target_path(
                    &base,
                    &course_title,
                    &module_title,
                    &topic,
                    &manifest_snapshot,
                ) {
                    client
                        .download_to(&topic, &target, 0o644)
                        .ok()
                        .map(|()| (target, cache::topic_revision(&topic)))
                } else {
                    client.download(&topic).ok().map(|p| (p, cache::topic_revision(&topic)))
                };
                if tx.send_blocking((topic.topic_id, res)).is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok((topic_id, saved)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if let Some((path, rev)) = saved {
                        this.downloads.record(topic_id, path, rev);
                        this.cached_topics.insert(topic_id);
                    }
                    if let Some(sync) = &mut this.course_sync {
                        sync.completed += 1;
                        this.status = format!(
                            "Syncing {}/{} files for offline access…",
                            sync.completed, sync.total
                        );
                    }
                    this.rebuild_rows();
                    cx.notify();
                });
            }
            let _ = this.update(cx, |this, cx| {
                if let Some(sync) = this.course_sync.take() {
                    let cancelled = sync.cancel.load(std::sync::atomic::Ordering::Relaxed);
                    this.status = if cancelled {
                        format!("Offline sync cancelled ({}/{})", sync.completed, sync.total)
                    } else {
                        format!("Synced {} files for offline access", sync.completed)
                    };
                    this.rebuild_rows();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn cancel_course_offline_sync(&mut self, cx: &mut Context<Self>) {
        if let Some(sync) = &self.course_sync {
            sync.cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.status = "Cancelling offline sync…".into();
            cx.notify();
        }
    }

    pub fn refresh_cache_stats(&mut self) {
        self.cache_stats = cache::cache_stats();
    }

    pub fn clear_preview_cache(&mut self, cx: &mut Context<Self>) {
        match cache::clear_preview_cache() {
            Ok(freed) => {
                self.refresh_cache_stats();
                self.status = format!("Cleared {} of preview cache", cache::format_bytes(freed));
            }
            Err(err) => {
                self.error = Some(format!("Could not clear preview cache: {err}"));
            }
        }
        cx.notify();
    }

    pub fn open_course(&mut self, course: Course, cx: &mut Context<Self>) {
        self.content_selected = 0;
        self.content_scroll.set_offset(point(px(0.), px(0.)));
        self.save_reader_scroll();
        self.scroll_motion.clear();
        self.reader = None;
        self.clear_doc_preview(cx);
        self.clear_content_previews(cx);
        self.content_preview_pending.clear();
        self.assignment = None;
        self.reader_history.clear();
        self.reader_forward.clear();
        self.lightbox_image = None;
        let id = course.id;
        self.view = View::Course;
        self.course = Some(course);
        self.course_tab = CourseTab::Content;
        self.toc = self.content_cache.get(&id).cloned();
        self.module = self
            .toc
            .as_ref()
            .and_then(|t| t.modules.first())
            .map(|m| m.module_id);
        self.resource_filter = None;
        self.query.clear();
        self.searching = false;
        self.selected_index = 0;
        self.keyboard_nav = false;
        self.navigation += 1;
        self.expanded.clear();
        if let Some(first_id) = self.module {
            self.expanded.insert(first_id);
            self.warm_module_description(first_id, cx);
        }
        if !self.activity_cache.contains_key(&id) {
            self.fetch_course_activity(id, cx);
        }
        if !self.news_cache.contains_key(&id) {
            self.fetch_course_news(id, cx);
        }
        self.rebuild_rows();
        self.warm_content_selection(cx);
        self.loading = self.toc.is_none() && self.client.is_some();
        if !self.loading {
            self.status = format!("{} resources", self.rows.len());
            self.open_initial_page(cx);
            cx.notify();
            return;
        }
        let Some(client) = self.client.clone() else {
            cx.notify();
            return;
        };
        let generation = self.generation;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = client.toc(id);
            if let Ok(ref toc) = res {
                cache::save_toc(id, toc);
            }
            let _ = tx.send_blocking(res.map_err(|e| e.to_string()));
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation != generation
                        || this.course.as_ref().map(|c| c.id) != Some(id)
                    {
                        return;
                    }
                    this.loading = false;
                    match result {
                        Ok(toc) => {
                            this.status = format!(
                                "{} resources",
                                toc.modules.iter().map(Module::count).sum::<usize>()
                            );
                            let toc = Arc::new(toc);
                            if this.module.is_none()
                                && let Some(first_id) = toc.modules.first().map(|m| m.module_id)
                            {
                                this.module = Some(first_id);
                                this.expanded.insert(first_id);
                            }
                            this.content_cache.insert(id, Arc::clone(&toc));
                            this.toc = Some(toc);
                            if let Some(mid) = this.module {
                                this.warm_module_description(mid, cx);
                            }
                            this.rebuild_rows();
                            this.open_initial_page(cx);
                        }
                        Err(error) => this.error = Some(error),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn jump_to_topic(&mut self, course_id: u64, topic_id: u64, cx: &mut Context<Self>) {
        if let Some(course) = self.courses.iter().find(|c| c.id == course_id).cloned() {
            self.initial_page = Some(topic_id);
            self.open_course(course, cx);
        }
    }

    fn open_initial_page(&mut self, cx: &mut Context<Self>) {
        if self.toc.is_none() {
            return;
        }
        if let Some(id) = self.initial_page.take()
            && let Some(topic) = self
                .toc
                .as_ref()
                .and_then(|toc| toc.modules.iter().find_map(|module| module.find_topic(id)))
                .map(|topic| Arc::new(topic.clone()))
        {
            self.resource(topic, true, cx);
        }
    }

    pub fn rebuild_visible_courses(&mut self) {
        self.scroll_motion.remove(&scroll::Area::Courses);
        let query = self.query.to_lowercase();
        let mut courses: Vec<Course> = self
            .courses
            .iter()
            .filter(|c| self.year.is_none() || c.year() == self.year)
            .filter(|c| {
                query.is_empty()
                    || c.name.to_lowercase().contains(&query)
                    || c.code.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        let sort = self.state.course_sort;
        courses.sort_by(|a, b| {
            let pin_cmp = self
                .state
                .is_course_pinned(b.id)
                .cmp(&self.state.is_course_pinned(a.id));
            if pin_cmp != std::cmp::Ordering::Equal {
                return pin_cmp;
            }
            match sort {
                cache::CourseSort::Year => b
                    .year()
                    .cmp(&a.year())
                    .then_with(|| a.title().to_lowercase().cmp(&b.title().to_lowercase())),
                cache::CourseSort::Name => a.title().to_lowercase().cmp(&b.title().to_lowercase()),
                cache::CourseSort::Resources => {
                    let count = |id: u64| {
                        self.content_cache
                            .get(&id)
                            .map(|t| t.modules.iter().map(Module::count).sum::<usize>())
                            .unwrap_or(0)
                    };
                    count(b.id)
                        .cmp(&count(a.id))
                        .then_with(|| a.title().to_lowercase().cmp(&b.title().to_lowercase()))
                }
            }
        });
        self.visible_courses_cache = courses;
        if self.selected_index >= self.visible_courses_cache.len() {
            self.selected_index = 0;
        }
        self.dashboard_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    pub fn mark_topic_cached(&mut self, topic_id: u64) {
        for row in &mut self.rows {
            if row.topic.topic_id == topic_id {
                row.is_cached = true;
            }
        }
    }

    fn rebuild_rows_preserving_location(&mut self) {
        let selected = self.rows.get(self.selected_index).map(|row| row.topic.topic_id);
        let scroll = self.resource_scroll.0.borrow().clone();
        self.rebuild_rows();
        *self.resource_scroll.0.borrow_mut() = scroll;
        if let Some(index) = selected.and_then(|id| self.rows.iter().position(|row| row.topic.topic_id == id)) {
            self.selected_index = index;
        }
    }

    pub fn rebuild_rows(&mut self) {
        self.scroll_motion.remove(&scroll::Area::Resources);
        self.rows.clear();
        let Some(toc) = &self.toc else {
            return;
        };
        let modules: Vec<&Module> = if let Some(id) = self.module {
            toc.modules
                .iter()
                .find_map(|m| m.find(id))
                .into_iter()
                .collect()
        } else {
            toc.modules.iter().collect()
        };
        let cache_root = cache::cache_dir();
        let downloads = &self.downloads;
        fn collect(
            module: &Module,
            query: &str,
            locked: bool,
            cache_root: &std::path::Path,
            downloads: &cache::DownloadManifest,
            rows: &mut Vec<ResourceRow>,
        ) {
            for topic in &module.topics {
                if !query.is_empty()
                    && !topic.title.to_lowercase().contains(query)
                    && !module.title.to_lowercase().contains(query)
                {
                    continue;
                }
                let mut topic = topic.clone();
                topic.is_locked |= locked || module.is_locked;
                let rev = cache::topic_revision(&topic);
                let is_cached = topic.file()
                    && (downloads.get_existing(topic.topic_id, &rev).is_some()
                        || cache::resource_target_path(cache_root, &topic)
                            .is_some_and(|p| p.is_file()));
                rows.push(ResourceRow {
                    title: topic.title.clone().into(),
                    folder: module.title.clone().into(),
                    kind: topic.kind().into(),
                    is_cached,
                    topic: Arc::new(topic),
                });
            }
            for child in &module.modules {
                collect(
                    child,
                    query,
                    locked || module.is_locked,
                    cache_root,
                    downloads,
                    rows,
                );
            }
        }
        let query = self.query.to_lowercase();
        let mut all_rows = Vec::new();
        for module in modules {
            collect(module, &query, false, &cache_root, downloads, &mut all_rows);
        }
        self.cached_topics.clear();
        for r in &all_rows {
            if r.is_cached {
                self.cached_topics.insert(r.topic.topic_id);
            }
        }

        // Collect distinct kinds present in this module before applying the type filter.
        let mut kinds: Vec<String> = Vec::new();
        let mut has_offline = false;
        let mut html_count = 0usize;
        let mut non_html_count = 0usize;
        for row in &all_rows {
            if row.is_cached {
                has_offline = true;
            }
            let is_html = matches!(row.kind.as_ref(), "HTML" | "HTM");
            if is_html {
                html_count += 1;
            } else {
                non_html_count += 1;
            }
            let k = if is_html {
                "HTML".to_owned()
            } else {
                row.kind.to_string()
            };
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        kinds.sort();
        // Keep HTML pages at the end of the filter chips so real files come first.
        if let Some(pos) = kinds.iter().position(|k| k == "HTML") {
            let html = kinds.remove(pos);
            kinds.push(html);
        }
        if has_offline {
            kinds.push("OFFLINE".into());
        }
        self.available_kinds = kinds;

        if let Some(filter) = &self.resource_filter {
            self.hidden_html_count = 0;
            all_rows.retain(|r| {
                if filter == "OFFLINE" {
                    r.is_cached
                } else if filter == "HTML" {
                    matches!(r.kind.as_ref(), "HTML" | "HTM")
                } else {
                    r.kind.as_ref() == filter.as_str()
                }
            });
        } else if query.is_empty() && non_html_count > 0 && html_count > 0 {
            // Hide boilerplate HTML wrapper pages by default when real files/links exist;
            // they remain 1 click away via the "Pages (N)" chip or via search (`/`).
            self.hidden_html_count = html_count;
            all_rows.retain(|r| !matches!(r.kind.as_ref(), "HTML" | "HTM"));
        } else {
            self.hidden_html_count = 0;
        }

        let course_id = self.course.as_ref().map(|c| c.id).unwrap_or(0);
        let sort = self.state.resource_sort;
        match sort {
            cache::ResourceSort::CourseOrder => {
                all_rows.sort_by_key(|r| !self.state.is_topic_pinned(course_id, r.topic.topic_id));
            }
            cache::ResourceSort::Name => {
                all_rows.sort_by(|a, b| {
                    self.state
                        .is_topic_pinned(course_id, b.topic.topic_id)
                        .cmp(&self.state.is_topic_pinned(course_id, a.topic.topic_id))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
            cache::ResourceSort::Type => {
                all_rows.sort_by(|a, b| {
                    self.state
                        .is_topic_pinned(course_id, b.topic.topic_id)
                        .cmp(&self.state.is_topic_pinned(course_id, a.topic.topic_id))
                        .then_with(|| a.kind.cmp(&b.kind))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
            cache::ResourceSort::Modified => {
                all_rows.sort_by(|a, b| {
                    self.state
                        .is_topic_pinned(course_id, b.topic.topic_id)
                        .cmp(&self.state.is_topic_pinned(course_id, a.topic.topic_id))
                        .then_with(|| b.topic.last_modified_date.cmp(&a.topic.last_modified_date))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
        }
        self.rows = all_rows;
        if self.selected_index >= self.rows.len() {
            self.selected_index = 0;
        }
        self.resource_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    pub fn select_module(&mut self, id: Option<u64>, cx: &mut Context<Self>) {
        self.save_reader_scroll();
        self.scroll_motion.clear();
        self.reader = None;
        self.clear_doc_preview(cx);
        self.assignment = None;
        self.course_tab = CourseTab::Content;
        self.module = id;
        self.content_selected = 0;
        self.content_scroll.set_offset(point(px(0.), px(0.)));
        if let Some(mid) = id {
            self.expanded.insert(mid);
            self.warm_module_description(mid, cx);
        }
        self.query.clear();
        self.resource_filter = None;
        self.selected_index = 0;
        self.keyboard_nav = false;
        self.navigation += 1;
        self.rebuild_rows();
        self.warm_content_selection(cx);
        cx.notify();
    }

    pub fn step_lesson(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(toc) = &self.toc else {
            return;
        };
        let mut flat: Vec<Topic> = Vec::new();
        fn collect_all(m: &Module, out: &mut Vec<Topic>) {
            out.extend(m.topics.iter().cloned());
            for child in &m.modules {
                collect_all(child, out);
            }
        }
        for m in &toc.modules {
            collect_all(m, &mut flat);
        }
        if flat.is_empty() {
            return;
        }
        let current_id = self
            .reader
            .as_ref()
            .map(|r| r.topic.topic_id)
            .or_else(|| self.doc_preview.as_ref().map(|p| p.topic.topic_id))
            .or_else(|| {
                self.assignment
                    .as_ref()
                    .and_then(|a| a.topic.as_ref())
                    .map(|t| t.topic_id)
            });
        let next_ix = match current_id.and_then(|id| flat.iter().position(|t| t.topic_id == id)) {
            Some(ix) => {
                let target = ix as isize + delta;
                if target < 0 || target >= flat.len() as isize {
                    return;
                }
                target as usize
            }
            None => 0,
        };
        let topic = Arc::new(flat[next_ix].clone());
        self.resource(topic, true, cx);
    }

    pub fn open_url(&mut self, url: &str, cx: &mut Context<Self>) {
        match url::Url::parse(BASE).and_then(|base| base.join(url)) {
            Ok(url) if matches!(url.scheme(), "http" | "https" | "mailto") => {
                if platform::open_target(url.as_str()).is_err() {
                    self.error = Some(format!(
                        "Could not start your browser. Check that `{}` is available.",
                        platform::open_command_name()
                    ));
                }
            }
            _ => {
                self.error = Some(
                    "This resource has an unsupported link. Open the course in LearningZone."
                        .into(),
                )
            }
        }
        cx.notify();
    }

    fn folder_for_topic(&self, topic_id: u64) -> String {
        self.rows
            .iter()
            .find(|r| r.topic.topic_id == topic_id)
            .map(|r| r.folder.to_string())
            .unwrap_or_else(|| "Resources".into())
    }

    pub fn open_doc_preview(&mut self, topic: Arc<Topic>, cx: &mut Context<Self>) {
        self.save_reader_scroll();
        self.scroll_motion.clear();
        self.reader = None;
        self.lightbox_image = None;
        let kind = topic.kind();
        let topic_id = topic.topic_id;
        let revision = cache::topic_revision(&topic);
        if let Some(course) = &self.course {
            self.state.record_recent(cache::RecentTopic {
                course_id: course.id,
                course_title: course.title().to_owned(),
                topic_id,
                title: topic.title.clone(),
                kind: kind.clone(),
            });
        }
        let existing = self
            .downloads
            .get_existing(topic_id, &revision)
            .or_else(|| cache::cached_resource_path_with_manifest(&topic, &self.downloads));
        let is_office = office::is_native_office(&kind);
        self.clear_doc_preview(cx);
        self.clear_content_previews(cx);
        self.content_preview_pending.clear();
        self.doc_preview = Some(DocPreview {
            topic: Arc::clone(&topic),
            kind: kind.clone(),
            local_path: existing.clone(),
            pdf_path: None,
            office: None,
            active_sheet: 0,
            text_mode: false,
            page_images: HashMap::new(),
            loaded_pages: 0,
            total_pages: 0,
            page_texts: Vec::new(),
            page_layouts: Vec::new(),
            page_bounds: std::rc::Rc::new(std::cell::RefCell::new(HashMap::new())),
            viewport_bounds: std::rc::Rc::new(std::cell::Cell::new(Bounds::default())),
            pdf_selection: None,
            pdf_dragging: false,
            selected_blocks: None,
            zoom: 1.0,
            rendered_zoom: 1.0,
            render_gen: 1,
            match_index: 0,
            loading: true,
            loading_more: false,
            error: None,
            pdf_scroll: ScrollHandle::new(),
            office_scroll: ScrollHandle::new(),
        });
        self.state.mark_topic_completed(topic_id);
        self.new_topics.remove(&topic_id);
        self.status = format!("Opening {}…", topic.title);
        self.navigation += 1;
        cx.notify();

        enum PreviewMsg {
            OfficeDone(PathBuf, office::NativeOfficeDoc),
            PdfMeta(PathBuf, PathBuf, usize, Vec<preview::PdfPageLayout>),
            PdfPage(usize, Arc<RenderImage>),
            PdfDone,
            Error(String),
        }

        let client = self.client.clone();
        let generation = self.generation;
        let cache_limit_mb = self.state.preview_cache_limit_mb;
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let res: anyhow::Result<()> = (|| {
                let path = if let Some(p) = existing {
                    p
                } else {
                    let c = client.as_ref().ok_or_else(|| {
                        anyhow::anyhow!("Connect to LearningZone to preview this file.")
                    })?;
                    c.download(&topic)?
                };
                if is_office {
                    let doc = office::parse_office_file(&path, topic_id, &revision, &kind)?;
                    let _ = tx.send_blocking(PreviewMsg::OfficeDone(path, doc));
                    return Ok(());
                }
                let pdf_path = preview::ensure_pdf_path(
                    &path,
                    topic_id,
                    &revision,
                    &kind,
                    cache_limit_mb,
                )?;
                let (total, layouts) = preview::inspect_pdf_layouts(&pdf_path)?;
                if tx
                    .send_blocking(PreviewMsg::PdfMeta(
                        path,
                        pdf_path.clone(),
                        total,
                        layouts,
                    ))
                    .is_err()
                {
                    return Ok(());
                }
                let initial_end = total.min(preview::INITIAL_RENDER_PAGES);
                preview::stream_pdf_pages(&pdf_path, 0, initial_end, 1280.0, |ix, img| {
                    tx.send_blocking(PreviewMsg::PdfPage(ix, img)).is_ok()
                })?;
                let _ = tx.send_blocking(PreviewMsg::PdfDone);
                Ok(())
            })();
            if let Err(err) = res {
                let _ = tx.send_blocking(PreviewMsg::Error(err.to_string()));
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.generation != generation {
                            return false;
                        }
                        let Some(prev) = &mut this.doc_preview else {
                            return false;
                        };
                        if prev.topic.topic_id != topic_id {
                            return false;
                        }
                        match msg {
                            PreviewMsg::OfficeDone(path, doc) => {
                                prev.loading = false;
                                prev.local_path = Some(path);
                                let summary = match &doc {
                                    office::NativeOfficeDoc::Workbook(sh) => {
                                        format!("{} sheets", sh.len())
                                    }
                                };
                                prev.office = Some(doc);
                                prev.error = None;
                                this.cached_topics.insert(topic_id);
                                this.status =
                                    format!("Opened {} ({summary})", prev.topic.title);
                                cx.notify();
                                false
                            }
                            PreviewMsg::PdfMeta(local_path, pdf_path, total, layouts) => {
                                prev.local_path = Some(local_path);
                                prev.pdf_path = Some(pdf_path);
                                prev.total_pages = total;
                                prev.loaded_pages = total.min(preview::INITIAL_RENDER_PAGES);
                                prev.page_texts = layouts
                                    .iter()
                                    .map(preview::PdfPageLayout::plain_text)
                                    .collect();
                                prev.page_layouts = layouts;
                                prev.error = None;
                                this.cached_topics.insert(topic_id);
                                cx.notify();
                                true
                            }
                            PreviewMsg::PdfPage(ix, img) => {
                                let replaced = prev.page_images.insert(ix, img);
                                if ix == 0 {
                                    this.status = format!(
                                        "{} ({} pages)",
                                        prev.topic.title, prev.total_pages
                                    );
                                }
                                if let Some(old) = replaced {
                                    this.drop_gpu_images(vec![old], cx);
                                }
                                cx.notify();
                                true
                            }
                            PreviewMsg::PdfDone => {
                                prev.loading = false;
                                cx.notify();
                                false
                            }
                            PreviewMsg::Error(err) => {
                                prev.loading = false;
                                prev.error = Some(err);
                                this.status = "Preview unavailable".into();
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn selected_preview_text(&self) -> Option<String> {
        let prev = self.doc_preview.as_ref()?;
        if let Some((page_ix, a, b)) = prev.pdf_selection {
            let layout = prev.page_layouts.get(page_ix)?;
            let lo = a.min(b);
            let hi = a.max(b).min(layout.words.len().saturating_sub(1));
            if lo <= hi && !layout.words.is_empty() {
                let text = layout.words[lo..=hi]
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
        if let Some((a, b)) = prev.selected_blocks
            && let Some(office_doc) = &prev.office
        {
            let lo = a.min(b);
            let hi = a.max(b);
            let text = match office_doc {
                office::NativeOfficeDoc::Workbook(sheets) => sheets
                    .get(prev.active_sheet)
                    .and_then(|s| s.rows.get(lo..=hi.min(s.rows.len().saturating_sub(1))))
                    .map(|slice| {
                        slice
                            .iter()
                            .map(|r| r.join("\t"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default(),
            };
            if !text.is_empty() {
                return Some(text);
            }
        }
        None
    }

    pub fn copy_preview_selection(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(text) = self.selected_preview_text() {
            let word_count = text.split_whitespace().count();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.status = format!(
                "Copied {word_count} word{} to clipboard",
                if word_count == 1 { "" } else { "s" }
            );
            cx.notify();
            true
        } else {
            false
        }
    }

    pub(crate) fn maybe_load_more_preview_pages(&mut self, cx: &mut Context<Self>) {
        let should_load = match &self.doc_preview {
            Some(prev)
                if prev.office.is_none()
                    && !prev.text_mode
                    && !prev.loading
                    && !prev.loading_more
                    && prev.loaded_pages < prev.total_pages =>
            {
                let max_y = f32::from(prev.pdf_scroll.max_offset().height);
                let cur_y = (-f32::from(prev.pdf_scroll.offset().y)).max(0.0);
                max_y <= 0.0 || (max_y - cur_y) <= 900.0
            }
            _ => false,
        };
        if should_load {
            self.load_more_preview_pages(false, cx);
        }
    }

    pub fn load_more_preview_pages(&mut self, load_all: bool, cx: &mut Context<Self>) {
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        if prev.loading_more || prev.loaded_pages >= prev.total_pages {
            return;
        }
        let Some(pdf_path) = prev.pdf_path.clone() else {
            return;
        };
        let topic_id = prev.topic.topic_id;
        let from_page = prev.loaded_pages;
        let to_page = if load_all {
            prev.total_pages
        } else {
            (prev.loaded_pages + preview::PAGE_CHUNK_SIZE).min(prev.total_pages)
        };
        let target_w = (820.0 * prev.zoom * 1.35).clamp(1000.0, 2048.0);
        prev.loaded_pages = to_page;
        prev.loading_more = true;
        self.status = format!("Rendering pages {}–{to_page}…", from_page + 1);
        cx.notify();

        let generation = self.generation;
        let (tx, rx) = async_channel::unbounded::<Option<(usize, Arc<RenderImage>)>>();
        std::thread::spawn(move || {
            let _ = preview::stream_pdf_pages(&pdf_path, from_page, to_page, target_w, |ix, img| {
                tx.send_blocking(Some((ix, img))).is_ok()
            });
            let _ = tx.send_blocking(None);
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.generation != generation {
                            return false;
                        }
                        let Some(prev) = &mut this.doc_preview else {
                            return false;
                        };
                        if prev.topic.topic_id != topic_id {
                            return false;
                        }
                        match msg {
                            Some((ix, img)) => {
                                let replaced = prev.page_images.insert(ix, img);
                                if let Some(old) = replaced {
                                    this.drop_gpu_images(vec![old], cx);
                                }
                                cx.notify();
                                true
                            }
                            None => {
                                prev.loading_more = false;
                                this.status = format!(
                                    "Loaded {} of {} pages",
                                    prev.loaded_pages, prev.total_pages
                                );
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    /// Re-renders loaded PDF pages in-memory with MuPDF at the new physical pixel resolution
    /// whenever zoom changes significantly, debounced so wheel zooming doesn't thrash VRAM.
    fn rerender_pdf_for_zoom(&mut self, cx: &mut Context<Self>) {
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        let Some(pdf_path) = prev.pdf_path.clone() else {
            return;
        };
        if prev.loaded_pages == 0 || (prev.zoom - prev.rendered_zoom).abs() < 0.22 {
            return;
        }
        prev.render_gen += 1;
        let render_gen = prev.render_gen;
        let topic_id = prev.topic.topic_id;
        let loaded = prev.loaded_pages;
        let target_zoom = prev.zoom;
        let target_w = (820.0 * target_zoom * 1.35).clamp(1000.0, 2048.0);
        let generation = self.generation;

        let page_w = (820.0 * target_zoom).clamp(480.0, 2050.0);
        let scroll_y = (-f32::from(prev.pdf_scroll.offset().y)).max(0.0);
        let mut acc = 16.0f32;
        let mut center_ix = 0usize;
        for i in 0..loaded {
            let aspect = prev.page_layouts.get(i).map(|l| l.aspect).unwrap_or(1.414);
            acc += page_w * aspect + 20.0;
            if scroll_y < acc {
                center_ix = i;
                break;
            }
        }
        let mut order: Vec<usize> = (0..loaded).collect();
        order.sort_by_key(|&i| i.abs_diff(center_ix));

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            let still_current = this
                .update(cx, |this, _| {
                    if this.generation != generation {
                        return false;
                    }
                    let Some(prev) = &mut this.doc_preview else {
                        return false;
                    };
                    if prev.topic.topic_id != topic_id || prev.render_gen != render_gen {
                        return false;
                    }
                    prev.rendered_zoom = target_zoom;
                    true
                })
                .unwrap_or(false);
            if !still_current {
                return;
            }

            let (tx, rx) = async_channel::unbounded::<(usize, Arc<RenderImage>)>();
            std::thread::spawn(move || {
                let Ok(doc) = mupdf::Document::open(pdf_path.as_path()) else {
                    return;
                };
                for ix in order {
                    if let Ok(img) = preview::render_page_to_gpu_image(&doc, ix, target_w)
                        && tx.send_blocking((ix, img)).is_err()
                    {
                        break;
                    }
                }
            });
            while let Ok((ix, img)) = rx.recv().await {
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.generation != generation {
                            return false;
                        }
                        let Some(prev) = &mut this.doc_preview else {
                            return false;
                        };
                        if prev.topic.topic_id != topic_id || prev.render_gen != render_gen {
                            return false;
                        }
                        let replaced = prev.page_images.insert(ix, img);
                        if let Some(old) = replaced {
                            this.drop_gpu_images(vec![old], cx);
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn adjust_preview_zoom(
        &mut self,
        delta: f32,
        cursor_window_pos: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        self.scroll_motion.remove(&scroll::Area::Preview);
        if let Some(prev) = &mut self.doc_preview {
            let old_zoom = prev.zoom;
            let new_zoom = if delta == 0.0 {
                1.0
            } else {
                (old_zoom + delta).clamp(0.5, 2.5)
            };
            if (new_zoom - old_zoom).abs() < 1e-4 {
                return;
            }
            let vp = prev.viewport_bounds.get();
            let vp_w: f32 = vp.size.width.into();
            let vp_h: f32 = vp.size.height.into();
            if vp_w > 1.0 && vp_h > 1.0 && prev.office.is_none() && !prev.text_mode {
                let (ax, ay) = if let Some(pos) = cursor_window_pos {
                    let x: f32 = (pos.x - vp.origin.x).into();
                    let y: f32 = (pos.y - vp.origin.y).into();
                    (x.clamp(0.0, vp_w), y.clamp(0.0, vp_h))
                } else {
                    (vp_w * 0.5, vp_h * 0.5)
                };
                let cur_offset = prev.pdf_scroll.offset();
                let scroll_x = -f32::from(cur_offset.x);
                let scroll_y = -f32::from(cur_offset.y);
                let old_page_w = (820.0 * old_zoom).clamp(480.0, 2050.0);
                let new_page_w = (820.0 * new_zoom).clamp(480.0, 2050.0);
                let scale_x = new_page_w / old_page_w;
                let old_content_w = (old_page_w + 48.0).max(vp_w);
                let new_content_w = (new_page_w + 48.0).max(vp_w);
                let dx_from_center = (scroll_x + ax) - (old_content_w * 0.5);
                let new_scroll_x = ((new_content_w * 0.5) + dx_from_center * scale_x - ax)
                    .clamp(0.0, (new_content_w - vp_w).max(0.0));

                // Map the exact document Y coordinate under the cursor, keeping fixed
                // top padding (16px) and inter-page gaps (20px) unscaled.
                let doc_y = scroll_y + ay;
                let new_doc_y = if prev.loaded_pages == 0 {
                    doc_y * scale_x
                } else {
                    let mut old_top = 16.0f32;
                    let mut new_top = 16.0f32;
                    let mut mapped = None;
                    for i in 0..prev.loaded_pages {
                        let aspect = prev.page_layouts.get(i).map(|l| l.aspect).unwrap_or(1.414);
                        let old_h = old_page_w * aspect;
                        let new_h = new_page_w * aspect;
                        if doc_y < old_top {
                            mapped = Some(new_top - (old_top - doc_y));
                            break;
                        }
                        if doc_y <= old_top + old_h {
                            let frac = (doc_y - old_top) / old_h.max(1.0);
                            mapped = Some(new_top + frac * new_h);
                            break;
                        }
                        old_top += old_h + 20.0;
                        new_top += new_h + 20.0;
                    }
                    mapped.unwrap_or_else(|| {
                        let old_end = (old_top - 20.0).max(16.0);
                        let new_end = (new_top - 20.0).max(16.0);
                        new_end + (doc_y - old_end)
                    })
                };
                let new_scroll_y = (new_doc_y - ay).max(0.0);
                prev.pdf_scroll
                    .set_offset(point(px(-new_scroll_x), px(-new_scroll_y)));
            }
            prev.zoom = new_zoom;
            self.status = format!("Zoom {}%", (prev.zoom * 100.0).round() as u32);
            self.rerender_pdf_for_zoom(cx);
            cx.notify();
        }
    }

    pub fn preview_matching_pages(&self) -> Vec<usize> {
        let Some(prev) = &self.doc_preview else {
            return Vec::new();
        };
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        prev.page_texts
            .iter()
            .enumerate()
            .filter(|(ix, text)| *ix < prev.loaded_pages && text.to_lowercase().contains(&q))
            .map(|(ix, _)| ix)
            .collect()
    }

    pub fn scroll_pdf_to_page(&mut self, page_ix: usize, cx: &mut Context<Self>) {
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        let target = page_ix.min(prev.loaded_pages.saturating_sub(1));
        let page_w = (820.0 * prev.zoom).clamp(480.0, 2050.0);
        let mut y = 16.0f32;
        for i in 0..target {
            let aspect = prev
                .page_layouts
                .get(i)
                .map(|l| l.aspect)
                .unwrap_or(1.414);
            y += page_w * aspect + 20.0;
        }
        let cur_x = prev.pdf_scroll.offset().x;
        prev.pdf_scroll.set_offset(point(cur_x, px(-y)));
        cx.notify();
    }

    pub fn jump_preview_match(&mut self, step: isize, cx: &mut Context<Self>) {
        let matches = self.preview_matching_pages();
        let Some(prev) = &mut self.doc_preview else {
            return;
        };
        if matches.is_empty() {
            self.status = format!("No matches for \"{}\"", self.query.trim());
            cx.notify();
            return;
        }
        let len = matches.len() as isize;
        let next = ((prev.match_index as isize + step).rem_euclid(len)) as usize;
        prev.match_index = next;
        let page_ix = matches[next];
        self.scroll_pdf_to_page(page_ix, cx);
        self.status = format!(
            "Match {}/{} (page {})",
            next + 1,
            matches.len(),
            page_ix + 1
        );
        cx.notify();
    }

    pub fn close_doc_preview(&mut self, cx: &mut Context<Self>) {
        self.return_from_content_viewer(cx);
    }

    pub fn open_assignment(
        &mut self,
        course_id: u64,
        folder_id: u64,
        topic: Option<Arc<Topic>>,
        cx: &mut Context<Self>,
    ) {
        self.save_reader_scroll();
        self.scroll_motion.clear();
        self.reader = None;
        self.clear_doc_preview(cx);
        self.lightbox_image = None;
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
            comment: String::new(),
            editing_comment: false,
            show_submission_form: false,
            scroll: ScrollHandle::new(),
        });
        self.navigation += 1;
        cx.notify();

        let Some(client) = self.client.clone() else {
            if let Some(a) = &mut self.assignment {
                a.loading = false;
                a.error = Some("Sign in to LearningZone to view assignment details.".into());
            }
            cx.notify();
            return;
        };
        let generation = self.generation;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = client
                .assignment_detail(course_id, folder_id)
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation != generation {
                        return;
                    }
                    if let Some(a) = &mut this.assignment
                        && a.course_id == course_id
                        && a.folder_id == folder_id
                    {
                        a.loading = false;
                        match result {
                            Ok(detail) => {
                                let doc = if !detail.instructions_html.trim().is_empty() {
                                    let base = url::Url::parse(BASE).unwrap();
                                    Some(Arc::new(reader::Document::parse(
                                        &detail.instructions_html,
                                        base,
                                    )))
                                } else {
                                    None
                                };
                                a.instructions_doc = doc;
                                a.detail = Some(detail);
                                a.error = None;
                            }
                            Err(err) => {
                                a.error = Some(err);
                            }
                        }
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn close_assignment(&mut self, cx: &mut Context<Self>) {
        self.assignment = None;
        cx.notify();
    }

    pub fn pick_assignment_files(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Select files to submit".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(a) = &mut this.assignment {
                        for p in paths {
                            if !a.selected_files.contains(&p) {
                                a.selected_files.push(p);
                            }
                        }
                        a.error = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn submit_assignment_work(&mut self, cx: &mut Context<Self>) {
        let Some(a) = &mut self.assignment else {
            return;
        };
        if a.submitting {
            return;
        }
        if a.selected_files.is_empty() {
            a.error = Some("Add at least one file before submitting.".into());
            cx.notify();
            return;
        }
        let Some(client) = self.client.clone() else {
            a.error = Some("Sign in to LearningZone to submit work.".into());
            cx.notify();
            return;
        };
        a.submitting = true;
        a.error = None;
        a.success = None;
        a.editing_comment = false;
        let course_id = a.course_id;
        let folder_id = a.folder_id;
        let comment = a.comment.clone();
        let files = a.selected_files.clone();
        let generation = self.generation;
        cx.notify();

        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let res = (|| -> anyhow::Result<AssignmentDetail> {
                client.submit_assignment(course_id, folder_id, &comment, &files)?;
                client.assignment_detail(course_id, folder_id)
            })()
            .map_err(|e| e.to_string());
            let _ = tx.send_blocking(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation != generation {
                        return;
                    }
                    if let Some(a) = &mut this.assignment
                        && a.course_id == course_id
                        && a.folder_id == folder_id
                    {
                        a.submitting = false;
                        match result {
                            Ok(detail) => {
                                a.detail = Some(detail);
                                a.selected_files.clear();
                                a.comment.clear();
                                a.error = None;
                                a.success = Some("Submitted to LearningZone successfully.".into());
                            }
                            Err(err) => {
                                a.error = Some(err);
                            }
                        }
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn resource(&mut self, topic: Arc<Topic>, open: bool, cx: &mut Context<Self>) {
        if topic.is_locked || self.downloading.contains(&topic.topic_id) {
            return;
        }
        if open
            && let Some(folder_id) = topic.dropbox_folder_id()
            && let Some(course) = &self.course
        {
            self.open_assignment(course.id, folder_id, Some(topic), cx);
            return;
        }
        if !topic.file() {
            self.open_url(&topic.url, cx);
            return;
        }
        if open && matches!(topic.kind().as_str(), "HTML" | "HTM") {
            self.clear_doc_preview(cx);
            self.assignment = None;
            self.read_page(topic, cx);
            return;
        }
        if open && preview::is_previewable(&topic.kind()) {
            self.assignment = None;
            self.open_doc_preview(topic, cx);
            return;
        }
        let course_title = self
            .course
            .as_ref()
            .map(|c| c.title().to_owned())
            .unwrap_or_else(|| "LearningZone".into());
        let module_title = self.folder_for_topic(topic.topic_id);
        if let Some(course) = &self.course {
            self.state.record_recent(cache::RecentTopic {
                course_id: course.id,
                course_title: course.title().to_owned(),
                topic_id: topic.topic_id,
                title: topic.title.clone(),
                kind: topic.kind(),
            });
        }
        let revision = cache::topic_revision(&topic);
        let existing = self
            .downloads
            .get_existing(topic.topic_id, &revision)
            .or_else(|| cache::cached_resource_path_with_manifest(&topic, &self.downloads));
        // If we already have an up-to-date local copy and user clicked Open, open it instantly!
        if open
            && !revision.is_empty()
            && let Some(path) = &existing
        {
            if platform::open_target(path).is_err() {
                self.error = Some(format!(
                    "Saved at {}, but could not open the file.",
                    path.display()
                ));
            } else {
                self.status = format!("Opened {}", path.display());
            }
            cx.notify();
            return;
        }
        let client = self.client.clone();
        if client.is_none() {
            if let Some(path) = existing {
                if open {
                    let _ = platform::open_target(&path);
                }
                self.status = format!("Opened from offline cache: {}", path.display());
            } else {
                self.error = Some("Offline: this file has not been downloaded yet.".into());
            }
            cx.notify();
            return;
        }
        let client = client.unwrap();
        let topic_id = topic.topic_id;
        let Some(target) = cache::library_target_path(
            &cache::downloads_dir(),
            &course_title,
            &module_title,
            &topic,
            &self.downloads,
        ) else {
            return;
        };
        self.downloading.insert(topic_id);
        self.error = None;
        self.status = format!("Downloading {}…", topic.title);
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let result = client
                .download_to(&topic, &target, 0o644)
                .and_then(|()| {
                    if open {
                        platform::open_target(&target).map_err(|_| {
                            anyhow::anyhow!(
                                "Downloaded to {}, but could not open the file.",
                                target.display()
                            )
                        })?;
                    }
                    Ok(target)
                })
                .map_err(|e| e.to_string());
            let _ = tx.send_blocking(result);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.downloading.remove(&topic_id);
                    match result {
                        Ok(path) => {
                            this.downloads
                                .record(topic_id, path.clone(), revision.clone());
                            this.mark_topic_cached(topic_id);
                            this.status = format!("Saved to {}", path.display());
                        }
                        Err(error) => {
                            this.error = Some(error);
                            this.status = "Download failed".into();
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn download_visible_resources(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let course_title = self
            .course
            .as_ref()
            .map(|c| c.title().to_owned())
            .unwrap_or_else(|| "LearningZone".into());
        let base_dir = cache::downloads_dir();
        let mut jobs: Vec<(Arc<Topic>, PathBuf, String)> = Vec::new();
        for row in &self.rows {
            if row.topic.is_locked || !row.topic.file() {
                continue;
            }
            let rev = cache::topic_revision(&row.topic);
            if let Some(target) = cache::library_target_path(
                &base_dir,
                &course_title,
                row.folder.as_ref(),
                &row.topic,
                &self.downloads,
            ) {
                jobs.push((Arc::clone(&row.topic), target, rev));
            }
        }
        if jobs.is_empty() {
            return;
        }
        let total = jobs.len();
        for (t, _, _) in &jobs {
            self.downloading.insert(t.topic_id);
        }
        self.status = format!("Downloading 0 / {total}…");
        let (tx, rx) = async_channel::unbounded::<(u64, String, Result<PathBuf, String>)>();
        std::thread::spawn(move || {
            let (job_tx, job_rx) = async_channel::unbounded::<(Arc<Topic>, PathBuf, String)>();
            for job in jobs {
                let _ = job_tx.send_blocking(job);
            }
            drop(job_tx);
            let mut handles = Vec::with_capacity(3);
            for _ in 0..3 {
                let job_rx = job_rx.clone();
                let client = client.clone();
                let tx = tx.clone();
                handles.push(std::thread::spawn(move || {
                    while let Ok((topic, target, rev)) = job_rx.recv_blocking() {
                        let id = topic.topic_id;
                        let res = client
                            .download_to(&topic, &target, 0o644)
                            .map(|()| target)
                            .map_err(|e| e.to_string());
                        if tx.send_blocking((id, rev, res)).is_err() {
                            break;
                        }
                    }
                }));
            }
            for h in handles {
                let _ = h.join();
            }
        });
        cx.spawn(async move |this, cx| {
            let mut done = 0usize;
            let mut failed = 0usize;
            while let Ok((id, rev, res)) = rx.recv().await {
                done += 1;
                if res.is_err() {
                    failed += 1;
                }
                if this
                    .update(cx, |this, cx| {
                        this.downloading.remove(&id);
                        if let Ok(path) = res {
                            this.downloads.record(id, path, rev);
                            this.mark_topic_cached(id);
                        }
                        if done >= total {
                            this.status = if failed == 0 {
                                format!("Saved all {total} files to Downloads/LearningZone")
                            } else {
                                format!("Saved {} / {total} ({failed} failed)", total - failed)
                            };
                        } else {
                            this.status = format!("Downloading {done} / {total}…");
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub fn run_palette_action(&mut self, action: PaletteAction, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.palette_query.clear();
        self.palette_selected = 0;
        match action {
            PaletteAction::View(view) => self.set_view(view, cx),
            PaletteAction::Course(id) => {
                if let Some(course) = self.courses.iter().find(|c| c.id == id).cloned() {
                    self.open_course(course, cx);
                }
            }
            PaletteAction::Topic(course_id, topic_id) => {
                self.jump_to_topic(course_id, topic_id, cx);
            }
            PaletteAction::Refresh => self.refresh(cx),
            PaletteAction::BrowserLogin => {
                self.cookie_modal = true;
                self.start_browser_login(false, cx);
            }
            PaletteAction::CookieModal => {
                self.cookie_modal = true;
                self.cookie_modal_error = None;
                cx.notify();
            }
            PaletteAction::ToggleProseFont => self.toggle_prose_font(cx),
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke.key;
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;
        let alt = event.keystroke.modifiers.alt;

        // Global overlays take priority.
        if self.lightbox_image.is_some() {
            if key == "escape" || key == "space" {
                self.lightbox_image = None;
                cx.notify();
            }
            return;
        }
        if self.settings_modal {
            if key == "escape" {
                self.settings_modal = false;
                cx.notify();
            }
            return;
        }
        if self.help {
            if key == "escape" || key == "?" {
                self.help = false;
                cx.notify();
            }
            return;
        }
        if ctrl && key == "," {
            self.open_settings(cx);
            return;
        }
        if self.cookie_modal {
            match key.as_str() {
                "escape" => {
                    self.cookie_modal = false;
                    self.cred_field = None;
                    self.cred_password.clear();
                    cx.notify();
                }
                "tab" => {
                    self.cred_field = Some(match self.cred_field {
                        Some(CredField::Username) => CredField::Password,
                        _ => CredField::Username,
                    });
                    cx.notify();
                }
                "enter" if self.cred_field.is_some() => {
                    if self.cred_field == Some(CredField::Username) && self.cred_password.is_empty() {
                        self.cred_field = Some(CredField::Password);
                        cx.notify();
                    } else {
                        self.save_dmu_credentials(cx);
                    }
                }
                "backspace" if self.cred_field.is_some() => {
                    match self.cred_field {
                        Some(CredField::Username) => {
                            self.cred_username.pop();
                        }
                        Some(CredField::Password) => {
                            self.cred_password.pop();
                        }
                        None => {}
                    }
                    cx.notify();
                }
                "u" | "a" if ctrl && self.cred_field.is_some() => {
                    match self.cred_field {
                        Some(CredField::Username) => self.cred_username.clear(),
                        Some(CredField::Password) => self.cred_password.clear(),
                        None => {}
                    }
                    cx.notify();
                }
                "w" if ctrl && self.cred_field.is_some() => {
                    match self.cred_field {
                        Some(CredField::Username) => pop_word(&mut self.cred_username),
                        Some(CredField::Password) => pop_word(&mut self.cred_password),
                        None => {}
                    }
                    cx.notify();
                }
                "v" if ctrl => {
                    if let Some(field) = self.cred_field {
                        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            let clean = text.trim_matches(['\r', '\n']);
                            match field {
                                CredField::Username => self.cred_username.push_str(clean.trim()),
                                CredField::Password => self.cred_password.push_str(clean),
                            }
                            cx.notify();
                        }
                    } else {
                        self.paste_cookie_from_clipboard(cx);
                    }
                }
                _ if !ctrl && !alt && self.cred_field.is_some() => {
                    if let Some(text) = &event.keystroke.key_char {
                        match self.cred_field {
                            Some(CredField::Username) => self.cred_username.push_str(text),
                            Some(CredField::Password) => self.cred_password.push_str(text),
                            None => {}
                        }
                        cx.notify();
                    }
                }
                _ => {}
            }
            return;
        }
        if ctrl && key == "k" {
            self.palette_open = !self.palette_open;
            self.palette_query.clear();
            self.palette_selected = 0;
            self.searching = false;
            cx.notify();
            return;
        }
        if self.palette_open {
            match key.as_str() {
                "escape" => {
                    self.palette_open = false;
                    self.palette_query.clear();
                }
                "down" => {
                    let len = self.palette_results().len();
                    if len > 0 {
                        self.palette_selected = (self.palette_selected + 1) % len;
                        self.palette_scroll
                            .scroll_to_item(self.palette_selected, ScrollStrategy::Center);
                    }
                }
                "up" => {
                    let len = self.palette_results().len();
                    if len > 0 {
                        self.palette_selected = (self.palette_selected + len - 1) % len;
                        self.palette_scroll
                            .scroll_to_item(self.palette_selected, ScrollStrategy::Center);
                    }
                }
                "n" if ctrl => {
                    let len = self.palette_results().len();
                    if len > 0 {
                        self.palette_selected = (self.palette_selected + 1) % len;
                        self.palette_scroll
                            .scroll_to_item(self.palette_selected, ScrollStrategy::Center);
                    }
                }
                "p" if ctrl => {
                    let len = self.palette_results().len();
                    if len > 0 {
                        self.palette_selected = (self.palette_selected + len - 1) % len;
                        self.palette_scroll
                            .scroll_to_item(self.palette_selected, ScrollStrategy::Center);
                    }
                }
                "enter" => {
                    let items = self.palette_results();
                    let ix = self.palette_selected.min(items.len().saturating_sub(1));
                    if let Some(item) = items.get(ix) {
                        self.run_palette_action(item.action.clone(), cx);
                        return;
                    }
                }
                "backspace" => {
                    self.palette_query.pop();
                    self.palette_selected = 0;
                }
                "w" if ctrl => {
                    pop_word(&mut self.palette_query);
                    self.palette_selected = 0;
                }
                "u" | "a" if ctrl => {
                    self.palette_query.clear();
                    self.palette_selected = 0;
                }
                _ if !ctrl && !alt => {
                    if let Some(text) = &event.keystroke.key_char {
                        self.palette_query.push_str(text);
                        self.palette_selected = 0;
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }

        if self.note_editor.is_some() {
            let word_mod = ctrl || alt;
            match key.as_str() {
                "escape" => {
                    self.save_and_close_note_editor(cx);
                    return;
                }
                "s" if ctrl => {
                    self.save_and_close_note_editor(cx);
                    return;
                }
                "enter" if ctrl => {
                    self.save_and_close_note_editor(cx);
                    return;
                }
                "z" if ctrl && shift => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.redo();
                    }
                }
                "z" if ctrl => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.undo();
                    }
                }
                "y" if ctrl => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.redo();
                    }
                }
                "a" if ctrl => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.select_all();
                    }
                }
                "c" if ctrl => {
                    if let Some(text) = self
                        .note_editor
                        .as_ref()
                        .and_then(|ed| ed.selected_text().map(str::to_string))
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                }
                "x" if ctrl => {
                    if let Some(text) = self
                        .note_editor
                        .as_mut()
                        .and_then(|ed| ed.cut_selection())
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                }
                "v" if ctrl => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text())
                        && let Some(ed) = &mut self.note_editor
                    {
                        ed.insert_str(&text);
                    }
                }
                "left" => {
                    if let Some(ed) = &mut self.note_editor {
                        if word_mod {
                            ed.move_word_left(shift);
                        } else {
                            ed.move_left(shift);
                        }
                    }
                }
                "right" => {
                    if let Some(ed) = &mut self.note_editor {
                        if word_mod {
                            ed.move_word_right(shift);
                        } else {
                            ed.move_right(shift);
                        }
                    }
                }
                "up" => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.move_up(shift);
                    }
                }
                "down" => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.move_down(shift);
                    }
                }
                "home" => {
                    if let Some(ed) = &mut self.note_editor {
                        if ctrl {
                            ed.move_doc_start(shift);
                        } else {
                            ed.move_line_start(shift);
                        }
                    }
                }
                "end" => {
                    if let Some(ed) = &mut self.note_editor {
                        if ctrl {
                            ed.move_doc_end(shift);
                        } else {
                            ed.move_line_end(shift);
                        }
                    }
                }
                "backspace" => {
                    if let Some(ed) = &mut self.note_editor {
                        if word_mod {
                            ed.delete_word_backward();
                        } else {
                            ed.backspace();
                        }
                    }
                }
                "delete" => {
                    if let Some(ed) = &mut self.note_editor {
                        if word_mod {
                            ed.delete_word_forward();
                        } else {
                            ed.delete();
                        }
                    }
                }
                "w" if ctrl => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.delete_word_backward();
                    }
                }
                "tab" if !ctrl && !alt => {
                    if let Some(ed) = &mut self.note_editor {
                        if shift {
                            ed.unindent_line();
                        } else {
                            ed.indent_or_insert_tab();
                        }
                    }
                }
                "enter" => {
                    if let Some(ed) = &mut self.note_editor {
                        ed.insert_str("\n");
                    }
                }
                _ if !ctrl && !alt => {
                    if let Some(text) = &event.keystroke.key_char
                        && let Some(ed) = &mut self.note_editor
                    {
                        ed.insert_str(text);
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }

        if ctrl && key == "n" {
            if let Some(course) = &self.course {
                let target = self
                    .reader
                    .as_ref()
                    .filter(|r| !r.is_announcement)
                    .map(|r| (r.topic.topic_id, r.topic.title.clone()))
                    .or_else(|| {
                        self.doc_preview
                            .as_ref()
                            .map(|p| (p.topic.topic_id, p.topic.title.clone()))
                    });
                if let Some((tid, title)) = target {
                    self.open_note_editor(course.id, tid, title, cx);
                    return;
                }
            }
        }

        if ctrl && key == "b" && self.view == View::Course && self.course_tab == CourseTab::Content {
            self.state.sidebar_open = !self.state.sidebar_open;
            self.state.save();
            cx.notify();
            return;
        }
        if ctrl && key == "r" {
            self.refresh(cx);
            return;
        }
        if ctrl && key == "f" {
            self.searching = true;
            cx.notify();
            return;
        }
        if self.doc_preview.is_some() {
            if ctrl && key == "c" {
                if self.copy_preview_selection(cx) {
                    return;
                }
            }
            if ctrl && key == "a" && !self.searching {
                if let Some(prev) = &mut self.doc_preview {
                    if let Some(doc) = &prev.office {
                        let len = match doc {
                            office::NativeOfficeDoc::Workbook(sh) => sh
                                .get(prev.active_sheet)
                                .map(|s| s.rows.len())
                                .unwrap_or(0),
                        };
                        if len > 0 {
                            prev.selected_blocks = Some((0, len - 1));
                            self.status = format!(
                                "Selected all items · Press {}C to copy",
                                platform::MOD_PREFIX
                            );
                            cx.notify();
                            return;
                        }
                    }
                }
            }
            if !self.searching && shift && !ctrl && !alt && key == "k" {
                self.adjust_preview_zoom(0.15, None, cx);
                return;
            }
            if !self.searching && shift && !ctrl && !alt && key == "j" {
                self.adjust_preview_zoom(-0.15, None, cx);
                return;
            }
            if ctrl && (key == "=" || key == "+") {
                self.adjust_preview_zoom(0.15, None, cx);
                return;
            }
            if ctrl && key == "-" {
                self.adjust_preview_zoom(-0.15, None, cx);
                return;
            }
            if ctrl && key == "0" {
                self.adjust_preview_zoom(0.0, None, cx);
                return;
            }
        }
        if self.reader.is_some() {
            if !self.searching && shift && !ctrl && !alt && key == "k" {
                self.adjust_reader_zoom(1.0, cx);
                return;
            }
            if !self.searching && shift && !ctrl && !alt && key == "j" {
                self.adjust_reader_zoom(-1.0, cx);
                return;
            }
            if ctrl && (key == "=" || key == "+") {
                self.adjust_reader_zoom(1.0, cx);
                return;
            }
            if ctrl && key == "-" {
                self.adjust_reader_zoom(-1.0, cx);
                return;
            }
            if ctrl && key == "0" {
                self.adjust_reader_zoom(0.0, cx);
                return;
            }
            if alt && key == "left" {
                self.reader_back(cx);
                return;
            }
            if alt && key == "right" {
                self.reader_forward(cx);
                return;
            }
        }

        if self
            .assignment
            .as_ref()
            .is_some_and(|a| a.editing_comment)
        {
            if let Some(a) = &mut self.assignment {
                match key.as_str() {
                    "escape" => a.editing_comment = false,
                    "backspace" => {
                        a.comment.pop();
                    }
                    "enter" => a.comment.push('\n'),
                    "u" | "a" if ctrl => a.comment.clear(),
                    "w" if ctrl => pop_word(&mut a.comment),
                    "v" if ctrl => {
                        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            a.comment.push_str(&text);
                        }
                    }
                    _ if !ctrl && !alt => {
                        if let Some(text) = &event.keystroke.key_char {
                            a.comment.push_str(text);
                        }
                    }
                    _ => {}
                }
            }
            cx.notify();
            return;
        }

        if !self.searching && !ctrl && !alt && !shift && key == "h"
            && (self.doc_preview.is_some() || self.reader.is_some() || self.assignment.is_some())
        {
            self.return_from_content_viewer(cx);
            return;
        }

        if !self.searching && !ctrl && !alt && shift && self.doc_preview.is_some() {
            match key.as_str() {
                "j" => {
                    self.adjust_preview_zoom(-0.15, None, cx);
                    return;
                }
                "k" => {
                    self.adjust_preview_zoom(0.15, None, cx);
                    return;
                }
                _ => {}
            }
        }

        if !self.searching && !ctrl && !alt
            && self.view == View::Course && self.course_tab == CourseTab::Content
            && self.reader.is_none() && self.doc_preview.is_none() && self.assignment.is_none()
            && self.state.content_view_mode == cache::ContentViewMode::Tree
        {
            if shift && key == "j" {
                self.adjust_content_preview_zoom(-0.15, cx);
                return;
            }
            if shift && key == "k" {
                self.adjust_content_preview_zoom(0.15, cx);
                return;
            }
            if !shift && key == "0" && (self.content_preview_zoom - 1.0).abs() > 1e-3 {
                self.adjust_content_preview_zoom(0.0, cx);
                return;
            }
        }

        if !self.searching && !ctrl && !alt && !shift
            && self.view == View::Course && self.course_tab == CourseTab::Content
            && self.reader.is_none() && self.doc_preview.is_none() && self.assignment.is_none()
            && self.state.content_view_mode != cache::ContentViewMode::Overview
            && self.content_browser_key(&key, cx)
        {
            return;
        }

        let match_step = if key == "enter" && self.searching {
            if shift { -1 } else { 1 }
        } else {
            0
        };

        if self.searching {
            match key.as_str() {
                "escape" => {
                    self.searching = false;
                    self.query.clear();
                }
                "enter" | "tab" => self.searching = false,
                "backspace" => {
                    self.query.pop();
                }
                "w" if ctrl => pop_word(&mut self.query),
                "v" if ctrl => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        self.query.push_str(&text.replace(['\n', '\r'], " "));
                    }
                }
                "u" | "a" if ctrl => self.query.clear(),
                _ if !ctrl && !alt => {
                    if let Some(text) = &event.keystroke.key_char {
                        self.query.push_str(text);
                    }
                }
                _ => {}
            }
            if self.view == View::Course && self.course_tab == CourseTab::Content
                && self.state.content_view_mode != cache::ContentViewMode::Overview
                && self.reader.is_none() && self.doc_preview.is_none() && self.assignment.is_none()
            {
                self.content_choose(0, cx);
            }
        } else {
            match key.as_str() {
                "/" => self.searching = true,
                "escape" if self.assignment.is_some() => {
                    self.close_assignment(cx);
                    return;
                }
                "escape" if self.doc_preview.is_some() => {
                    self.close_doc_preview(cx);
                    return;
                }
                "escape" if self.reader.is_some() => {
                    self.close_reader(cx);
                    return;
                }
                "escape" if !self.query.is_empty() => {
                    self.query.clear();
                }
                "escape" | "h" => self.home(cx),
                "d" if self.view != View::Course => self.set_view(View::Deadlines, cx),
                "a" if self.view != View::Course => self.set_view(View::Announcements, cx),
                "g" if self.view != View::Course => self.set_view(View::Grades, cx),
                "n" if self.reader.is_some() && !self.query.is_empty() => {
                    self.find_in_page(if shift { -1 } else { 1 }, cx);
                    return;
                }
                "n" if self.doc_preview.is_some() && !self.query.is_empty() => {
                    self.jump_preview_match(if shift { -1 } else { 1 }, cx);
                    return;
                }
                "[" if self.reader.is_some() || self.doc_preview.is_some() => {
                    self.step_lesson(-1, cx);
                    return;
                }
                "]" if self.reader.is_some() || self.doc_preview.is_some() => {
                    self.step_lesson(1, cx);
                    return;
                }
                "1" if self.view == View::Course && self.reader.is_none() => {
                    self.set_course_tab(CourseTab::Content, cx);
                    return;
                }
                "2" if self.view == View::Course && self.reader.is_none() => {
                    self.set_course_tab(CourseTab::Activity, cx);
                    return;
                }
                "3" if self.view == View::Course && self.reader.is_none() => {
                    self.set_course_tab(CourseTab::Files, cx);
                    return;
                }
                "4" if self.view == View::Course && self.reader.is_none() => {
                    self.set_course_tab(CourseTab::Grades, cx);
                    return;
                }
                "j" | "down" if self.reader.is_none() => {
                    let count = self.navigable_len();
                    if count > 0 {
                        if self.keyboard_nav {
                            self.selected_index = (self.selected_index + 1).min(count - 1);
                        } else {
                            self.keyboard_nav = true;
                            self.selected_index = 0;
                        }
                        if self.view == View::Course && self.course_tab == CourseTab::Files {
                            self.resource_scroll
                                .scroll_to_item(self.selected_index, ScrollStrategy::Center);
                        }
                    }
                }
                "k" | "up" if self.reader.is_none() => {
                    self.keyboard_nav = true;
                    if self.selected_index > 0 {
                        self.selected_index -= 1;
                        if self.view == View::Course && self.course_tab == CourseTab::Files {
                            self.resource_scroll
                                .scroll_to_item(self.selected_index, ScrollStrategy::Center);
                        }
                    }
                }
                "d" if self.view == View::Course
                    && self.course_tab == CourseTab::Files
                    && self.reader.is_none() =>
                {
                    if let Some(row) = self.rows.get(self.selected_index) {
                        let topic = Arc::clone(&row.topic);
                        self.resource(topic, false, cx);
                    }
                    return;
                }
                "p" if self.reader.is_none() => {
                    if self.view == View::Courses {
                        if let Some(course) = self.visible_courses_cache.get(self.selected_index) {
                            let id = course.id;
                            self.state.toggle_pin_course(id);
                            self.rebuild_visible_courses();
                        }
                    } else if self.view == View::Course
                        && self.course_tab == CourseTab::Files
                        && let Some(course) = &self.course
                        && let Some(row) = self.rows.get(self.selected_index)
                    {
                        self.state.toggle_pin_topic(course.id, row.topic.topic_id);
                        self.rebuild_rows();
                    }
                }
                "enter" if self.view == View::Courses => {
                    let ix = self
                        .selected_index
                        .min(self.visible_courses_cache.len().saturating_sub(1));
                    if let Some(course) = self.visible_courses_cache.get(ix).cloned() {
                        self.open_course(course, cx);
                        return;
                    }
                }
                "enter"
                    if self.view == View::Course
                        && self.course_tab == CourseTab::Files
                        && self.reader.is_none() =>
                {
                    if let Some(row) = self.rows.get(self.selected_index) {
                        let topic = Arc::clone(&row.topic);
                        self.resource(topic, true, cx);
                        return;
                    }
                }
                "q" if !ctrl => cx.quit(),
                "?" => self.help = !self.help,
                _ => {}
            }
        }
        if self.doc_preview.is_some() {
            if match_step != 0 && !self.query.trim().is_empty() {
                self.jump_preview_match(match_step as isize, cx);
            }
        } else if self.reader.is_none() {
            if self.view == View::Course {
                self.rebuild_rows();
            } else if self.view == View::Courses {
                self.rebuild_visible_courses();
            }
        } else {
            self.find_in_page(match_step, cx);
        }
        self.focus.focus(window);
        cx.notify();
    }

    fn navigable_len(&self) -> usize {
        match self.view {
            View::Courses => self.visible_courses_cache.len(),
            View::Course if self.course_tab == CourseTab::Files => self.rows.len(),
            _ => 0,
        }
    }
}

fn pop_word(text: &mut String) {
    while text.ends_with(char::is_whitespace) {
        text.pop();
    }
    while text.chars().last().is_some_and(|c| !c.is_whitespace()) {
        text.pop();
    }
}

impl Render for RustZone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let render_started = Instant::now();
        self.viewport_width = f32::from(window.viewport_size().width);
        self.tick_scroll(window);
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .bg(rgb(palette().background))
            .text_color(rgb(palette().foreground))
            .font_family(palette().font.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.resizing_sidebar {
                    let w = f32::from(event.position.x).clamp(180., 520.);
                    if (this.state.sidebar_width - w).abs() >= 1.0 {
                        this.state.sidebar_width = w;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.state.save();
                        cx.notify();
                    }
                }),
            );

        let search_label = if self.query.is_empty() {
            if self.searching {
                "Filter view…".into()
            } else {
                "Filter…".into()
            }
        } else {
            format!("{}{}", self.query, if self.searching { "│" } else { "" })
        };
        let refresh_icon = if self.loading || self.reader.as_ref().is_some_and(|r| r.loading) {
            icon("refresh")
                .size(px(15.))
                .text_color(rgb(palette().accent))
                .with_animation(
                    "refresh-spin",
                    Animation::new(Duration::from_millis(850)).repeat(),
                    |svg, t| svg.with_transformation(Transformation::rotate(percentage(t))),
                )
                .into_any_element()
        } else {
            icon("refresh")
                .size(px(15.))
                .text_color(tint(palette().foreground, 0xc8))
                .into_any_element()
        };
        let nav_link = |id: &'static str, ico: &'static str, label: &'static str, active: bool| {
            motion::control(div()
                .id(id)
                .px_3()
                .py(px(6.))
                .rounded(r_sm())
                .bg(if active {
                    tint(palette().accent, 0x20)
                } else {
                    tint(palette().foreground, 0x00)
                })
                .text_size(fs(12.))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(rgb(if active {
                    palette().accent
                } else {
                    palette().muted
                }))
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s.bg(tint(palette().accent, 0x2a))
                    } else {
                        s.bg(tint(palette().foreground, 0x0d))
                            .text_color(rgb(palette().foreground))
                    }
                })
                .flex()
                .items_center()
                .gap_2()
                .child(icon(ico).size(px(14.)).text_color(rgb(if active {
                    palette().accent
                } else {
                    palette().muted
                })))
                .child(label))
        };
        let course_title = self
            .course
            .as_ref()
            .map(|c| c.title().to_owned())
            .unwrap_or_else(|| "Course".to_owned());
        let header_left: AnyElement = if self.view == View::Course {
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .when(self.course_tab == CourseTab::Content
                    && (self.state.content_view_mode != cache::ContentViewMode::Tree
                        || (self.reader.is_none() && self.doc_preview.is_none() && self.assignment.is_none())), |s| {
                    s.child(
                        icon_control(
                            "toggle-sidebar",
                            if self.state.sidebar_open {
                                if cfg!(target_os = "macos") {
                                    "Hide folders · ⌘B"
                                } else {
                                    "Hide folders · Ctrl+B"
                                }
                            } else if cfg!(target_os = "macos") {
                                "Show folders · ⌘B"
                            } else {
                                "Show folders · Ctrl+B"
                            },
                            icon("sidebar").size(px(15.)).text_color(rgb(
                                if self.state.sidebar_open {
                                    palette().accent
                                } else {
                                    palette().muted
                                },
                            )),
                        )
                        .size(px(32.))
                        .rounded(r_md())
                        .when(self.state.sidebar_open, |s| {
                            s.bg(tint(palette().accent, 0x1a))
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.sidebar_open = !this.state.sidebar_open;
                            this.state.save();
                            cx.notify();
                        })),
                    )
                })
                .child(
                    ui::icon_button("course-home", "grid", "Courses · H")
                        .size(px(32.))
                        .on_click(cx.listener(|this, _, _, cx| this.home(cx))),
                )
                .child(ui::v_divider(18.).mx_1())
                .child(
                    div()
                        .text_size(fs(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette().foreground))
                        .truncate()
                        .child(course_title),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .id("brand-home")
                        .mr_1()
                        .size(px(32.))
                        .rounded(r_sm())
                        .bg(tint(palette().accent, 0x1e))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(tint(palette().accent, 0x2a)))
                        .child(icon("cap").size(px(17.)).text_color(rgb(palette().accent)))
                        .on_click(cx.listener(|this, _, _, cx| this.home(cx))),
                )
                .child(ui::v_divider(18.).mx_1())
                .child(
                    nav_link("nav-courses", "grid", "Courses", self.view == View::Courses)
                        .on_click(cx.listener(|this, _, _, cx| this.home(cx))),
                )
                .child(
                    nav_link(
                        "nav-deadlines",
                        "calendar",
                        "Deadlines",
                        self.view == View::Deadlines,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.set_view(View::Deadlines, cx))),
                )
                .child(
                    nav_link(
                        "nav-announcements",
                        "bell",
                        if self.new_announcements.is_empty() {
                            "Announcements"
                        } else {
                            "Announcements •"
                        },
                        self.view == View::Announcements,
                    )
                    .on_click(
                        cx.listener(|this, _, _, cx| this.set_view(View::Announcements, cx)),
                    ),
                )
                .child(
                    nav_link("nav-grades", "award", "Grades", self.view == View::Grades)
                        .on_click(cx.listener(|this, _, _, cx| this.set_view(View::Grades, cx))),
                )
                .into_any_element()
        };
        let active_downloads = self.downloading.len();
        let is_offline = self.client.is_none() && !self.loading;
        let mut main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .overflow_hidden()
            .child(
            div()
                .h(px(52.))
                .flex_shrink_0()
                .px_5()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .bg(rgb(palette().panel))
                .border_b_1()
                .border_color(ui::divider_color())
                .child(header_left)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(active_downloads > 0, |s| {
                            s.child(
                                div()
                                    .px_2()
                                    .py(px(4.))
                                    .rounded(r_sm())
                                    .bg(tint(palette().accent, 0x1c))
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().accent))
                                    .child(format!("Saving {active_downloads}…")),
                            )
                        })
                        .when(is_offline, |s| {
                            s.child(
                                div()
                                    .id("offline-signin-trigger")
                                    .px_2()
                                    .py(px(4.))
                                    .rounded(r_sm())
                                    .bg(tint(palette().red, 0x1a))
                                    .text_size(fs(11.))
                                    .text_color(rgb(palette().red))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(tint(palette().red, 0x28)))
                                    .child("Offline · Sign in")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cookie_modal = true;
                                        this.cookie_modal_error = None;
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            div()
                                .id("search")
                                .w(px(200.))
                                .h(px(32.))
                                .px_3()
                                .rounded(r_md())
                                .border_1()
                                .border_color(if self.searching {
                                    tint(palette().accent, 0xcc)
                                } else {
                                    tint(palette().foreground, 0x12)
                                })
                                .bg(rgb(palette().raised))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .text_size(fs(12.))
                                .text_color(rgb(if self.query.is_empty() {
                                    palette().muted
                                } else {
                                    palette().foreground
                                }))
                                .cursor_text()
                                .child(
                                    icon("search")
                                        .size(px(13.))
                                        .text_color(rgb(if self.searching {
                                            palette().accent
                                        } else {
                                            palette().muted
                                        })),
                                )
                                .child(div().flex_1().min_w_0().truncate().child(search_label))
                                .when(self.query.is_empty() && !self.searching, |s| {
                                    s.child(
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .rounded(r_sm())
                                            .bg(tint(palette().foreground, 0x10))
                                            .text_size(fs(10.))
                                            .text_color(rgb(palette().muted))
                                            .child("/"),
                                    )
                                })
                                .when(!self.query.is_empty(), |s| {
                                    s.child(
                                        div()
                                            .id("clear-search")
                                            .size(px(18.))
                                            .rounded(r_sm())
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .hover(|s| s.bg(tint(palette().foreground, 0x18)))
                                            .cursor_pointer()
                                            .child(
                                                icon("close")
                                                    .size(px(12.))
                                                    .text_color(rgb(palette().muted)),
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.query.clear();
                                                this.searching = false;
                                                if this.view == View::Course {
                                                    this.rebuild_rows();
                                                } else if this.view == View::Courses {
                                                    this.rebuild_visible_courses();
                                                }
                                                cx.notify();
                                            })),
                                    )
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.searching = true;
                                    this.focus.focus(window);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("palette-trigger")
                                .h(px(32.))
                                .px(px(10.))
                                .rounded(r_md())
                                .bg(tint(palette().foreground, 0x0e))
                                .border_1()
                                .border_color(tint(palette().foreground, 0x16))
                                .flex()
                                .items_center()
                                .font_family(palette().font.clone())
                                .text_size(fs(11.))
                                .text_color(tint(palette().foreground, 0xc8))
                                .cursor_pointer()
                                .hover(|s| {
                                    s.bg(tint(palette().accent, 0x22))
                                        .border_color(tint(palette().accent, 0x55))
                                        .text_color(rgb(palette().accent))
                                })
                                .tooltip(|_, cx| {
                                    cx.new(|_| {
                                        ui::Hint(
                                            format!("Quick Jump · {}K", platform::MOD_PREFIX)
                                                .into(),
                                        )
                                    })
                                    .into()
                                })
                                .gap_2().child(icon("search").size(px(13.)))
                                .child(format!("{}K", platform::MOD_PREFIX))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.palette_open = true;
                                    this.palette_query.clear();
                                    this.palette_selected = 0;
                                    cx.notify();
                                })),
                        )
                        .child(ui::v_divider(18.).mx_1())
                        .child(
                            icon_control(
                                "downloads",
                                "Downloads (~/Downloads/LearningZone)",
                                icon("folder")
                                    .size(px(15.))
                                    .text_color(tint(palette().foreground, 0xc8)),
                            )
                            .size(px(32.))
                            .rounded(r_md())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let path = cache::downloads_dir();
                                let result = std::fs::create_dir_all(&path)
                                    .and_then(|_| platform::open_target(&path));
                                if let Err(error) = result {
                                    this.error = Some(format!("Could not open downloads: {error}"));
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            icon_control(
                                "settings-btn",
                                if cfg!(target_os = "macos") {
                                    "Settings · ⌘,"
                                } else {
                                    "Settings · Ctrl+,"
                                },
                                icon("settings").size(px(15.)).text_color(
                                    if self.settings_modal {
                                        rgb(palette().accent).into()
                                    } else {
                                        tint(palette().foreground, 0xc8)
                                    },
                                ),
                            )
                            .size(px(32.))
                            .rounded(r_md())
                            .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
                        )
                        .child(
                            icon_control(
                                "cookie-settings",
                                "DMU Sign-in & Auto Sign-In",
                                icon("key").size(px(15.)).text_color(if self.cookie_modal {
                                    rgb(palette().accent).into()
                                } else {
                                    tint(palette().foreground, 0xc8)
                                }),
                            )
                            .size(px(32.))
                            .rounded(r_md())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cookie_modal = true;
                                this.cookie_modal_error = None;
                                cx.notify();
                            })),
                        )
                        .child(
                            icon_control(
                                "refresh",
                                if cfg!(target_os = "macos") {
                                    "Refresh · ⌘R"
                                } else {
                                    "Refresh · Ctrl+R"
                                },
                                refresh_icon,
                            )
                                .size(px(32.))
                                .rounded(r_md())
                                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                        )
                        .child(
                            icon_control(
                                "help",
                                "Keyboard shortcuts · ?",
                                icon("help").size(px(15.)).text_color(if self.help {
                                    rgb(palette().accent).into()
                                } else {
                                    tint(palette().foreground, 0xc8)
                                }),
                            )
                            .size(px(32.))
                            .rounded(r_md())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.help = !this.help;
                                cx.notify();
                            })),
                        ),
                ),
        );
        if let Some(error) = &self.error {
            main = main.child(
                div()
                    .mx_6()
                    .mt_4()
                    .px_4()
                    .py_3()
                    .rounded(r_lg())
                    .bg(tint(palette().red, 0x18))
                    .border_1()
                    .border_color(tint(palette().red, 0x44))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(palette().red))
                            .text_size(fs(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(error.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button_icon(
                                    "banner-sso", "key",
                                    if self.auth_in_progress {
                                        "Signing in…"
                                    } else {
                                        "Sign in with DMU"
                                    },
                                )
                                .py(px(6.))
                                .px_3()
                                .rounded(r_pill())
                                .text_size(fs(12.))
                                .bg(rgb(palette().accent))
                                .text_color(rgb(palette().background))
                                .border_color(rgb(palette().accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_browser_login(false, cx);
                                })),
                            )
                            .child(
                                ui::button_icon("banner-cookie", "settings", "Sign-in Settings")
                                    .py(px(6.))
                                    .px_3()
                                    .rounded(r_pill())
                                    .text_size(fs(12.))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cookie_modal = true;
                                        this.cookie_modal_error = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        let content: AnyElement = match self.view {
            View::Courses => self.dashboard(cx),
            View::Deadlines => self.deadlines_view(cx),
            View::Announcements => self.announcements_view(cx),
            View::Grades => self.all_grades_view(cx),
            View::Course if self.course.is_some() => self.course_view(cx),
            View::Course => self.dashboard(cx),
        };
        main = main.child(
            div().flex().flex_col().flex_1().min_h_0().min_w_0().overflow_hidden()
                .child(content)
                .with_animation(("view-enter", self.navigation), motion::entrance(), motion::fade),
        );
        root = root.child(main);

        if self.palette_open {
            root = root.child(deferred(self.palette_modal(cx)).with_priority(10));
        }
        if self.note_editor.is_some() {
            root = root.child(deferred(self.note_modal(cx)).with_priority(10));
        }
        if self.settings_modal {
            root = root.child(deferred(self.settings_modal(cx)).with_priority(10));
        }
        if self.help {
            root = root.child(deferred(self.help_modal(cx)).with_priority(10));
        }
        if self.cookie_modal {
            root = root.child(deferred(self.cookie_modal(cx)).with_priority(10));
        }
        if let Some(lightbox) = self.image_lightbox(cx) {
            root = root.child(deferred(lightbox).with_priority(10));
        }

        if !self.loading
            && self
                .reader
                .as_ref()
                .is_none_or(|r| r.document.is_some() && !r.loading)
            && self.assignment.as_ref().is_none_or(|a| !a.loading)
            && !self.courses.is_empty()
            && let Some(probe) = &mut self.benchmark
            && !probe.reported
        {
            let now = Instant::now();
            let start = *probe.started.get_or_insert(now);
            if probe.scroll_check
                && start.elapsed() >= Duration::from_millis(1100)
                && !probe.scroll_injected
            {
                probe.scroll_injected = true;
                let area = if self.reader.is_some() {
                    scroll::Area::Reader
                } else if self.assignment.is_some() {
                    scroll::Area::Assignment
                } else {
                    scroll::Area::Resources
                };
                self.scroll_motion.entry(area).or_default().push(90.);
                window.request_animation_frame();
            }
            if probe.scroll_injected {
                let offset = if let Some(reader) = &self.reader {
                    -f32::from(reader.list.scroll_px_offset_for_scrollbar().y)
                } else if let Some(assignment) = &self.assignment {
                    -f32::from(assignment.scroll.offset().y)
                } else {
                    -f32::from(self.resource_scroll.0.borrow().base_handle.offset().y)
                };
                if probe
                    .scroll_positions
                    .last()
                    .is_none_or(|last| (last - offset).abs() > 0.01)
                {
                    probe.scroll_positions.push(offset);
                }
            }
            if start.elapsed() >= Duration::from_secs(1) {
                if let Some(last) = probe.last {
                    probe
                        .intervals_ms
                        .push(now.duration_since(last).as_secs_f64() * 1000.);
                }
                probe.last = Some(now);
                probe
                    .render_ms
                    .push(render_started.elapsed().as_secs_f64() * 1000.);
            }
            if start.elapsed() < Duration::from_secs(4) {
                window.request_animation_frame();
            } else {
                probe.reported = true;
                let mut frames = probe.intervals_ms.clone();
                frames.sort_by(f64::total_cmp);
                let mut cpu = probe.render_ms.clone();
                cpu.sort_by(f64::total_cmp);
                let p95 = |values: &[f64]| {
                    values
                        .get(values.len().saturating_sub(1) * 95 / 100)
                        .copied()
                        .unwrap_or(0.)
                };
                let mean = frames.iter().sum::<f64>() / frames.len().max(1) as f64;
                let scroll_distance = probe.scroll_positions.last().copied().unwrap_or(0.)
                    - probe.scroll_positions.first().copied().unwrap_or(0.);
                let scroll = probe.scroll_check.then(|| {
                    serde_json::json!({
                        "distance_px": scroll_distance,
                        "intermediate_positions": probe.scroll_positions.len(),
                        "valid": (scroll_distance - 90.).abs() < 1. && probe.scroll_positions.len() > 5
                    })
                });
                println!(
                    "{}",
                    serde_json::json!({
                        "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
                        "view": if self.reader.is_some() { "reader" } else if self.assignment.is_some() { "assignment" } else if self.course.is_some() { "resources" } else { "courses" },
                        "frames": frames.len(),
                        "mean_frame_ms": mean,
                        "valid": frames.len() >= 30,
                        "redraws_per_second": if frames.len() >= 30 && mean > 0. { Some(1000. / mean) } else { None },
                        "p95_frame_ms": p95(&frames),
                        "p95_build_ui_ms": p95(&cpu),
                        "resource_rows": self.rows.len(),
                        "visible_rows": self.visible_rows,
                        "smooth_scroll": scroll
                    })
                );
                cx.quit();
            }
        }
        startup::first_render();
        image_cache(retain_all("rustzone-images"))
            .size_full()
            .child(root)
    }
}

const GPU_RECOVERY_ENV: &str = "RUSTZONE_GPU_RECOVERY_AT";
const GPU_RECOVERY_COOLDOWN_SECS: u64 = 15;

fn is_gpu_device_lost_message(message: &str) -> bool {
    message.starts_with("GPU has crashed")
}

fn should_auto_recover_gpu(
    now_secs: u64,
    previous_recovery_secs: Option<u64>,
    probe_active: bool,
) -> bool {
    if probe_active {
        return false;
    }
    previous_recovery_secs
        .is_none_or(|prev| now_secs.saturating_sub(prev) >= GPU_RECOVERY_COOLDOWN_SECS)
}

fn configure_gpu_defaults() {
    // GPUI's Blade renderer defaults to 4x MSAA for path rasterization, which allocates a
    // full-window MSAA render target and can trigger Vulkan GPU hangs/VRAM pressure on Linux.
    // Call before spawning any threads so mutating process env is sound.
    #[cfg(target_os = "linux")]
    if std::env::var_os("ZED_PATH_SAMPLE_COUNT").is_none() {
        // SAFETY: Called at the very beginning of `main()` while the process is single-threaded.
        unsafe {
            std::env::set_var("ZED_PATH_SAMPLE_COUNT", "1");
        }
    }
}

fn install_gpu_crash_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("");
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let log_path = cache::state_dir().join("last-crash.log");
        let _ = std::fs::write(
            &log_path,
            format!("panic at {loc}: {message}\n{info}\n"),
        );
        if !is_gpu_device_lost_message(message) {
            default_hook(info);
            return;
        }

        eprintln!(
            "RustZone: Vulkan device lost ({message}). Stopping before GPUI unwind cleanup aborts."
        );

        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let prev_secs = std::env::var(GPU_RECOVERY_ENV)
            .ok()
            .and_then(|v| v.parse::<u64>().ok());
        let probe_active = std::env::var_os("RUSTZONE_FRAME_PROBE").is_some();

        #[cfg(unix)]
        if should_auto_recover_gpu(now_secs, prev_secs, probe_active)
            && let Ok(exe) = std::env::current_exe()
        {
            use std::os::unix::process::CommandExt;
            eprintln!("RustZone: Restarting with a fresh Vulkan context…");
            let err = std::process::Command::new(exe)
                .args(std::env::args_os().skip(1))
                .env(GPU_RECOVERY_ENV, now_secs.to_string())
                .exec();
            eprintln!("RustZone: Auto-restart failed: {err}");
        }

        std::process::exit(1);
    }));
}

fn main() -> anyhow::Result<()> {
    configure_gpu_defaults();
    startup::init();
    let options = match cli::parse_and_maybe_run()? {
        cli::CliAction::Exit => return Ok(()),
        cli::CliAction::RunGui(options) => options,
    };
    install_gpu_crash_hook();
    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            cx.on_action(|_: &QuitApp, cx| {
                auth::cleanup_stale_auth_browsers(&auth::auth_profile_dir());
                cx.quit();
            });
            cx.on_action(|_: &HideApp, cx| cx.hide());
            cx.on_action(|_: &CloseWindow, cx| {
                if let Some(window) = cx.active_window() {
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                }
            });
            #[cfg(target_os = "macos")]
            {
                cx.bind_keys([
                    KeyBinding::new("cmd-q", QuitApp, None),
                    KeyBinding::new("cmd-h", HideApp, None),
                    KeyBinding::new("cmd-w", CloseWindow, None),
                ]);
                cx.set_menus(vec![
                    Menu {
                        name: "RustZone".into(),
                        items: vec![
                            MenuItem::action("Hide RustZone", HideApp),
                            MenuItem::separator(),
                            MenuItem::action("Quit RustZone", QuitApp),
                        ],
                    },
                    Menu {
                        name: "File".into(),
                        items: vec![MenuItem::action("Close Window", CloseWindow)],
                    },
                ]);
            }
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    auth::cleanup_stale_auth_browsers(&auth::auth_profile_dir());
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1280.), px(850.)), cx);
            let result = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    app_id: Some("rustzone".into()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("LearningZone · RustZone".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(1000.), px(600.))),
                    ..Default::default()
                },
                |window, cx| {
                    window.set_window_title("LearningZone");
                    let entity = cx.new(|cx| RustZone::new(options, cx));
                    entity.read(cx).focus.focus(window);
                    entity
                },
            );
            if let Err(error) = result {
                eprintln!("Could not open RustZone: {error}");
                cx.quit();
            }
            cx.activate(true);
        });
    Ok(())
}

#[cfg(test)]
mod gpu_recovery_tests {
    use super::{GPU_RECOVERY_COOLDOWN_SECS, is_gpu_device_lost_message, should_auto_recover_gpu};

    #[test]
    fn matches_blade_gpu_crash_messages() {
        assert!(is_gpu_device_lost_message(
            "GPU has crashed, and no debug information is available."
        ));
        assert!(is_gpu_device_lost_message("GPU has crashed in main"));
        assert!(!is_gpu_device_lost_message("index out of bounds"));
    }

    #[test]
    fn enforces_gpu_recovery_cooldown_and_probe_guard() {
        assert!(should_auto_recover_gpu(1000, None, false));
        assert!(!should_auto_recover_gpu(1000, None, true));
        assert!(!should_auto_recover_gpu(
            1000 + GPU_RECOVERY_COOLDOWN_SECS - 1,
            Some(1000),
            false
        ));
        assert!(should_auto_recover_gpu(
            1000 + GPU_RECOVERY_COOLDOWN_SECS,
            Some(1000),
            false
        ));
    }
}
