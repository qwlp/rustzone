use crate::api::{Course, Deadline, GradeValue, NewsItem, Toc, Topic, private_dir};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
        })
        .join("rustzone")
}

pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".local")
                .join("state")
        })
        .join("rustzone")
}

/// Default cookie file path under `$XDG_STATE_HOME/rustzone/cookie` (persists across reboots).
pub fn default_cookie_path() -> PathBuf {
    state_dir().join("cookie")
}

pub fn save_cookie_atomic(path: &Path, raw: &str) -> Result<()> {
    let trimmed = raw.trim();
    let cookie = if trimmed
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("cookie:"))
    {
        trimmed[7..].trim()
    } else {
        trimmed
    };
    ensure!(
        !cookie.is_empty() && !cookie.contains(['\n', '\r']) && cookie.contains('='),
        "Cookie must be a single line containing key=value pairs."
    );
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        private_dir(parent)?;
    }
    let temp = path.with_extension("part");
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(cookie.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        private_dir(parent)?;
    }
    let temp = path.with_extension("json.part");
    let data = serde_json::to_vec(value)?;
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(&data)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let data = fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

pub fn load_courses() -> Option<Vec<Course>> {
    read_json(&cache_dir().join("courses.json"))
}

pub fn save_courses(courses: &[Course]) {
    let _ = write_json_atomic(&cache_dir().join("courses.json"), &courses);
}

pub fn load_toc(course_id: u64) -> Option<Toc> {
    read_json(&cache_dir().join("meta").join(format!("toc-{course_id}.json")))
}

pub fn save_toc(course_id: u64, toc: &Toc) {
    let _ = write_json_atomic(
        &cache_dir().join("meta").join(format!("toc-{course_id}.json")),
        toc,
    );
}

pub fn load_news(course_id: u64) -> Option<Vec<NewsItem>> {
    read_json(&cache_dir().join("meta").join(format!("news-{course_id}.json")))
}

pub fn save_news(course_id: u64, news: &[NewsItem]) {
    let _ = write_json_atomic(
        &cache_dir()
            .join("meta")
            .join(format!("news-{course_id}.json")),
        &news,
    );
}

pub fn load_grades(course_id: u64) -> Option<Vec<GradeValue>> {
    read_json(
        &cache_dir()
            .join("meta")
            .join(format!("grades-{course_id}.json")),
    )
}

pub fn save_grades(course_id: u64, grades: &[GradeValue]) {
    let _ = write_json_atomic(
        &cache_dir()
            .join("meta")
            .join(format!("grades-{course_id}.json")),
        &grades,
    );
}

pub fn load_deadlines(course_id: u64) -> Option<Vec<Deadline>> {
    read_json(
        &cache_dir()
            .join("meta")
            .join(format!("deadlines-{course_id}.json")),
    )
}

pub fn save_deadlines(course_id: u64, deadlines: &[Deadline]) {
    let _ = write_json_atomic(
        &cache_dir()
            .join("meta")
            .join(format!("deadlines-{course_id}.json")),
        &deadlines,
    );
}

pub fn cached_course_image(course_id: u64) -> Option<PathBuf> {
    let target = cache_dir().join(format!("course-{course_id}.image"));
    target.is_file().then_some(target)
}

pub fn downloads_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_DOWNLOAD_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir).join("LearningZone");
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Downloads")
        .join("LearningZone")
}

/// Decodes `%XX` sequences and strips unsafe filesystem characters so downloaded
/// course/module folders and filenames look clean in any file manager.
pub fn sanitize_name(raw: &str, fallback: &str, max_len: usize) -> String {
    let decoded = percent_decode(raw).replace("..", " ");
    let mut cleaned = String::with_capacity(decoded.len());
    let mut last_space = false;
    for ch in decoded.chars() {
        let safe = match ch {
            '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        };
        if safe.is_whitespace() {
            if !last_space && !cleaned.is_empty() {
                cleaned.push(' ');
            }
            last_space = true;
        } else {
            cleaned.push(safe);
            last_space = false;
        }
    }
    let trimmed = cleaned.trim().trim_matches('.');
    let truncated: String = trimmed.chars().take(max_len).collect();
    let final_str = truncated.trim().trim_matches('.');
    if final_str.is_empty() {
        fallback.to_owned()
    } else {
        final_str.to_owned()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub path: PathBuf,
    #[serde(default)]
    pub revision: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DownloadManifest {
    pub entries: HashMap<u64, DownloadEntry>,
}

impl DownloadManifest {
    pub fn load() -> Self {
        read_json(&state_dir().join("downloads.json")).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = write_json_atomic(&state_dir().join("downloads.json"), self);
    }

    pub fn get_existing(&self, topic_id: u64, revision: &str) -> Option<PathBuf> {
        let entry = self.entries.get(&topic_id)?;
        if !entry.path.is_file() {
            return None;
        }
        if !revision.is_empty() && !entry.revision.is_empty() && entry.revision != revision {
            return None;
        }
        Some(entry.path.clone())
    }

    pub fn record(&mut self, topic_id: u64, path: PathBuf, revision: String) {
        self.entries
            .insert(topic_id, DownloadEntry { path, revision });
        self.save();
    }

    pub fn path_owned_by_other(&self, topic_id: u64, path: &Path) -> bool {
        self.entries
            .iter()
            .any(|(&id, entry)| id != topic_id && entry.path == path)
    }
}

pub fn topic_revision(topic: &Topic) -> String {
    topic
        .last_modified_date
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// Computes the clean user-facing path:
/// `~/Downloads/LearningZone/<Course>/<Module>/<filename>`.
pub fn library_target_path(
    base_dir: &Path,
    course_title: &str,
    module_title: &str,
    topic: &Topic,
    manifest: &DownloadManifest,
) -> Option<PathBuf> {
    if !topic.file() {
        return None;
    }
    let url = url::Url::parse(crate::api::BASE)
        .ok()?
        .join(&topic.url)
        .ok()?;
    let raw_name = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or("resource");
    let course_dir = sanitize_name(course_title, "Course", 80);
    let module_dir = sanitize_name(module_title, "Resources", 80);
    let file_name = sanitize_name(raw_name, "resource", 140);
    let dir = base_dir.join(course_dir).join(module_dir);
    let candidate = dir.join(&file_name);
    if manifest.path_owned_by_other(topic.topic_id, &candidate) {
        let stem = Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("resource");
        let ext = Path::new(&file_name).extension().and_then(|s| s.to_str());
        let unique = match ext {
            Some(ext) => format!("{stem} ({}).{ext}", topic.topic_id),
            None => format!("{stem} ({})", topic.topic_id),
        };
        Some(dir.join(unique))
    } else {
        Some(candidate)
    }
}

/// Computes the internal cache path for a file topic (used by the HTML reader & checks).
pub fn resource_target_path(cache_root: &Path, topic: &Topic) -> Option<PathBuf> {
    if !topic.file() {
        return None;
    }
    let url = url::Url::parse(crate::api::BASE)
        .ok()?
        .join(&topic.url)
        .ok()?;
    let encoded = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or("resource");
    let name: String = encoded
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(140)
        .collect();
    let revision: String = topic
        .last_modified_date
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    Some(
        cache_root
            .join("resources")
            .join(format!("{}-{revision}-{name}", topic.topic_id)),
    )
}

pub fn cached_resource_path(topic: &Topic) -> Option<PathBuf> {
    let manifest = DownloadManifest::load();
    let rev = topic_revision(topic);
    if let Some(path) = manifest.get_existing(topic.topic_id, &rev) {
        return Some(path);
    }
    let path = resource_target_path(&cache_dir(), topic)?;
    path.is_file().then_some(path)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentTopic {
    pub course_id: u64,
    pub course_title: String,
    pub topic_id: u64,
    pub title: String,
    pub kind: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CourseViewMode {
    #[default]
    Grid,
    List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CourseSort {
    #[default]
    Year,
    Name,
    Resources,
}

impl CourseSort {
    pub fn next(self) -> Self {
        match self {
            Self::Year => Self::Name,
            Self::Name => Self::Resources,
            Self::Resources => Self::Year,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Year => "Newest",
            Self::Name => "Name A–Z",
            Self::Resources => "Most items",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceViewMode {
    #[default]
    List,
    Compact,
    Grid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceSort {
    #[default]
    CourseOrder,
    Name,
    Type,
    Modified,
}

impl ResourceSort {
    pub fn next(self) -> Self {
        match self {
            Self::CourseOrder => Self::Name,
            Self::Name => Self::Type,
            Self::Type => Self::Modified,
            Self::Modified => Self::CourseOrder,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::CourseOrder => "Course order",
            Self::Name => "Name A–Z",
            Self::Type => "File type",
            Self::Modified => "Recent",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub pinned_courses: Vec<u64>,
    pub pinned_topics: Vec<(u64, u64)>,
    pub recent_topics: Vec<RecentTopic>,
    pub reader_font_size: f32,
    pub reader_prose_font: bool,
    pub page_scroll: HashMap<u64, usize>,
    pub course_view_mode: CourseViewMode,
    pub course_sort: CourseSort,
    pub resource_view_mode: ResourceViewMode,
    pub resource_sort: ResourceSort,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            pinned_courses: Vec::new(),
            pinned_topics: Vec::new(),
            recent_topics: Vec::new(),
            reader_font_size: 15.0,
            reader_prose_font: true,
            page_scroll: HashMap::new(),
            course_view_mode: CourseViewMode::Grid,
            course_sort: CourseSort::Year,
            resource_view_mode: ResourceViewMode::List,
            resource_sort: ResourceSort::CourseOrder,
        }
    }
}

impl AppState {
    pub fn load() -> Self {
        read_json(&state_dir().join("state.json")).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = write_json_atomic(&state_dir().join("state.json"), self);
    }

    pub fn toggle_pin_course(&mut self, course_id: u64) {
        if let Some(pos) = self.pinned_courses.iter().position(|&id| id == course_id) {
            self.pinned_courses.remove(pos);
        } else {
            self.pinned_courses.push(course_id);
        }
        self.save();
    }

    pub fn is_course_pinned(&self, course_id: u64) -> bool {
        self.pinned_courses.contains(&course_id)
    }

    pub fn toggle_pin_topic(&mut self, course_id: u64, topic_id: u64) {
        let key = (course_id, topic_id);
        if let Some(pos) = self.pinned_topics.iter().position(|&k| k == key) {
            self.pinned_topics.remove(pos);
        } else {
            self.pinned_topics.push(key);
        }
        self.save();
    }

    pub fn is_topic_pinned(&self, course_id: u64, topic_id: u64) -> bool {
        self.pinned_topics.contains(&(course_id, topic_id))
    }

    pub fn record_recent(&mut self, item: RecentTopic) {
        self.recent_topics
            .retain(|r| !(r.course_id == item.course_id && r.topic_id == item.topic_id));
        self.recent_topics.insert(0, item);
        self.recent_topics.truncate(8);
        self.save();
    }

    pub fn remember_scroll(&mut self, topic_id: u64, index: usize) {
        if index > 0 {
            self.page_scroll.insert(topic_id, index);
        } else {
            self.page_scroll.remove(&topic_id);
        }
        if self.page_scroll.len() > 200 {
            // Keep state compact by clearing oldest overflow lazily.
            if let Some(&first_key) = self.page_scroll.keys().next() {
                self.page_scroll.remove(&first_key);
            }
        }
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_state_pins_and_recents() {
        let mut state = AppState::default();
        assert!(!state.is_course_pinned(42));
        state.pinned_courses.push(42);
        assert!(state.is_course_pinned(42));
        state.recent_topics.insert(
            0,
            RecentTopic {
                course_id: 42,
                course_title: "Algorithms".into(),
                topic_id: 7,
                title: "Lecture 1".into(),
                kind: "PDF".into(),
            },
        );
        let json = serde_json::to_string(&state).unwrap();
        let restored: AppState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.pinned_courses, vec![42]);
        assert_eq!(restored.recent_topics.len(), 1);
        assert!(restored.reader_prose_font);
        assert_eq!(restored.reader_font_size, 15.0);
    }

    #[test]
    fn sanitizes_names_and_builds_clean_library_paths() {
        assert_eq!(
            sanitize_name("Week%201%20/%20../Lecture%201.pptx", "file", 100),
            "Week 1 Lecture 1.pptx"
        );
        let topic = Topic {
            topic_id: 99,
            title: "Slides".into(),
            url: "/content/enforced/1/week%201/Lecture%201.pdf".into(),
            type_identifier: "File".into(),
            is_locked: false,
            last_modified_date: Some("2026-10-01T12:00:00Z".into()),
        };
        let mut manifest = DownloadManifest::default();
        let path = library_target_path(
            Path::new("/home/u/Downloads/LearningZone"),
            "Data Structures & Algorithms",
            "Week 1 / Pre-Reads",
            &topic,
            &manifest,
        )
        .unwrap();
        assert_eq!(
            path,
            PathBuf::from(
                "/home/u/Downloads/LearningZone/Data Structures & Algorithms/Week 1 Pre-Reads/Lecture 1.pdf"
            )
        );
        // Simulate another topic already owning the exact same path -> appends topic ID.
        manifest.entries.insert(
            77,
            DownloadEntry {
                path: path.clone(),
                revision: String::new(),
            },
        );
        let deduped = library_target_path(
            Path::new("/home/u/Downloads/LearningZone"),
            "Data Structures & Algorithms",
            "Week 1 / Pre-Reads",
            &topic,
            &manifest,
        )
        .unwrap();
        assert_eq!(
            deduped,
            PathBuf::from(
                "/home/u/Downloads/LearningZone/Data Structures & Algorithms/Week 1 Pre-Reads/Lecture 1 (99).pdf"
            )
        );
    }

    #[test]
    fn resource_target_path_matches_expected_format() {
        let topic = Topic {
            topic_id: 99,
            title: "Slides".into(),
            url: "/content/enforced/1/week%201/slides.pdf".into(),
            type_identifier: "File".into(),
            is_locked: false,
            last_modified_date: Some("2026-10-01T12:00:00Z".into()),
        };
        let path = resource_target_path(Path::new("/tmp/test-cache"), &topic).unwrap();
        assert_eq!(
            path,
            PathBuf::from("/tmp/test-cache/resources/99-20261001T120000Z-slides.pdf")
        );
    }
}
