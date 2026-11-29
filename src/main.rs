mod api;
mod assets;
mod auth;
mod cache;
mod cli;
mod reader;
mod reader_ui;
mod scroll;
mod theme;
mod ui;
mod views;

use api::{BASE, Client, Course, Deadline, GradeValue, Module, NewsItem, Toc, Topic};
use gpui::{div, prelude::*, px, rgb, *};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use theme::palette;
use ui::{button, icon, icon_button, icon_control};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Courses,
    Deadlines,
    Announcements,
    Course,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseTab {
    Resources,
    Announcements,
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
    Deadlines(u64, Vec<Deadline>),
    Error(String),
}

pub struct RustZone {
    pub scroll_motion: HashMap<scroll::Area, scroll::Motion>,
    pub dashboard_scroll: UniformListScrollHandle,
    pub module_scroll: ScrollHandle,
    pub feed_scroll: ScrollHandle,
    pub visible_courses_cache: Vec<Course>,
    pub reader: Option<reader_ui::Reader>,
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
    pub grades_cache: HashMap<u64, Vec<GradeValue>>,
    pub deadlines_cache: HashMap<u64, Vec<Deadline>>,
    pub rows: Vec<ResourceRow>,
    pub resource_scroll: UniformListScrollHandle,
    pub expanded: HashSet<u64>,
    pub downloading: HashSet<u64>,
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
    pub resource_filter: Option<String>,
    pub available_kinds: Vec<String>,
    pub query: String,
    pub searching: bool,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_selected: usize,
    pub palette_scroll: UniformListScrollHandle,
    pub cookie_modal: bool,
    pub cookie_modal_error: Option<String>,
    pub auth_in_progress: bool,
    silent_reauth_tried: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub status: String,
    pub help: bool,
    pub generation: u64,
    pub focus: FocusHandle,
}

impl RustZone {
    fn new(options: cli::CliOptions, cx: &mut Context<Self>) -> Self {
        // Load theme synchronously once, then only reload when Omarchy's theme file actually changes.
        theme::apply(theme::Theme::load());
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
                    if tx.send_blocking(theme::Theme::load()).is_err() {
                        break;
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(next) = rx.recv().await {
                if this
                    .update(cx, |_, cx| {
                        theme::apply(next);
                        cx.notify();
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
        let mut content_cache = HashMap::new();
        let mut news_cache = HashMap::new();
        let mut grades_cache = HashMap::new();
        let mut deadlines_cache = HashMap::new();
        for c in &cached_courses {
            if let Some(img_path) = cache::cached_course_image(c.id) {
                images.insert(c.id, img_path);
            }
            if let Some(toc) = cache::load_toc(c.id) {
                content_cache.insert(c.id, Arc::new(toc));
            }
            if let Some(news) = cache::load_news(c.id) {
                news_cache.insert(c.id, news);
            }
            if let Some(grades) = cache::load_grades(c.id) {
                grades_cache.insert(c.id, grades);
            }
            if let Some(deadlines) = cache::load_deadlines(c.id) {
                deadlines_cache.insert(c.id, deadlines);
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
            course_tab: CourseTab::Resources,
            toc: None,
            content_cache,
            news_cache,
            grades_cache,
            deadlines_cache,
            rows: vec![],
            resource_scroll: UniformListScrollHandle::new(),
            expanded: HashSet::new(),
            downloading: HashSet::new(),
            selected_index: 0,
            keyboard_nav: false,
            state: cache::AppState::load(),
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
            resource_filter: None,
            available_kinds: Vec::new(),
            query: String::new(),
            searching: false,
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            palette_scroll: UniformListScrollHandle::new(),
            cookie_modal: false,
            cookie_modal_error: None,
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
            generation: 0,
            focus: cx.focus_handle(),
        };
        app.rebuild_visible_courses();
        app.refresh(cx);
        app
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(reader) = &self.reader
            && !reader.is_announcement
        {
            self.initial_page = Some(reader.topic.topic_id);
        }
        self.generation += 1;
        self.page_cache.clear();
        let generation = self.generation;
        self.loading = true;
        self.error = None;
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
                                this.client = Some(client);
                                this.silent_reauth_tried = false;
                                if this.year.is_none() {
                                    this.year = courses.iter().filter_map(Course::year).max();
                                }
                                this.courses = courses;
                                this.rebuild_visible_courses();
                                this.loading = false;
                                this.status = format!("{} courses", this.courses.len());
                                let requested = this.initial_course.take().and_then(|id| {
                                    this.courses.iter().find(|c| c.id == id).cloned()
                                });
                                if let Some(course) = requested.or_else(|| this.course.clone()) {
                                    this.open_course(course, cx);
                                }
                            }
                            Load::Image(id, path) => {
                                this.images.insert(id, path);
                            }
                            Load::Content(id, toc) => {
                                this.content_cache.insert(id, Arc::clone(&toc));
                                if this.course.as_ref().map(|c| c.id) == Some(id) {
                                    this.toc = Some(toc);
                                    this.rebuild_rows();
                                }
                            }
                            Load::News(id, items) => {
                                this.news_cache.insert(id, items);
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
                                if looks_like_auth
                                    && !this.silent_reauth_tried
                                    && !this.auth_in_progress
                                    && auth::has_saved_profile()
                                {
                                    this.silent_reauth_tried = true;
                                    this.error = None;
                                    this.start_browser_login(true, cx);
                                } else if looks_like_auth {
                                    this.error = Some(
                                        "Sign in to DMU LearningZone to sync your courses."
                                            .into(),
                                    );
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
                        Ok(true) => {
                            this.cookie_modal = false;
                            this.cookie_modal_error = None;
                            this.error = None;
                            this.status = "Signed in · Loading courses…".into();
                            this.refresh(cx);
                        }
                        Ok(false) => {
                            if silent {
                                this.error = Some(
                                    "Your DMU session needs sign-in. Click Sign in with DMU."
                                        .into(),
                                );
                                this.status = "Session expired — click Sign in with DMU".into();
                            }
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
        self.lightbox_image = None;
        self.view = view;
        if view != View::Course {
            self.course = None;
            self.toc = None;
            self.rows.clear();
            self.module = None;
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
        self.course_tab = tab;
        self.query.clear();
        self.searching = false;
        self.selected_index = 0;
        if let Some(course) = &self.course {
            let id = course.id;
            match tab {
                CourseTab::Announcements if !self.news_cache.contains_key(&id) => {
                    self.fetch_course_news(id, cx);
                }
                CourseTab::Grades if !self.grades_cache.contains_key(&id) => {
                    self.fetch_course_grades(id, cx);
                }
                _ => {}
            }
        }
        cx.notify();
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
                        this.grades_cache.insert(course_id, items);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn open_course(&mut self, course: Course, cx: &mut Context<Self>) {
        self.save_reader_scroll();
        self.scroll_motion.clear();
        self.reader = None;
        self.reader_history.clear();
        self.reader_forward.clear();
        self.lightbox_image = None;
        let id = course.id;
        self.view = View::Course;
        self.course = Some(course);
        self.course_tab = CourseTab::Resources;
        self.toc = self.content_cache.get(&id).cloned();
        self.module = None;
        self.resource_filter = None;
        self.query.clear();
        self.searching = false;
        self.selected_index = 0;
        self.keyboard_nav = false;
        self.navigation += 1;
        self.expanded.clear();
        if let Some(toc) = &self.toc {
            self.expanded
                .extend(toc.modules.iter().map(|m| m.module_id));
        }
        self.rebuild_rows();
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
                            this.expanded
                                .extend(toc.modules.iter().map(|m| m.module_id));
                            this.content_cache.insert(id, Arc::clone(&toc));
                            this.toc = Some(toc);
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
        if let Some(id) = self.initial_page.take()
            && let Some(topic) = self
                .rows
                .iter()
                .find(|r| r.topic.topic_id == id)
                .map(|r| Arc::clone(&r.topic))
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

        // Collect distinct kinds present in this module before applying the type filter.
        let mut kinds: Vec<String> = Vec::new();
        let mut has_offline = false;
        for row in &all_rows {
            if row.is_cached {
                has_offline = true;
            }
            let k = row.kind.to_string();
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        kinds.sort();
        if has_offline {
            kinds.push("OFFLINE".into());
        }
        self.available_kinds = kinds;

        if let Some(filter) = &self.resource_filter {
            all_rows.retain(|r| {
                if filter == "OFFLINE" {
                    r.is_cached
                } else {
                    r.kind.as_ref() == filter.as_str()
                }
            });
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
        self.course_tab = CourseTab::Resources;
        self.module = id;
        if let Some(id) = id {
            self.expanded.insert(id);
        }
        self.query.clear();
        self.resource_filter = None;
        self.selected_index = 0;
        self.keyboard_nav = false;
        self.navigation += 1;
        self.rebuild_rows();
        cx.notify();
    }

    pub fn open_url(&mut self, url: &str, cx: &mut Context<Self>) {
        match url::Url::parse(BASE).and_then(|base| base.join(url)) {
            Ok(url) if matches!(url.scheme(), "http" | "https" | "mailto") => {
                if std::process::Command::new("xdg-open")
                    .arg(url.as_str())
                    .spawn()
                    .is_err()
                {
                    self.error = Some(
                        "Could not start your browser. Check that xdg-open is installed.".into(),
                    );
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

    pub fn resource(&mut self, topic: Arc<Topic>, open: bool, cx: &mut Context<Self>) {
        if topic.is_locked || self.downloading.contains(&topic.topic_id) {
            return;
        }
        if !topic.file() {
            self.open_url(&topic.url, cx);
            return;
        }
        if open && matches!(topic.kind().as_str(), "HTML" | "HTM") {
            self.read_page(topic, cx);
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
            .or_else(|| cache::cached_resource_path(&topic));
        // If we already have an up-to-date local copy and user clicked Open, open it instantly!
        if open
            && !revision.is_empty()
            && let Some(path) = &existing
        {
            if std::process::Command::new("xdg-open")
                .arg(path)
                .spawn()
                .is_err()
            {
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
                    let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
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
                        std::process::Command::new("xdg-open")
                            .arg(&target)
                            .spawn()
                            .map_err(|_| {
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
        if self.cookie_modal {
            match key.as_str() {
                "escape" => {
                    self.cookie_modal = false;
                    cx.notify();
                }
                "v" if ctrl => self.paste_cookie_from_clipboard(cx),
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

        if ctrl && key == "r" {
            self.refresh(cx);
            return;
        }
        if ctrl && key == "f" {
            self.searching = true;
            cx.notify();
            return;
        }
        if self.reader.is_some() {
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
        } else {
            match key.as_str() {
                "/" => self.searching = true,
                "escape" if self.help => self.help = false,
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
                "n" if self.reader.is_some() && !self.query.is_empty() => {
                    self.find_in_page(if shift { -1 } else { 1 }, cx);
                    return;
                }
                "1" if self.view == View::Course && self.reader.is_none() => {
                    self.set_course_tab(CourseTab::Resources, cx);
                    return;
                }
                "2" if self.view == View::Course && self.reader.is_none() => {
                    self.set_course_tab(CourseTab::Announcements, cx);
                    return;
                }
                "3" if self.view == View::Course && self.reader.is_none() => {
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
                        if self.view == View::Course && self.course_tab == CourseTab::Resources {
                            self.resource_scroll
                                .scroll_to_item(self.selected_index, ScrollStrategy::Center);
                        }
                    }
                }
                "k" | "up" if self.reader.is_none() => {
                    self.keyboard_nav = true;
                    if self.selected_index > 0 {
                        self.selected_index -= 1;
                        if self.view == View::Course && self.course_tab == CourseTab::Resources {
                            self.resource_scroll
                                .scroll_to_item(self.selected_index, ScrollStrategy::Center);
                        }
                    }
                }
                "d" if self.view == View::Course
                    && self.course_tab == CourseTab::Resources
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
                        && self.course_tab == CourseTab::Resources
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
                        && self.course_tab == CourseTab::Resources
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
        if self.reader.is_none() {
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
            View::Course if self.course_tab == CourseTab::Resources => self.rows.len(),
            _ => 0,
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on_courses = matches!(self.view, View::Courses | View::Course);
        let on_deadlines = self.view == View::Deadlines;
        let on_news = self.view == View::Announcements;
        div()
            .w(px(64.))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(palette().sidebar))
            .border_r_1()
            .border_color(rgb(palette().border))
            .flex()
            .flex_col()
            .items_center()
            .py_5()
            .gap_3()
            .child(
                div()
                    .mb_5()
                    .child(icon("cap").size(px(28.)).text_color(rgb(palette().accent))),
            )
            .child(
                icon_button("home", "grid", "Courses · H")
                    .when(on_courses, |s| s.bg(rgb(palette().selection)))
                    .on_click(cx.listener(|this, _, _, cx| this.home(cx))),
            )
            .child(
                icon_button("deadlines", "calendar", "Deadlines & Assessments · D")
                    .when(on_deadlines, |s| s.bg(rgb(palette().selection)))
                    .on_click(cx.listener(|this, _, _, cx| this.set_view(View::Deadlines, cx))),
            )
            .child(
                icon_button("announcements", "bell", "Announcements · A")
                    .when(on_news, |s| s.bg(rgb(palette().selection)))
                    .on_click(cx.listener(|this, _, _, cx| this.set_view(View::Announcements, cx))),
            )
            .child(
                icon_button("command-palette", "search", "Quick Jump · Ctrl+K").on_click(
                    cx.listener(|this, _, _, cx| {
                        this.palette_open = true;
                        this.palette_query.clear();
                        this.palette_selected = 0;
                        cx.notify();
                    }),
                ),
            )
            .child(div().w(px(28.)).h(px(1.)).bg(rgb(palette().border)).my_1())
            .child(
                icon_button("learningzone", "external", "LearningZone online")
                    .on_click(cx.listener(|this, _, _, cx| this.open_url("/d2l/home", cx))),
            )
            .child(
                icon_button("downloads", "folder", "Downloaded resources (~/Downloads/LearningZone)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let path = cache::downloads_dir();
                        let result = std::fs::create_dir_all(&path).and_then(|_| {
                            std::process::Command::new("xdg-open").arg(&path).spawn()?;
                            Ok(())
                        });
                        if let Err(error) = result {
                            this.error = Some(format!("Could not open downloads: {error}"));
                            cx.notify();
                        }
                    })),
            )
            .child(div().flex_1())
            .child(
                icon_button("cookie-settings", "key", "Update session cookie").on_click(
                    cx.listener(|this, _, _, cx| {
                        this.cookie_modal = true;
                        this.cookie_modal_error = None;
                        cx.notify();
                    }),
                ),
            )
            .child(
                icon_button("help", "help", "Keyboard shortcuts · ?").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.help = !this.help;
                        cx.notify();
                    },
                )),
            )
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
            .child(self.sidebar(cx));

        let search_label = if self.query.is_empty() {
            if self.searching {
                "Search…".into()
            } else {
                "Search   /".into()
            }
        } else {
            format!("{}{}", self.query, if self.searching { "│" } else { "" })
        };
        let refresh_icon = if self.loading || self.reader.as_ref().is_some_and(|r| r.loading) {
            icon("refresh")
                .with_animation(
                    "refresh-spin",
                    Animation::new(Duration::from_millis(850)).repeat(),
                    |svg, t| svg.with_transformation(Transformation::rotate(percentage(t))),
                )
                .into_any_element()
        } else {
            icon("refresh").into_any_element()
        };
        let (header_icon, header_title) = match self.view {
            View::Courses => ("grid", "LearningZone"),
            View::Deadlines => ("calendar", "Deadlines & Assessments"),
            View::Announcements => ("bell", "Announcements"),
            View::Course => match self.course_tab {
                CourseTab::Resources => ("layers", "Course Resources"),
                CourseTab::Announcements => ("bell", "Course Announcements"),
                CourseTab::Grades => ("award", "Course Grades"),
            },
        };
        let mut main = div().flex().flex_col().flex_1().min_w_0().h_full().child(
            div()
                .h(px(64.))
                .flex_shrink_0()
                .px_7()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .bg(rgb(palette().panel))
                .border_b_1()
                .border_color(rgb(palette().border))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            icon(header_icon)
                                .size(px(16.))
                                .text_color(rgb(palette().accent)),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(palette().foreground))
                                .child(header_title),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .id("palette-trigger")
                                .px_3()
                                .py(px(6.))
                                .rounded(px(palette().radius.min(6.)))
                                .border_1()
                                .border_color(rgb(palette().border))
                                .bg(rgb(palette().raised))
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(px(11.))
                                .text_color(rgb(palette().muted))
                                .cursor_pointer()
                                .hover(|s| {
                                    s.border_color(rgb(palette().accent))
                                        .text_color(rgb(palette().foreground))
                                })
                                .child(icon("search").size(px(13.)).text_color(rgb(palette().accent)))
                                .child("Quick Jump")
                                .child(
                                    div()
                                        .px(px(5.))
                                        .py(px(1.))
                                        .rounded(px(3.))
                                        .bg(rgb(palette().panel))
                                        .text_size(px(10.))
                                        .child("Ctrl+K"),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.palette_open = true;
                                    this.palette_query.clear();
                                    this.palette_selected = 0;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("search")
                                .w(px(240.))
                                .px_3()
                                .py(px(6.))
                                .rounded(px(palette().radius.min(6.)))
                                .border_1()
                                .border_color(rgb(if self.searching {
                                    palette().accent
                                } else {
                                    palette().border
                                }))
                                .bg(rgb(palette().background))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .text_size(px(12.))
                                .text_color(rgb(if self.query.is_empty() {
                                    palette().muted
                                } else {
                                    palette().foreground
                                }))
                                .cursor_text()
                                .child(icon("search").size(px(13.)).text_color(rgb(palette().muted)))
                                .child(div().flex_1().min_w_0().truncate().child(search_label))
                                .when(!self.query.is_empty(), |s| {
                                    s.child(
                                        div()
                                            .id("clear-search")
                                            .cursor_pointer()
                                            .child(
                                                icon("close")
                                                    .size(px(13.))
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
                            icon_control("refresh", "Refresh · Ctrl+R", refresh_icon)
                                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                        ),
                ),
        );
        if let Some(error) = &self.error {
            main = main.child(
                div()
                    .mx_7()
                    .mt_4()
                    .p_4()
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().raised))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(palette().red))
                            .text_size(px(13.))
                            .child(error.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                button(
                                    "banner-sso",
                                    if self.auth_in_progress {
                                        "Signing in…"
                                    } else {
                                        "Sign in with DMU"
                                    },
                                )
                                .py_1()
                                .px_3()
                                .text_size(px(11.))
                                .bg(rgb(palette().accent))
                                .text_color(rgb(palette().background))
                                .border_color(rgb(palette().accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_browser_login(false, cx);
                                })),
                            )
                            .child(
                                button("banner-cookie", "Paste Cookie")
                                    .py_1()
                                    .px_3()
                                    .text_size(px(11.))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cookie_modal = true;
                                        this.cookie_modal_error = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        if self.help {
            main = main.child(
                div()
                    .mx_7()
                    .mt_4()
                    .p_4()
                    .rounded(px(palette().radius.min(6.)))
                    .bg(rgb(palette().selection))
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .child(
                        "Ctrl+K  Quick Jump     / or Ctrl+F  Search     j/k or ↑/↓  Navigate     Enter  Open     d  Download     p  Pin\n\
                         H  Courses     D  Deadlines     A  Announcements     1/2/3  Course tabs     Ctrl+±/0  Reader zoom     Alt+←/→  Reader history     Ctrl+R  Refresh     Q  Quit",
                    ),
            );
        }
        let content: AnyElement = match self.view {
            View::Courses => self.dashboard(cx),
            View::Deadlines => self.deadlines_view(cx),
            View::Announcements => self.announcements_view(cx),
            View::Course if self.course.is_some() => self.course_view(cx),
            View::Course => self.dashboard(cx),
        };
        let active_downloads = self.downloading.len();
        main = main.child(content).child(
            div()
                .h(px(34.))
                .flex_shrink_0()
                .px_5()
                .flex()
                .items_center()
                .justify_between()
                .border_t_1()
                .border_color(rgb(palette().border))
                .bg(rgb(palette().panel))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(if active_downloads > 0 {
                            palette().accent
                        } else {
                            palette().muted
                        }))
                        .child(self.status.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(7.))
                                .rounded(px(99.))
                                .bg(rgb(if self.client.is_some() {
                                    palette().green
                                } else {
                                    palette().muted
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(if self.client.is_some() {
                                    palette().green
                                } else {
                                    palette().muted
                                }))
                                .child(if self.client.is_some() {
                                    "Online"
                                } else {
                                    "Offline"
                                }),
                        ),
                ),
        );
        root = root.child(main);

        if self.palette_open {
            root = root.child(self.palette_modal(cx));
        }
        if self.cookie_modal {
            root = root.child(self.cookie_modal(cx));
        }
        if let Some(lightbox) = self.image_lightbox(cx) {
            root = root.child(lightbox);
        }

        if !self.loading
            && self
                .reader
                .as_ref()
                .is_none_or(|r| r.document.is_some() && !r.loading)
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
                } else {
                    scroll::Area::Resources
                };
                self.scroll_motion.entry(area).or_default().push(90.);
                window.request_animation_frame();
            }
            if probe.scroll_injected {
                let offset = if let Some(reader) = &self.reader {
                    -f32::from(reader.list.scroll_px_offset_for_scrollbar().y)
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
                        "view": if self.reader.is_some() { "reader" } else if self.course.is_some() { "resources" } else { "courses" },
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
        image_cache(retain_all("rustzone-images"))
            .size_full()
            .child(root)
    }
}

fn main() -> anyhow::Result<()> {
    let options = match cli::parse_and_maybe_run()? {
        cli::CliAction::Exit => return Ok(()),
        cli::CliAction::RunGui(options) => options,
    };
    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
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
