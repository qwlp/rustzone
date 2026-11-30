use std::{sync::OnceLock, time::Instant};

use crate::{
    api::{ActivityPost, Deadline, GradeValue, NewsItem, Toc},
    cache,
};

pub struct CachedCourse {
    pub id: u64,
    pub toc: Option<Toc>,
    pub news: Option<Vec<NewsItem>>,
    pub activity: Option<Vec<ActivityPost>>,
    pub grades: Option<Vec<GradeValue>>,
    pub deadlines: Option<Vec<Deadline>>,
}

impl CachedCourse {
    pub fn load(id: u64) -> Self {
        Self {
            id,
            toc: cache::load_toc(id),
            news: cache::load_news(id),
            activity: cache::load_activity_feed(id),
            grades: cache::load_grades(id),
            deadlines: cache::load_deadlines(id),
        }
    }
}

pub enum Loaded {
    Course(CachedCourse),
    Credentials(bool),
}

static STARTED: OnceLock<Instant> = OnceLock::new();

pub fn init() {
    if std::env::var_os("RUSTZONE_STARTUP_TIMING").is_some() {
        let _ = STARTED.set(Instant::now());
    }
}

pub fn record(stage: &str) {
    if let Some(started) = STARTED.get() {
        eprintln!(
            "startup: {stage}: {:.2} ms",
            started.elapsed().as_secs_f64() * 1000.
        );
    }
}

pub fn first_render() {
    static REPORTED: std::sync::Once = std::sync::Once::new();
    REPORTED.call_once(|| record("first UI built"));
}
