use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use url::Url;

mod transfer;

pub const BASE: &str = "https://learningzone.dmu.ac.uk";

fn set_read_flag(progress: &mut serde_json::Value, user: u64, topic: u64) -> Result<bool> {
    ensure!(
        progress["UserId"] == user
            && progress["ObjectId"] == topic
            && progress["IsRead"].is_boolean(),
        "Unexpected LearningZone progress record"
    );
    if progress["IsRead"] == true {
        return Ok(false);
    }
    progress["IsRead"] = true.into();
    Ok(true)
}

static DOWNLOAD_LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();

fn lock_download_target(target: &Path) -> Arc<Mutex<()>> {
    let map = DOWNLOAD_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        guard
            .entry(target.to_path_buf())
            .or_insert_with(|| Arc::new(Mutex::new(()))),
    )
}

/// Measures the multipart request as the HTTP client consumes it, without buffering files.
struct UploadReader<R, F> {
    inner: R,
    on_progress: F,
    sent: u64,
    total: u64,
    last_emit: std::time::Instant,
}

impl<R: Read, F: FnMut(u64, Option<u64>)> UploadReader<R, F> {
    fn new(inner: R, total: u64, mut on_progress: F) -> Self {
        on_progress(0, Some(total));
        Self {
            inner,
            on_progress,
            sent: 0,
            total,
            last_emit: std::time::Instant::now(),
        }
    }
}

impl<R: Read, F: FnMut(u64, Option<u64>)> Read for UploadReader<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.sent += n as u64;
        if n > 0
            && (self.sent >= self.total || self.last_emit.elapsed() >= Duration::from_millis(45))
        {
            (self.on_progress)(self.sent, Some(self.total));
            self.last_emit = std::time::Instant::now();
        }
        Ok(n)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Course {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub image_url: String,
}

impl Course {
    pub fn title(&self) -> &str {
        self.name.split(" - ").next().unwrap_or(&self.name)
    }
    pub fn label(&self) -> &str {
        self.name.split(" - ").nth(1).unwrap_or(&self.code)
    }
    pub fn year(&self) -> Option<u32> {
        self.label()
            .split('_')
            .filter_map(|s| s.parse::<u32>().ok())
            .find(|y| (2000..2100).contains(y))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Enrollment {
    org_unit: Course,
    access: Access,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Access {
    can_access: bool,
    #[serde(default)]
    classlist_role_name: Option<String>,
    #[serde(default, rename = "LISRoles")]
    lis_roles: Option<Vec<String>>,
}

impl Access {
    fn is_lecturer(&self) -> bool {
        self.classlist_role_name
            .iter()
            .chain(self.lis_roles.iter().flatten())
            .any(|role| crate::lecturer::is_teaching_role(role))
    }
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Page {
    items: Vec<Enrollment>,
    paging_info: Paging,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Paging {
    has_more_items: bool,
    bookmark: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Toc {
    #[serde(default)]
    pub modules: Vec<Module>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Module {
    pub module_id: u64,
    pub title: String,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub is_hidden: bool,
    #[serde(default)]
    pub description: RichTextField,
    #[serde(default)]
    pub modules: Vec<Module>,
    #[serde(default)]
    pub topics: Vec<Topic>,
}
impl Module {
    pub fn find_topic(&self, id: u64) -> Option<&Topic> {
        self.topics
            .iter()
            .find(|topic| topic.topic_id == id)
            .or_else(|| self.modules.iter().find_map(|module| module.find_topic(id)))
    }

    pub fn count(&self) -> usize {
        self.topics.len() + self.modules.iter().map(Module::count).sum::<usize>()
    }
    pub fn find(&self, id: u64) -> Option<&Module> {
        if self.module_id == id {
            Some(self)
        } else {
            self.modules.iter().find_map(|m| m.find(id))
        }
    }
    pub fn collect_topic_ids(&self, out: &mut Vec<u64>) {
        for t in &self.topics {
            out.push(t.topic_id);
        }
        for sub in &self.modules {
            sub.collect_topic_ids(out);
        }
    }
    pub fn completion(&self, local: &std::collections::HashSet<u64>) -> (usize, usize) {
        let mut done = self
            .topics
            .iter()
            .filter(|t| t.is_completed() || local.contains(&t.topic_id))
            .count();
        let mut total = self.topics.len();
        for sub in &self.modules {
            let (d, t) = sub.completion(local);
            done += d;
            total += t;
        }
        (done, total)
    }
}
impl Toc {
    pub fn all_topic_ids(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        for m in &self.modules {
            m.collect_topic_ids(&mut ids);
        }
        ids
    }
    pub fn completion(&self, local: &std::collections::HashSet<u64>) -> (usize, usize) {
        let mut done = 0;
        let mut total = 0;
        for m in &self.modules {
            let (d, t) = m.completion(local);
            done += d;
            total += t;
        }
        (done, total)
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Topic {
    pub topic_id: u64,
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub type_identifier: String,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub is_hidden: bool,
    #[serde(default)]
    pub last_modified_date: Option<String>,
    #[serde(default)]
    pub tool_item_id: Option<u64>,
    #[serde(default)]
    pub activity_type: Option<u32>,
    #[serde(default)]
    pub unread: Option<bool>,
}
impl Topic {
    pub fn is_completed(&self) -> bool {
        self.unread == Some(false)
    }
    pub fn dropbox_folder_id(&self) -> Option<u64> {
        if self.activity_type == Some(3) || self.url.contains("type=dropbox") {
            self.tool_item_id
        } else {
            None
        }
    }
    pub fn file(&self) -> bool {
        self.type_identifier == "File"
            && (self.url.starts_with("/content/")
                || self
                    .url
                    .starts_with("https://learningzone.dmu.ac.uk/content/"))
    }
    pub fn kind(&self) -> String {
        if self.dropbox_folder_id().is_some() {
            return "ASSIGNMENT".into();
        }
        if !self.file() {
            return "LINK".into();
        }
        let path = self.url.split(['?', '#']).next().unwrap_or(&self.url);
        path.rsplit('.')
            .next()
            .filter(|s| s.len() <= 6)
            .unwrap_or("FILE")
            .to_uppercase()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct RichTextField {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub html: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct NewsItem {
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: RichTextField,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub is_published: bool,
    #[serde(default)]
    pub is_hidden: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ActivityAttachment {
    pub name: String,
    pub url: String,
    pub kind: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ActivityPost {
    pub id: String,
    pub author: String,
    #[serde(default)]
    pub author_image: Option<PathBuf>,
    pub published: Option<String>,
    pub html: String,
    pub text: String,
    #[serde(default)]
    pub attachments: Vec<ActivityAttachment>,
}

fn actor_profile(value: &serde_json::Value) -> (String, Option<String>) {
    fn related<'a>(value: &'a serde_json::Value, relation: &str) -> Option<&'a serde_json::Value> {
        value.get("entities")?.as_array()?.iter().find(|entity| {
            entity["rel"]
                .as_array()
                .is_some_and(|rels| rels.iter().any(|rel| rel.as_str() == Some(relation)))
        })
    }
    let name = related(value, "https://api.brightspace.com/rels/display-name")
        .and_then(|entity| entity["properties"]["name"].as_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Course Update")
        .to_owned();
    let image = related(value, "https://api.brightspace.com/rels/user-profile")
        .and_then(|profile| related(profile, "https://api.brightspace.com/rels/profile-image"))
        .and_then(|image| image["links"].as_array())
        .and_then(|links| {
            links
                .iter()
                .find(|link| {
                    link["rel"].as_array().is_some_and(|rels| {
                        rels.iter().any(|rel| {
                            rel.as_str()
                                == Some("https://api.brightspace.com/rels/thumbnail#regular")
                        })
                    })
                })
                .or_else(|| {
                    links.iter().find(|link| {
                        link["rel"].as_array().is_some_and(|rels| {
                            rels.iter().any(|rel| rel.as_str() == Some("alternate"))
                        })
                    })
                })
        })
        .and_then(|link| link["href"].as_str())
        .map(ToOwned::to_owned);
    (name, image)
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct SubmissionFile {
    pub file_id: u64,
    pub file_name: String,
    pub size: u64,
    #[serde(default)]
    pub download_url: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct SubmissionRecord {
    pub id: u64,
    pub submission_date: Option<String>,
    pub comment_text: String,
    pub files: Vec<SubmissionFile>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FeedbackAttachment {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct AssignmentDetail {
    pub id: u64,
    pub course_id: u64,
    pub name: String,
    pub due_date: Option<String>,
    pub instructions_html: String,
    pub instructions_text: String,
    pub submission_type: String,
    pub allowed_files: String,
    pub submissions_rule: String,
    pub submitted: bool,
    pub score: Option<String>,
    pub feedback_text: Option<String>,
    #[serde(default)]
    pub feedback_attachments: Vec<FeedbackAttachment>,
    pub submissions: Vec<SubmissionRecord>,
}

impl AssignmentDetail {
    fn format_score(score: f64, denominator: Option<f64>) -> String {
        fn fmt_num(n: f64) -> String {
            if (n - n.round()).abs() < 1e-6 {
                format!("{}", n.round() as i64)
            } else {
                format!("{n:.1}")
            }
        }
        match denominator.filter(|&d| d > 0.0) {
            Some(den) => format!("{} / {}", fmt_num(score), fmt_num(den)),
            None => format!("{score:.1}"),
        }
    }

    fn read_feedback(&mut self, entry: &serde_json::Value, version: &str) {
        let Some(feedback) = entry.get("Feedback").filter(|v| !v.is_null()) else {
            return;
        };
        let entity = &entry["Entity"];
        self.read_feedback_object(
            feedback,
            entity["EntityType"].as_str(),
            entity["EntityId"].as_u64(),
            version,
            None,
        );
    }

    fn read_feedback_object(
        &mut self,
        feedback: &serde_json::Value,
        entity_type: Option<&str>,
        entity_id: Option<u64>,
        version: &str,
        score_denominator: Option<f64>,
    ) {
        self.score = feedback
            .get("Score")
            .and_then(|v| v.as_f64())
            .map(|s| Self::format_score(s, score_denominator));
        let rich_text = &feedback["Feedback"];
        let text = rich_text["Text"].as_str().unwrap_or_default().trim();
        let text = if text.is_empty() {
            crate::reader::Document::parse(
                rich_text["Html"].as_str().unwrap_or_default(),
                Url::parse(BASE).expect("valid LearningZone URL"),
            )
            .to_markdown()
        } else {
            text.to_owned()
        };
        self.feedback_text = (!text.trim().is_empty()).then_some(text);
        if let (Some(entity_id), Some(entity_type)) = (entity_id, entity_type)
            && matches!(entity_type, "User" | "Group")
            && let Some(files) = feedback["Files"].as_array()
        {
            for file in files {
                if file["IsDeleted"].as_bool() == Some(true) {
                    continue;
                }
                let Some(file_id) = file["FileId"].as_u64() else {
                    continue;
                };
                self.feedback_attachments.push(FeedbackAttachment {
                    name: file["FileName"].as_str().unwrap_or("Feedback file").to_owned(),
                    url: format!("/d2l/api/le/{version}/{}/dropbox/folders/{}/feedback/{}/{entity_id}/attachments/{file_id}", self.course_id, self.id, entity_type.to_ascii_lowercase()),
                });
            }
        }
        if let Some(links) = feedback["Links"].as_array() {
            for link in links {
                if let Some(url) = link["Href"].as_str().filter(|url| !url.is_empty()) {
                    self.feedback_attachments.push(FeedbackAttachment {
                        name: link["LinkName"]
                            .as_str()
                            .unwrap_or("Feedback link")
                            .to_owned(),
                        url: url.to_owned(),
                    });
                }
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct GradeValue {
    #[serde(default)]
    pub grade_object_identifier: String,
    #[serde(default)]
    pub grade_object_name: String,
    #[serde(default)]
    pub displayed_grade: Option<String>,
    #[serde(default)]
    pub points_numerator: Option<f64>,
    #[serde(default)]
    pub points_denominator: Option<f64>,
    #[serde(default)]
    pub weighted_numerator: Option<f64>,
    #[serde(default)]
    pub weighted_denominator: Option<f64>,
    #[serde(default)]
    pub comments: Option<RichTextField>,
}

impl GradeValue {
    pub fn display_score(&self) -> String {
        if let Some(displayed) = &self.displayed_grade
            && !displayed.trim().is_empty()
        {
            return displayed.trim().to_owned();
        }
        if let (Some(n), Some(d)) = (self.points_numerator, self.points_denominator)
            && d > 0.0
        {
            return format!("{n:.1} / {d:.1}");
        }
        if let (Some(n), Some(d)) = (self.weighted_numerator, self.weighted_denominator)
            && d > 0.0
        {
            return format!("{n:.1} / {d:.1}");
        }
        "—".into()
    }

    pub fn ratio(&self) -> Option<f64> {
        if let (Some(n), Some(d)) = (self.points_numerator, self.points_denominator)
            && d > 0.0
        {
            return Some((n / d).clamp(0.0, 1.0));
        }
        if let (Some(n), Some(d)) = (self.weighted_numerator, self.weighted_denominator)
            && d > 0.0
        {
            return Some((n / d).clamp(0.0, 1.0));
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum DeadlineKind {
    Assignment,
    Quiz,
}

impl DeadlineKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Assignment => "ASSIGNMENT",
            Self::Quiz => "QUIZ",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Deadline {
    pub id: u64,
    pub course_id: u64,
    pub kind: DeadlineKind,
    pub title: String,
    pub due_date: Option<String>,
    pub url: String,
    #[serde(default)]
    pub submitted: Option<bool>,
    #[serde(default)]
    pub score: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DropboxFolder {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    is_hidden: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QuizItem {
    quiz_id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QuizPage {
    #[serde(default)]
    objects: Vec<QuizItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeadlineUrgency {
    Overdue,
    DueSoon,
    ThisWeek,
    Later,
    NoDueDate,
}

impl DeadlineUrgency {
    pub fn label(self) -> &'static str {
        match self {
            Self::Overdue => "Overdue",
            Self::DueSoon => "Due within 48h",
            Self::ThisWeek => "This week",
            Self::Later => "Upcoming",
            Self::NoDueDate => "No due date",
        }
    }
}

/// Parses an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SS...` or `YYYY-MM-DD`) into Unix seconds.
pub fn parse_iso_unix(iso: &str) -> Option<i64> {
    let s = iso.trim();
    if s.len() < 10 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (hour, min, sec) = if s.len() >= 16 && s.as_bytes().get(10) == Some(&b'T') {
        let h: i64 = s.get(11..13)?.parse().ok()?;
        let m: i64 = s.get(14..16)?.parse().ok()?;
        let sc: i64 = s.get(17..19).and_then(|v| v.parse().ok()).unwrap_or(0);
        (h, m, sc)
    } else {
        (23, 59, 0)
    };
    // Howard Hinnant's days_from_civil algorithm.
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe as i64 - 719468;
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec)
}

pub fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Deadline {
    pub fn urgency(&self, now_secs: i64) -> DeadlineUrgency {
        let Some(iso) = self.due_date.as_deref() else {
            return DeadlineUrgency::NoDueDate;
        };
        let Some(due) = parse_iso_unix(iso) else {
            return DeadlineUrgency::Later;
        };
        let diff = due - now_secs;
        if diff < 0 {
            DeadlineUrgency::Overdue
        } else if diff <= 48 * 3600 {
            DeadlineUrgency::DueSoon
        } else if diff <= 7 * 86_400 {
            DeadlineUrgency::ThisWeek
        } else {
            DeadlineUrgency::Later
        }
    }
}

fn ics_escape(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\r', "")
        .replace('\n', "\\n")
}

fn iso_to_ics_utc(iso: &str) -> Option<String> {
    let s = iso.trim();
    if s.len() < 10 {
        return None;
    }
    let y = s.get(0..4)?;
    let mo = s.get(5..7)?;
    let d = s.get(8..10)?;
    if s.len() >= 16 && s.as_bytes().get(10) == Some(&b'T') {
        let h = s.get(11..13)?;
        let mi = s.get(14..16)?;
        let sc = s.get(17..19).unwrap_or("00");
        Some(format!("{y}{mo}{d}T{h}{mi}{sc}Z"))
    } else {
        Some(format!("{y}{mo}{d}T235900Z"))
    }
}

/// Generates an RFC 5545 `.ics` calendar containing all deadlines with due dates.
pub fn export_deadlines_ics(deadlines: &[Deadline], courses: &[Course]) -> String {
    let course_titles: std::collections::HashMap<u64, &str> =
        courses.iter().map(|c| (c.id, c.title())).collect();
    let mut out = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//RustZone//DMU LearningZone//EN\r\nCALSCALE:GREGORIAN\r\nX-WR-CALNAME:LearningZone Deadlines\r\n",
    );
    for d in deadlines {
        let Some(due) = d.due_date.as_deref().and_then(iso_to_ics_utc) else {
            continue;
        };
        let course_name = course_titles
            .get(&d.course_id)
            .copied()
            .unwrap_or("LearningZone");
        let summary = format!("[{}] {} — {}", d.kind.label(), d.title, course_name);
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!(
            "UID:rustzone-{}-{}-{}@learningzone.dmu.ac.uk\r\n",
            d.course_id,
            d.kind.label().to_lowercase(),
            d.id
        ));
        out.push_str(&format!("DTSTART:{due}\r\n"));
        out.push_str(&format!("DTEND:{due}\r\n"));
        out.push_str(&format!("SUMMARY:{}\r\n", ics_escape(&summary)));
        out.push_str(&format!("URL:{}\r\n", ics_escape(&d.url)));
        out.push_str("BEGIN:VALARM\r\nTRIGGER:-PT24H\r\nACTION:DISPLAY\r\nDESCRIPTION:Deadline due in 24 hours\r\nEND:VALARM\r\n");
        out.push_str("END:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Formats an ISO-8601 timestamp (e.g. `2026-11-30T23:59:00.000Z`) as `2026-11-30 23:59`.
#[cfg(unix)]
fn format_unix_local(unix_secs: i64) -> Option<String> {
    #[repr(C)]
    struct Tm {
        tm_sec: std::ffi::c_int,
        tm_min: std::ffi::c_int,
        tm_hour: std::ffi::c_int,
        tm_mday: std::ffi::c_int,
        tm_mon: std::ffi::c_int,
        tm_year: std::ffi::c_int,
        tm_wday: std::ffi::c_int,
        tm_yday: std::ffi::c_int,
        tm_isdst: std::ffi::c_int,
        tm_gmtoff: std::ffi::c_long,
        tm_zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn localtime_r(timep: *const std::ffi::c_long, result: *mut Tm) -> *mut Tm;
    }
    let t = std::ffi::c_long::try_from(unix_secs).ok()?;
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    let ptr = unsafe { localtime_r(&t, &mut tm) };
    if ptr.is_null() {
        return None;
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
    ))
}

#[cfg(target_os = "windows")]
fn format_unix_local(unix_secs: i64) -> Option<String> {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

    // Windows FILETIME counts 100ns intervals since 1601-01-01T00:00:00Z.
    const UNIX_TO_FILETIME_SECS: i64 = 11_644_473_600;
    let ticks = u64::try_from(unix_secs.checked_add(UNIX_TO_FILETIME_SECS)?)
        .ok()?
        .checked_mul(10_000_000)?;
    let utc_ft = FILETIME {
        dwLowDateTime: (ticks & 0xFFFF_FFFF) as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let zero_st = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut utc_st = zero_st;
    let mut local_st = zero_st;
    unsafe {
        if FileTimeToSystemTime(&utc_ft, &mut utc_st) == 0 {
            return None;
        }
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc_st, &mut local_st) == 0 {
            return None;
        }
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        local_st.wYear, local_st.wMonth, local_st.wDay, local_st.wHour, local_st.wMinute,
    ))
}

#[cfg(not(any(unix, target_os = "windows")))]
fn format_unix_local(_unix_secs: i64) -> Option<String> {
    None
}

/// Returns today's local `(year, month 1..=12, day 1..=31)`.
pub fn today_local_ymd() -> (i32, u32, u32) {
    if let Some(s) = format_unix_local(now_unix_secs())
        && s.len() >= 10
        && let (Ok(y), Ok(m), Ok(d)) = (
            s[0..4].parse::<i32>(),
            s[5..7].parse::<u32>(),
            s[8..10].parse::<u32>(),
        )
    {
        return (y, m, d);
    }
    (2026, 1, 1)
}

fn format_unix_with_offset(unix_secs: i64, offset_secs: i64) -> String {
    let shifted = unix_secs + offset_secs;
    let days = shifted.div_euclid(86_400);
    let rem = shifted.rem_euclid(86_400);
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{min:02}")
}

pub(crate) fn utc_iso(unix_secs: i64) -> String {
    format!(
        "{}:{:02}Z",
        format_unix_with_offset(unix_secs, 0).replace(' ', "T"),
        unix_secs.rem_euclid(60)
    )
}

pub fn format_iso_short(iso: &str) -> String {
    let trimmed = iso.trim();
    let bytes = trimmed.as_bytes();
    let is_iso_date = bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit);
    if is_iso_date && trimmed.len() >= 16 && bytes.get(10) == Some(&b'T') {
        if let Some(unix) = parse_iso_unix(trimmed)
            && let Some(local) = format_unix_local(unix)
        {
            return local;
        }
        format!("{} {}", &trimmed[..10], &trimmed[11..16])
    } else if is_iso_date {
        trimmed[..10].to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn strip_html_plain(html: &str) -> String {
    // Single-pass tag stripping + entity decoding that preserves paragraph/line breaks.
    let bytes = html.as_bytes();
    let mut decoded = String::with_capacity(html.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'<' => {
                if let Some(rel_end) = bytes[i + 1..].iter().position(|&b| b == b'>') {
                    let tag = html[i + 1..i + 1 + rel_end].trim();
                    if tag.eq_ignore_ascii_case("/p") {
                        decoded.push_str("\n\n");
                    } else if tag.eq_ignore_ascii_case("br")
                        || tag.eq_ignore_ascii_case("br/")
                        || tag.eq_ignore_ascii_case("br /")
                        || tag.eq_ignore_ascii_case("/div")
                        || tag.eq_ignore_ascii_case("/li")
                    {
                        decoded.push('\n');
                    }
                    i += rel_end + 2;
                } else {
                    break;
                }
            }
            b'&' => {
                let rest = &html[i + 1..];
                if let Some(semi) = rest.find(';').filter(|&s| s <= 12) {
                    let ent = &rest[..semi];
                    let replacement: Option<char> = match ent {
                        "nbsp" => Some(' '),
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        "ndash" => Some('–'),
                        "mdash" => Some('—'),
                        "rsquo" => Some('’'),
                        "lsquo" => Some('‘'),
                        "rdquo" => Some('”'),
                        "ldquo" => Some('“'),
                        _ if ent.starts_with('#') => {
                            let num = &ent[1..];
                            let code = if let Some(hex) =
                                num.strip_prefix('x').or_else(|| num.strip_prefix('X'))
                            {
                                u32::from_str_radix(hex, 16).ok()
                            } else {
                                num.parse::<u32>().ok()
                            };
                            code.and_then(char::from_u32)
                                .map(|c| if c == '\u{00a0}' { ' ' } else { c })
                        }
                        _ => None,
                    };
                    if let Some(ch) = replacement {
                        decoded.push(ch);
                        i += semi + 2;
                        continue;
                    }
                }
                decoded.push('&');
                i += 1;
            }
            _ => {
                let ch = html[i..].chars().next().unwrap();
                decoded.push(if ch == '\u{00a0}' { ' ' } else { ch });
                i += ch.len_utf8();
            }
        }
    }
    let mut out = String::with_capacity(decoded.len());
    for para in decoded.split("\n\n") {
        let mut wrote_word = false;
        for word in para.split_whitespace() {
            if !wrote_word {
                if !out.is_empty() {
                    out.push_str("\n\n");
                }
                wrote_word = true;
            } else {
                out.push(' ');
            }
            out.push_str(word);
        }
    }
    out
}

#[derive(Default)]
struct ClientCaches {
    oauth_token: Option<(String, std::time::Instant)>,
    whoami_id: Option<u64>,
    lecturer_courses: std::collections::HashSet<u64>,
    actors: std::collections::HashMap<String, (String, Option<PathBuf>)>,
}

#[derive(Clone)]
pub struct Client {
    pub(crate) agent: ureq::Agent,
    pub(crate) cookie: String,
    pub lp: String,
    pub le: String,
    pub cache: PathBuf,
    caches: std::sync::Arc<std::sync::Mutex<ClientCaches>>,
}

pub fn private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn open_with_mode(opts: &mut fs::OpenOptions, _mode: u32) -> &mut fs::OpenOptions {
    #[cfg(unix)]
    opts.mode(_mode);
    opts
}

impl Client {
    pub fn connect(cookie_file: &Path) -> Result<Self> {
        let raw = fs::read_to_string(cookie_file).with_context(|| {
            if cfg!(target_os = "android") {
                "Sign in to DMU LearningZone to load your courses.".to_owned()
            } else {
                format!(
                    "Cannot read session file {}. Click the key icon to paste your LearningZone cookie, or use --cookie PATH.",
                    cookie_file.display()
                )
            }
        })?;
        let raw = raw.trim();
        let cookie = if raw
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("cookie:"))
        {
            raw[7..].trim()
        } else {
            raw
        };
        ensure!(
            !cookie.is_empty() && !cookie.contains(['\n', '\r']) && cookie.contains('='),
            "Session file must contain a single Cookie request-header value."
        );
        let cache = crate::cache::cache_dir();
        private_dir(&cache)?;
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(45)))
            .max_idle_connections_per_host(10)
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let mut client = Self {
            agent,
            cookie: cookie.into(),
            lp: String::new(),
            le: String::new(),
            cache,
            caches: std::sync::Arc::new(std::sync::Mutex::new(ClientCaches::default())),
        };
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Version {
            product_code: String,
            latest_version: String,
        }
        let versions: Vec<Version> = client.json("/d2l/api/versions/")?;
        for version in versions {
            match version.product_code.as_str() {
                "lp" => client.lp = version.latest_version,
                "le" => client.le = version.latest_version,
                _ => {}
            }
        }
        ensure!(
            !client.lp.is_empty() && !client.le.is_empty(),
            "LearningZone did not report its API versions."
        );
        Ok(client)
    }

    fn response(&self, path: &str) -> Result<ureq::http::Response<ureq::Body>> {
        self.request(path, false, None)
            .map(|(response, _)| response)
    }

    fn request(
        &self,
        path: &str,
        download: bool,
        range: Option<(&str, &str)>,
    ) -> Result<(ureq::http::Response<ureq::Body>, Url)> {
        let mut url = Url::parse(BASE)?.join(path)?;
        for _ in 0..6 {
            ensure!(
                url.scheme() == "https"
                    && url.host_str() == Some("learningzone.dmu.ac.uk")
                    && url.port_or_known_default() == Some(443),
                "Refusing to send session cookies outside LearningZone."
            );
            let mut last_err = None;
            let mut response = None;
            for attempt in 0..3u32 {
                let mut request = self
                    .agent
                    .get(url.as_str())
                    .header("Cookie", &self.cookie)
                    .header("User-Agent", "RustZone/0.2 (student desktop client)")
                    .header("Referer", &format!("{BASE}/d2l/home"));
                if download {
                    request = request
                        .header("Accept-Encoding", "identity")
                        .config()
                        .timeout_global(None)
                        .timeout_resolve(Some(Duration::from_secs(45)))
                        .timeout_per_write(Some(Duration::from_secs(45)))
                        .timeout_recv_response(Some(Duration::from_secs(45)))
                        .timeout_connect(Some(Duration::from_secs(45)))
                        .timeout_per_read(Some(Duration::from_secs(45)))
                        .build();
                }
                if let Some((bytes, tag)) = range {
                    request = request.header("Range", bytes).header("If-Range", tag);
                }
                match request.call() {
                    Ok(resp) => {
                        let status = resp.status().as_u16();
                        if matches!(status, 429 | 500 | 502 | 503 | 504) && attempt < 2 {
                            std::thread::sleep(Duration::from_millis(250 * (1 << attempt)));
                            continue;
                        }
                        response = Some(resp);
                        break;
                    }
                    Err(err) => {
                        last_err = Some(err.to_string());
                        if attempt < 2 {
                            std::thread::sleep(Duration::from_millis(250 * (1 << attempt)));
                            continue;
                        }
                    }
                }
            }
            let response = match response {
                Some(r) => r,
                None => {
                    let detail = last_err.unwrap_or_else(|| "network error".into());
                    bail!(
                        "Could not connect to LearningZone ({detail}). Check your connection and try Refresh."
                    );
                }
            };
            match response.status().as_u16() {
                200..=299 => return Ok((response, url)),
                301..=399 => {
                    let location = response
                        .headers()
                        .get("location")
                        .and_then(|h| h.to_str().ok())
                        .context("LearningZone returned a redirect without a destination")?;
                    url = url.join(location)?;
                    ensure!(
                        !url.path().contains("login") && !url.path().contains("Login"),
                        "Your LearningZone session expired. Sign in in your browser, paste your cookie and press Refresh."
                    );
                }
                401 => bail!(
                    "Your LearningZone session expired or requires sign-in. Sign in in your browser, paste your cookie and press Refresh."
                ),
                403 => {
                    bail!("LearningZone denied access. Refresh your session cookie and try again.")
                }
                404 => bail!("This course resource is not available (HTTP 404)."),
                code => bail!("LearningZone returned HTTP {code}. Try again shortly."),
            }
        }
        bail!("LearningZone redirected too many times. Refresh your session and try again.")
    }

    pub(crate) fn json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.response(path)?.body_mut().read_json().map_err(|_| {
            anyhow::anyhow!(
                "LearningZone did not return the expected data. Your session may have expired."
            )
        })
    }

    pub(crate) fn get_text(&self, path: &str) -> Result<String> {
        self.response(path)?
            .body_mut()
            .read_to_string()
            .context("Could not read response text")
    }

    pub fn courses(&self) -> Result<Vec<Course>> {
        let mut courses = Vec::new();
        let mut lecturer_courses = std::collections::HashSet::new();
        let mut bookmark: Option<String> = None;
        loop {
            let mut url = Url::parse(&format!(
                "{BASE}/d2l/api/lp/{}/enrollments/myenrollments/",
                self.lp
            ))?;
            url.query_pairs_mut().append_pair("orgUnitTypeId", "3");
            if let Some(b) = &bookmark {
                url.query_pairs_mut().append_pair("bookmark", b);
            }
            let page: Page = self.json(url.as_str())?;
            for enrollment in page.items {
                if enrollment.access.can_access {
                    if enrollment.access.is_lecturer() {
                        lecturer_courses.insert(enrollment.org_unit.id);
                    }
                    courses.push(enrollment.org_unit);
                }
            }
            if !page.paging_info.has_more_items {
                break;
            }
            let next = page
                .paging_info
                .bookmark
                .context("Missing course-list pagination marker")?;
            ensure!(
                bookmark.as_ref() != Some(&next),
                "Repeated course-list pagination marker"
            );
            bookmark = Some(next);
        }
        self.caches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .lecturer_courses = lecturer_courses;
        courses.sort_by(|a, b| b.year().cmp(&a.year()).then_with(|| a.name.cmp(&b.name)));
        Ok(courses)
    }

    #[cfg(test)]
    pub(crate) fn test_with_teaching_courses(ids: &[u64]) -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
            cookie: String::new(),
            lp: "1.49".into(),
            le: "1.100".into(),
            cache: PathBuf::from("/tmp/rustzone-lecturer-tests"),
            caches: std::sync::Arc::new(std::sync::Mutex::new(ClientCaches {
                lecturer_courses: ids.iter().copied().collect(),
                ..Default::default()
            })),
        }
    }

    pub fn is_lecturer(&self, course_id: u64) -> bool {
        self.caches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .lecturer_courses
            .contains(&course_id)
    }

    pub fn toc(&self, id: u64) -> Result<Toc> {
        self.json(&format!("/d2l/api/le/{}/{id}/content/toc", self.le))
    }

    pub fn news(&self, course_id: u64) -> Result<Vec<NewsItem>> {
        let mut items: Vec<NewsItem> =
            self.json(&format!("/d2l/api/le/{}/{course_id}/news/", self.le))?;
        items.retain(|n| !n.is_hidden);
        items.sort_by(|a, b| b.start_date.cmp(&a.start_date));
        Ok(items)
    }

    pub(crate) fn oauth_token(&self) -> Result<String> {
        if let Some((tok, fetched_at)) = &self
            .caches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .oauth_token
            && fetched_at.elapsed() < Duration::from_secs(480)
        {
            return Ok(tok.clone());
        }
        #[derive(Deserialize)]
        struct XsrfTokens {
            #[serde(rename = "referrerToken")]
            referrer_token: String,
        }
        #[derive(Deserialize)]
        struct OAuthToken {
            access_token: String,
        }
        let xsrf: XsrfTokens = self.json("/d2l/lp/auth/xsrf-tokens")?;
        let mut resp = self
            .agent
            .post(&format!("{BASE}/d2l/lp/auth/oauth2/token"))
            .header("Cookie", &self.cookie)
            .header("User-Agent", "RustZone/0.2 (student desktop client)")
            .header("Referer", &format!("{BASE}/d2l/home"))
            .header("Origin", BASE)
            .header("X-Csrf-Token", &xsrf.referrer_token)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send("scope=*:*:*")
            .context("Failed to request Brightspace OAuth token")?;
        ensure!(
            resp.status().as_u16() == 200,
            "Brightspace OAuth token request returned HTTP {}",
            resp.status().as_u16()
        );
        let token: OAuthToken = resp.body_mut().read_json()?;
        self.caches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .oauth_token = Some((token.access_token.clone(), std::time::Instant::now()));
        Ok(token.access_token)
    }

    // Read-modify-write only the signed-in learner's read flag. Completion,
    // exemptions, visit counters and time spent belong to LearningZone.
    pub fn mark_file_read(&self, course: u64, topic: u64) -> Result<()> {
        let user = self.whoami_user_id().context("Missing learner ID")?;
        let path = format!("/d2l/api/le/unstable/{course}/content/userprogress/");
        let mut progress: serde_json::Value = self.json(&format!("{path}{topic}?userId={user}"))?;
        if !set_read_flag(&mut progress, user, topic)? {
            return Ok(());
        }
        let updated = self.author_json(course, "POST", &path, progress)?;
        ensure!(updated["IsRead"] == true, "Read status was not confirmed");
        Ok(())
    }

    fn whoami_user_id(&self) -> Option<u64> {
        if let Some(uid) = self
            .caches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .whoami_id
        {
            return Some(uid);
        }
        let who = self
            .json::<serde_json::Value>(&format!("/d2l/api/lp/{}/users/whoami", self.lp))
            .ok()?;
        let uid = who
            .get("Identifier")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok())?;
        self.caches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .whoami_id = Some(uid);
        Some(uid)
    }

    /// Fetches Brightspace's Course Activity Feed (`prd.activityfeed.eu-west-1.brightspace.com`),
    /// resolving author display names and extracting downloadable attachments.
    pub fn activity_feed(&self, course_id: u64) -> Result<Vec<ActivityPost>> {
        let token = self.oauth_token()?;
        let auth = format!("Bearer {token}");
        let url = format!(
            "https://prd.activityfeed.eu-west-1.brightspace.com/api/v1/d2l:orgUnit:{course_id}/article"
        );
        let mut resp = self
            .agent
            .get(&url)
            .header("Authorization", &auth)
            .header("Accept", "application/activity+json, application/json")
            .header("User-Agent", "RustZone/0.2 (student desktop client)")
            .call()
            .context("Failed to fetch Brightspace Activity Feed")?;
        if resp.status().as_u16() != 200 {
            return Ok(Vec::new());
        }
        let val: serde_json::Value = resp.body_mut().read_json()?;
        let Some(items) = val.get("orderedItems").and_then(|v| v.as_array()) else {
            return Ok(Vec::new());
        };

        let mut posts = Vec::new();
        for item in items {
            let id = item
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned();
            let published = item
                .get("published")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);
            let actor_url = item.get("actor").and_then(|v| v.as_str()).unwrap_or("");
            let (author, author_image) = if !actor_url.is_empty() {
                let cached = self
                    .caches
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .actors
                    .get(actor_url)
                    .cloned();
                if let Some(cached) = cached {
                    cached
                } else {
                    let resolved = self
                        .resolve_actor(actor_url, &auth)
                        .unwrap_or_else(|| ("Course Update".into(), None));
                    self.caches
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .actors
                        .insert(actor_url.to_owned(), resolved.clone());
                    resolved
                }
            } else {
                ("Course Update".into(), None)
            };

            let obj = item.get("object");
            let html = obj
                .and_then(|o| o.get("content"))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned();
            let text = strip_html_plain(&html);

            let mut attachments = Vec::new();
            if let Some(atts) = obj
                .and_then(|o| o.get("attachment"))
                .and_then(|v| v.as_array())
            {
                for att in atts {
                    let name = att
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Attachment")
                        .to_owned();
                    let links = att.get("url").and_then(|v| v.as_array());
                    let chosen_url = links
                        .and_then(|arr| {
                            arr.iter()
                                .filter_map(|l| l.get("href").and_then(|h| h.as_str()))
                                .find(|h| h.starts_with("https://learningzone.dmu.ac.uk/content/"))
                                .or_else(|| {
                                    arr.iter()
                                        .filter_map(|l| l.get("href").and_then(|h| h.as_str()))
                                        .find(|h| h.starts_with("https://"))
                                })
                        })
                        .map(ToOwned::to_owned);
                    if let Some(att_url) = chosen_url {
                        let kind = name
                            .rsplit('.')
                            .next()
                            .filter(|s| s.len() <= 6 && *s != name)
                            .unwrap_or("LINK")
                            .to_uppercase();
                        attachments.push(ActivityAttachment {
                            name,
                            url: att_url,
                            kind,
                        });
                    }
                }
            }

            if !text.is_empty() || !attachments.is_empty() {
                posts.push(ActivityPost {
                    id,
                    author,
                    author_image,
                    published,
                    html,
                    text,
                    attachments,
                });
            }
        }
        posts.sort_by(|a, b| b.published.cmp(&a.published));
        Ok(posts)
    }

    fn resolve_actor(&self, actor_url: &str, auth: &str) -> Option<(String, Option<PathBuf>)> {
        let parsed = Url::parse(actor_url).ok()?;
        let host = parsed.host_str()?;
        if parsed.scheme() != "https" || !host.ends_with(".brightspace.com") {
            return None;
        }
        let mut resp = self
            .agent
            .get(actor_url)
            .header("Authorization", auth)
            .header("Accept", "application/vnd.siren+json, application/json")
            .header("User-Agent", "RustZone/0.2 (student desktop client)")
            .call()
            .ok()?;
        if resp.status().as_u16() != 200 {
            return None;
        }
        let val: serde_json::Value = resp.body_mut().read_json().ok()?;
        let (name, image_url) = actor_profile(&val);
        let image = image_url.and_then(|url| self.actor_image(&url, auth).ok());
        Some((name, image))
    }

    fn actor_image(&self, source: &str, auth: &str) -> Result<PathBuf> {
        use std::hash::{Hash, Hasher};
        let url = Url::parse(source)?;
        ensure!(
            url.scheme() == "https"
                && url
                    .host_str()
                    .is_some_and(|host| host.ends_with(".brightspace.com")),
            "Unsupported profile image host"
        );
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hash);
        let directory = self.cache.join("avatars");
        private_dir(&directory)?;
        let target = directory.join(format!("{:x}.image", hash.finish()));
        if target.is_file() {
            return Ok(target);
        }
        let mut response = self
            .agent
            .get(source)
            .header("Authorization", auth)
            .header("Accept", "image/*")
            .call()?;
        ensure!(
            response.status().as_u16() == 200
                && response
                    .headers()
                    .get("content-type")
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|value| value.starts_with("image/")),
            "Profile image unavailable"
        );
        let data = response
            .body_mut()
            .with_config()
            .limit(2 * 1024 * 1024)
            .read_to_vec()?;
        let temporary = crate::cache::unique_temp_path(&target);
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        let write_res = (|| -> Result<()> {
            let mut file = open_with_mode(&mut opts, 0o600).open(&temporary)?;
            file.write_all(&data)?;
            drop(file);
            crate::cache::rename_replacing(&temporary, &target)?;
            Ok(())
        })();
        if write_res.is_err() {
            let _ = fs::remove_file(&temporary);
            write_res?;
        }
        Ok(target)
    }

    pub fn grades(&self, course_id: u64) -> Result<Vec<GradeValue>> {
        self.json(&format!(
            "/d2l/api/le/{}/{course_id}/grades/values/myGradeValues/",
            self.le
        ))
    }

    /// Fetches full Brightspace Dropbox/Assignment details + the student's own submission history.
    pub fn assignment_detail(&self, course_id: u64, folder_id: u64) -> Result<AssignmentDetail> {
        self.assignment_detail_with_progress(course_id, folder_id, |_, _, _| {})
    }

    pub fn assignment_detail_with_progress(
        &self,
        course_id: u64,
        folder_id: u64,
        mut progress: impl FnMut(&str, usize, usize),
    ) -> Result<AssignmentDetail> {
        progress("Loading assignment instructions…", 0, 3);
        let folder: serde_json::Value = self.json(&format!(
            "/d2l/api/le/{}/{course_id}/dropbox/folders/{folder_id}",
            self.le
        ))?;
        let name = folder
            .get("Name")
            .and_then(|v| v.as_str())
            .unwrap_or("Assignment")
            .to_owned();
        let due_date = folder
            .get("DueDate")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let instructions_html = folder
            .get("CustomInstructions")
            .and_then(|c| c.get("Html"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let instructions_text = folder
            .get("CustomInstructions")
            .and_then(|c| c.get("Text"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let submission_type = match folder.get("SubmissionType").and_then(|v| v.as_u64()) {
            Some(0) => "File submission".into(),
            Some(1) => "Text submission".into(),
            Some(2) => "On paper".into(),
            Some(3) => "Observed in person".into(),
            _ => "File submission".into(),
        };
        let allowed_files = match folder.get("AllowableFileType").and_then(|v| v.as_u64()) {
            Some(0) => "No restrictions".into(),
            Some(1) => "PDF only".into(),
            Some(2) => "Annotatable files".into(),
            Some(3) => "Files that can be previewed".into(),
            Some(4) => "Images and videos".into(),
            Some(5) => folder
                .get("CustomAllowableFileTypes")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Custom file types".into()),
            _ => "No restrictions".into(),
        };
        let submissions_rule = match folder.get("SubmissionsRule").and_then(|v| v.as_str()) {
            Some("keepall") => "All submissions are kept".into(),
            Some("overwrite") => "Only the most recent submission is kept".into(),
            Some("onlyone") => "Only one submission allowed".into(),
            Some(other) => other.to_owned(),
            None => "All submissions are kept".into(),
        };

        let score_denominator = folder
            .get("Assessment")
            .and_then(|a| a.get("ScoreDenominator"))
            .and_then(|v| v.as_f64())
            .filter(|&d| d > 0.0);

        let mut submitted = false;
        let mut feedback = AssignmentDetail {
            id: folder_id,
            course_id,
            ..Default::default()
        };
        let mut submissions = Vec::new();
        progress("Loading submission history…", 1, 3);
        let mut got_mysubmissions = false;
        if let Ok(subs_json) = self.json::<Vec<serde_json::Value>>(&format!(
            "/d2l/api/le/{}/{course_id}/dropbox/folders/{folder_id}/submissions/mysubmissions/",
            self.le
        )) && let Some(entry) = subs_json.first()
        {
            got_mysubmissions = true;
            if let Some(fb) = entry.get("Feedback").filter(|v| !v.is_null()) {
                let entity = &entry["Entity"];
                feedback.read_feedback_object(
                    fb,
                    entity["EntityType"].as_str(),
                    entity["EntityId"].as_u64(),
                    &self.le,
                    score_denominator,
                );
            }
            if let Some(arr) = entry.get("Submissions").and_then(|v| v.as_array()) {
                for s in arr {
                    let id = s.get("Id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let submission_date = s
                        .get("SubmissionDate")
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned);
                    let comment_text = s
                        .get("Comment")
                        .and_then(|c| c.get("Text"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_owned();
                    let mut files = Vec::new();
                    if let Some(farr) = s.get("Files").and_then(|v| v.as_array()) {
                        for f in farr {
                            if f.get("IsDeleted").and_then(|v| v.as_bool()) == Some(true) {
                                continue;
                            }
                            files.push(SubmissionFile {
                                file_id: f.get("FileId").and_then(|v| v.as_u64()).unwrap_or(0),
                                file_name: f
                                    .get("FileName")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("file")
                                    .to_owned(),
                                size: f.get("Size").and_then(|v| v.as_u64()).unwrap_or(0),
                                download_url: None,
                            });
                        }
                    }
                    submissions.push(SubmissionRecord {
                        id,
                        submission_date,
                        comment_text,
                        files,
                    });
                }
            }
            submitted = !submissions.is_empty()
                || entry.get("Status").and_then(|v| v.as_u64()).unwrap_or(0) > 0;
        }

        // Brightspace tenants often return 403 Not Authorized on GET .../submissions/mysubmissions/
        // for students. Fall back to the student submission history page and the student feedback API.
        progress("Loading feedback and grades…", 2, 3);
        if !got_mysubmissions {
            progress("Loading submission history from LearningZone…", 2, 3);
            if let Ok(html) = self.get_text(&format!(
                "/d2l/lms/dropbox/user/folders_history.d2l?db={folder_id}&ou={course_id}"
            )) {
                submissions = parse_submission_history_html(&html);
            }
            progress("Loading feedback and grades…", 2, 3);
            if let Some(uid) = self.whoami_user_id()
                && let Ok(fb) = self.json::<serde_json::Value>(&format!(
                    "/d2l/api/le/{}/{course_id}/dropbox/folders/{folder_id}/feedback/user/{uid}",
                    self.le
                ))
            {
                feedback.read_feedback_object(
                    &fb,
                    Some("User"),
                    Some(uid),
                    &self.le,
                    score_denominator,
                );
            }
            submitted = !submissions.is_empty() || feedback.score.is_some();
        }

        Ok(AssignmentDetail {
            id: folder_id,
            course_id,
            name,
            due_date,
            instructions_html,
            instructions_text,
            submission_type,
            allowed_files,
            submissions_rule,
            submitted,
            score: feedback.score,
            feedback_text: feedback.feedback_text,
            feedback_attachments: feedback.feedback_attachments,
            submissions,
        })
    }

    /// Submits one or more files (plus an optional comment) to a Brightspace Dropbox folder
    /// using the official `multipart/mixed` LE endpoint.
    pub fn submit_assignment(
        &self,
        course_id: u64,
        folder_id: u64,
        comment: &str,
        files: &[PathBuf],
        on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<()> {
        ensure!(!files.is_empty(), "Select at least one file to submit.");
        #[derive(Deserialize)]
        struct XsrfTokens {
            #[serde(rename = "referrerToken")]
            referrer_token: String,
        }
        let xsrf: XsrfTokens = self.json("/d2l/lp/auth/xsrf-tokens")?;
        let boundary = format!(
            "RustZoneSubmitBoundary{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(1)
        );
        enum MultipartPart {
            Bytes(std::io::Cursor<Vec<u8>>),
            File(fs::File),
        }
        struct MultipartReader {
            parts: std::collections::VecDeque<MultipartPart>,
        }
        impl std::io::Read for MultipartReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if buf.is_empty() {
                    return Ok(0);
                }
                while let Some(front) = self.parts.front_mut() {
                    let n = match front {
                        MultipartPart::Bytes(c) => c.read(buf)?,
                        MultipartPart::File(f) => f.read(buf)?,
                    };
                    if n > 0 {
                        return Ok(n);
                    }
                    self.parts.pop_front();
                }
                Ok(0)
            }
        }

        let mut parts = std::collections::VecDeque::new();
        let mut total_len: u64 = 0;

        // Part 1: RichTextInput JSON comment
        let comment_json = serde_json::json!({
            "Text": comment,
            "Html": serde_json::Value::Null
        })
        .to_string();
        let head =
            format!("--{boundary}\r\nContent-Type: application/json\r\n\r\n{comment_json}\r\n")
                .into_bytes();
        total_len += head.len() as u64;
        parts.push_back(MultipartPart::Bytes(std::io::Cursor::new(head)));

        // Parts 2..N: attached files streamed directly from disk
        for path in files {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("submission.bin")
                .replace(['"', '\r', '\n'], "_");
            let file = fs::File::open(path)
                .with_context(|| format!("Could not read file {}", path.display()))?;
            let file_len = file
                .metadata()
                .with_context(|| format!("Could not stat file {}", path.display()))?
                .len();
            let header = format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .into_bytes();
            total_len += header.len() as u64 + file_len + 2;
            parts.push_back(MultipartPart::Bytes(std::io::Cursor::new(header)));
            parts.push_back(MultipartPart::File(file));
            parts.push_back(MultipartPart::Bytes(std::io::Cursor::new(b"\r\n".to_vec())));
        }
        let tail = format!("--{boundary}--\r\n").into_bytes();
        total_len += tail.len() as u64;
        parts.push_back(MultipartPart::Bytes(std::io::Cursor::new(tail)));

        let mut reader = UploadReader::new(MultipartReader { parts }, total_len, on_progress);
        let url = format!(
            "{BASE}/d2l/api/le/{}/{course_id}/dropbox/folders/{folder_id}/submissions/mysubmissions/",
            self.le
        );
        let resp = self
            .agent
            .post(&url)
            .header("Cookie", &self.cookie)
            .header("User-Agent", "RustZone/0.2 (student desktop client)")
            .header("Referer", &format!("{BASE}/d2l/home/{course_id}"))
            .header("Origin", BASE)
            .header("X-Csrf-Token", &xsrf.referrer_token)
            .header(
                "Content-Type",
                &format!("multipart/mixed; boundary={boundary}"),
            )
            .header("Content-Length", &total_len.to_string())
            .send(ureq::SendBody::from_reader(&mut reader))
            .context("Failed to upload assignment submission")?;
        let status = resp.status().as_u16();
        ensure!(
            (200..=299).contains(&status),
            "LearningZone rejected the submission (HTTP {status})."
        );
        Ok(())
    }

    pub fn deadlines(&self, course_id: u64) -> Vec<Deadline> {
        let mut items = Vec::new();
        let status_map = self
            .get_text(&format!(
                "/d2l/lms/dropbox/user/folders_list.d2l?ou={course_id}"
            ))
            .map(|html| parse_folders_list_status_html(&html))
            .unwrap_or_default();
        if let Ok(folders) = self.json::<Vec<DropboxFolder>>(&format!(
            "/d2l/api/le/{}/{course_id}/dropbox/folders/",
            self.le
        )) {
            for folder in folders.into_iter().filter(|f| !f.is_hidden) {
                let (submitted, score) = status_map
                    .get(&folder.id)
                    .map(|(s, sc)| (Some(*s), sc.clone()))
                    .unwrap_or((None, None));
                items.push(Deadline {
                    id: folder.id,
                    course_id,
                    kind: DeadlineKind::Assignment,
                    title: folder.name,
                    due_date: folder.due_date,
                    url: format!(
                        "/d2l/lms/dropbox/user/folder_submit_files.d2l?db={}&ou={course_id}",
                        folder.id
                    ),
                    submitted,
                    score,
                });
            }
        }
        if let Ok(page) =
            self.json::<QuizPage>(&format!("/d2l/api/le/{}/{course_id}/quizzes/", self.le))
        {
            for quiz in page.objects.into_iter().filter(|q| q.is_active) {
                items.push(Deadline {
                    id: quiz.quiz_id,
                    course_id,
                    kind: DeadlineKind::Quiz,
                    title: quiz.name,
                    due_date: quiz.due_date,
                    url: format!(
                        "/d2l/lms/quizzing/user/quiz_summary.d2l?qi={}&ou={course_id}",
                        quiz.quiz_id
                    ),
                    submitted: None,
                    score: None,
                });
            }
        }
        items.sort_by(|a, b| match (&a.due_date, &b.due_date) {
            (Some(da), Some(db)) => da.cmp(db),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.title.cmp(&b.title),
        });
        items
    }

    pub fn image(&self, course: &Course) -> Result<PathBuf> {
        let target = self.cache.join(format!("course-{}.image", course.id));
        if target.exists() {
            return Ok(target);
        }
        let mut response = self.response(&course.image_url)?;
        ensure!(
            response
                .headers()
                .get("content-type")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|t| t.starts_with("image/")),
            "Course thumbnail unavailable"
        );
        let bytes = response
            .body_mut()
            .with_config()
            .limit(10 * 1024 * 1024)
            .read_to_vec()?;
        let temp = crate::cache::unique_temp_path(&target);
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        let write_res = (|| -> Result<()> {
            let mut file = open_with_mode(&mut opts, 0o600).open(&temp)?;
            file.write_all(&bytes)?;
            drop(file);
            crate::cache::rename_replacing(&temp, &target)?;
            Ok(())
        })();
        if write_res.is_err() {
            let _ = fs::remove_file(&temp);
            write_res?;
        }
        Ok(target)
    }

    pub fn download(&self, topic: &Topic) -> Result<PathBuf> {
        self.download_with_progress(topic, |_, _| {})
    }

    pub fn download_with_progress(
        &self,
        topic: &Topic,
        mut on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<PathBuf> {
        ensure!(topic.file(), "This resource should open in your browser.");
        let dir = self.cache.join("resources");
        private_dir(&dir)?;
        let target = crate::cache::resource_target_path(&self.cache, topic)
            .context("Could not determine cache path for resource")?;
        let has_revision = !crate::cache::topic_revision(topic).is_empty();
        if has_revision && target.is_file() {
            if let Ok(meta) = fs::metadata(&target) {
                on_progress(meta.len(), Some(meta.len()));
            }
            return Ok(target);
        }
        let path_lock = lock_download_target(&target);
        let _dl_guard = path_lock.lock().unwrap_or_else(|e| e.into_inner());
        if has_revision && target.is_file() {
            if let Ok(meta) = fs::metadata(&target) {
                on_progress(meta.len(), Some(meta.len()));
            }
            return Ok(target);
        }
        self.download_to_with_progress(topic, &target, 0o600, on_progress)?;
        Ok(target)
    }

    /// Downloads a topic atomically to a user-facing destination path (e.g.
    /// `~/Downloads/LearningZone/<Course>/<Module>/<filename>`).
    pub fn download_to(&self, topic: &Topic, target: &Path, mode: u32) -> Result<()> {
        self.download_to_with_progress(topic, target, mode, |_, _| {})
    }

    pub fn download_to_with_progress(
        &self,
        topic: &Topic,
        target: &Path,
        mode: u32,
        on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<()> {
        ensure!(topic.file(), "This resource should open in your browser.");
        self.download_url_to_with_progress(
            &topic.url,
            target,
            mode,
            matches!(topic.kind().as_str(), "HTML" | "HTM"),
            on_progress,
        )
    }

    pub fn download_feedback(&self, attachment: &FeedbackAttachment) -> Result<PathBuf> {
        self.download_assignment_file(&attachment.name, &attachment.url, false)
    }

    /// Returns the Brightspace LE API download URL for a previously submitted dropbox file.
    pub fn submission_file_url(
        &self,
        course_id: u64,
        folder_id: u64,
        submission_id: u64,
        file_id: u64,
    ) -> String {
        format!(
            "/d2l/api/le/{}/{course_id}/dropbox/folders/{folder_id}/submissions/{submission_id}/files/{file_id}",
            self.le
        )
    }

    /// Downloads a feedback attachment or previous dropbox submission file to either the private
    /// cache (for in-app preview) or the user's Downloads folder (`to_downloads = true`).
    pub fn download_assignment_file(
        &self,
        name: &str,
        url: &str,
        to_downloads: bool,
    ) -> Result<PathBuf> {
        self.download_assignment_file_with_progress(name, url, to_downloads, |_, _| {})
    }

    pub fn download_assignment_file_with_progress(
        &self,
        name: &str,
        url: &str,
        to_downloads: bool,
        mut on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<PathBuf> {
        ensure!(
            (url.starts_with("/d2l/api/le/")
                && (url.contains("/feedback/") || url.contains("/submissions/")))
                || url.starts_with("/d2l/common/viewFile.d2lfile/"),
            "Unsupported assignment file URL"
        );
        let clean_name = crate::cache::sanitize_name(name, "attachment", 140);
        if to_downloads {
            let dir = crate::cache::downloads_dir();
            fs::create_dir_all(&dir)?;
            let target = dir.join(&clean_name);
            self.download_url_to_with_progress(url, &target, 0o644, false, on_progress)?;
            Ok(target)
        } else {
            let target = crate::cache::assignment_file_cache_path(&self.cache, name, url);
            private_dir(target.parent().expect("attachment cache has a parent"))?;
            if target.is_file() {
                if let Ok(meta) = fs::metadata(&target) {
                    on_progress(meta.len(), Some(meta.len()));
                }
            } else {
                let path_lock = lock_download_target(&target);
                let _dl_guard = path_lock.lock().unwrap_or_else(|e| e.into_inner());
                if target.is_file() {
                    if let Ok(meta) = fs::metadata(&target) {
                        on_progress(meta.len(), Some(meta.len()));
                    }
                } else {
                    self.download_url_to_with_progress(url, &target, 0o600, false, on_progress)?;
                }
            }
            Ok(target)
        }
    }

    fn download_url_to_with_progress(
        &self,
        source: &str,
        target: &Path,
        mode: u32,
        allow_html: bool,
        mut on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<()> {
        let url = Url::parse(BASE)?.join(source)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Could not create download directory {}", parent.display())
            })?;
        }
        let started = std::time::Instant::now();
        let (mut response, resolved) = self.request(url.as_str(), true, None)?;
        if transfer::diagnostics() {
            eprintln!(
                "Download headers in {:?}, redirected={}",
                started.elapsed(),
                resolved != url
            );
        }
        ensure!(
            response.status() == 200,
            "Expected a complete file response"
        );
        let is_html = response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|t| t.contains("text/html"));
        ensure!(
            !is_html || allow_html,
            "LearningZone returned a sign-in page instead of the file. Refresh your session cookie."
        );
        let total_bytes = response
            .headers()
            .get("content-length")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&n| n > 0);
        ensure!(
            total_bytes.unwrap_or_default() <= transfer::LIMIT,
            "This file exceeds the 512 MB download limit. Open it in LearningZone instead."
        );
        on_progress(0, total_bytes);
        let temp = crate::cache::unique_temp_path(target);
        let result = (|| -> Result<()> {
            let mut opts = fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            let mut file = open_with_mode(&mut opts, mode)
                .open(&temp)
                .with_context(|| format!("Could not create temporary file {}", temp.display()))?;
            transfer::save(
                &mut response,
                total_bytes,
                &mut file,
                &temp,
                |bytes, tag| {
                    self.request(resolved.as_str(), true, Some((bytes, tag)))
                        .map(|(part, _)| part)
                },
                on_progress,
            )?;
            file.sync_all()?;
            drop(file);
            crate::cache::rename_replacing(&temp, target)
                .with_context(|| format!("Could not save downloaded file {}", target.display()))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    pub fn page_image(&self, url: &str) -> Result<PathBuf> {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        url.hash(&mut hash);
        let target = self
            .cache
            .join(format!("page-image-{:x}.image", hash.finish()));
        if target.is_file() {
            return Ok(target);
        }
        let mut response = self.response(url)?;
        ensure!(
            response
                .headers()
                .get("content-type")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|t| t.starts_with("image/")),
            "Image unavailable"
        );
        let data = response
            .body_mut()
            .with_config()
            .limit(20 * 1024 * 1024)
            .read_to_vec()?;
        let temp = crate::cache::unique_temp_path(&target);
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        let write_res = (|| -> Result<()> {
            let mut file = open_with_mode(&mut opts, 0o600).open(&temp)?;
            file.write_all(&data)?;
            drop(file);
            crate::cache::rename_replacing(&temp, &target)?;
            Ok(())
        })();
        if write_res.is_err() {
            let _ = fs::remove_file(&temp);
            write_res?;
        }
        Ok(target)
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push(((hi << 4) | lo) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_human_size(text: &str) -> u64 {
    // Matches Brightspace size suffixes like "(23.27 KB)", "(1.58 MB)", "(512 Bytes)", "(1.2 GB)".
    let Some(open) = text.rfind('(') else {
        return 0;
    };
    let Some(close) = text[open..].find(')') else {
        return 0;
    };
    let inner = text[open + 1..open + close].trim();
    let mut parts = inner.split_whitespace();
    let Some(num_str) = parts.next() else {
        return 0;
    };
    let Ok(num) = num_str.replace(',', "").parse::<f64>() else {
        return 0;
    };
    let unit = parts.next().unwrap_or("").to_ascii_uppercase();
    let mult = match unit.as_str() {
        "B" | "BYTE" | "BYTES" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => return 0,
    };
    (num * mult).round().max(0.0) as u64
}

/// Parses Brightspace's student submission history HTML page (`/d2l/lms/dropbox/user/folders_history.d2l`)
/// into `SubmissionRecord`s when `GET .../submissions/mysubmissions/` returns HTTP 403.
pub(crate) fn parse_submission_history_html(html: &str) -> Vec<SubmissionRecord> {
    use html5ever::{parse_document, tendril::TendrilSink};
    use markup5ever_rcdom::{Handle, NodeData, RcDom};

    fn elem_name(node: &Handle) -> Option<&str> {
        match &node.data {
            NodeData::Element { name, .. } => Some(name.local.as_ref()),
            _ => None,
        }
    }

    fn attr(node: &Handle, key: &str) -> Option<String> {
        let NodeData::Element { attrs, .. } = &node.data else {
            return None;
        };
        attrs
            .borrow()
            .iter()
            .find(|a| a.name.local.as_ref().eq_ignore_ascii_case(key))
            .map(|a| a.value.to_string())
    }

    fn collect_text(node: &Handle, out: &mut String) {
        match &node.data {
            NodeData::Text { contents } => out.push_str(&contents.borrow()),
            NodeData::Element { .. } | NodeData::Document => {
                for child in node.children.borrow().iter() {
                    collect_text(child, out);
                }
            }
            _ => {}
        }
    }

    fn clean_text(node: &Handle) -> String {
        let mut raw = String::new();
        collect_text(node, &mut raw);
        raw.replace('\u{00a0}', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn find_tables(node: &Handle, out: &mut Vec<Handle>) {
        if elem_name(node) == Some("table") {
            out.push(node.clone());
        }
        for child in node.children.borrow().iter() {
            find_tables(child, out);
        }
    }

    fn collect_rows(node: &Handle, out: &mut Vec<Handle>) {
        for child in node.children.borrow().iter() {
            match elem_name(child) {
                Some("tr") => out.push(child.clone()),
                Some("thead" | "tbody" | "tfoot") => collect_rows(child, out),
                _ => {}
            }
        }
    }

    fn find_links(node: &Handle, out: &mut Vec<(String, String)>) {
        if elem_name(node) == Some("a")
            && let Some(href) = attr(node, "href")
        {
            out.push((href, clean_text(node)));
        }
        for child in node.children.borrow().iter() {
            find_links(child, out);
        }
    }

    let dom = parse_document(RcDom::default(), Default::default()).one(html);
    let mut tables = Vec::new();
    find_tables(&dom.document, &mut tables);

    let target = tables.into_iter().find(|t| {
        attr(t, "summary").is_some_and(|s| s.to_ascii_lowercase().contains("submission"))
            || clean_text(t).contains("Submission ID")
    });
    let Some(table) = target else {
        return Vec::new();
    };

    let mut rows = Vec::new();
    collect_rows(&table, &mut rows);

    let mut submissions: Vec<SubmissionRecord> = Vec::new();
    for tr in rows {
        let cells: Vec<Handle> = tr
            .children
            .borrow()
            .iter()
            .filter(|c| elem_name(c) == Some("td"))
            .cloned()
            .collect();
        if cells.len() < 3 {
            continue;
        }
        let id_str = clean_text(&cells[0]);
        let date_str = clean_text(&cells[2]);
        let cell_text = clean_text(&cells[1]);
        let size = parse_human_size(&cell_text);

        let mut links = Vec::new();
        find_links(&cells[1], &mut links);
        let mut files = Vec::new();
        for (href, label) in links {
            if !href.starts_with("/d2l/") {
                continue;
            }
            let path_part = href.split('?').next().unwrap_or(&href);
            let decoded_name = path_part
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .map(percent_decode)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if label.is_empty() {
                        "Submitted file".into()
                    } else {
                        label
                    }
                });
            files.push(SubmissionFile {
                file_id: 0,
                file_name: decoded_name,
                size,
                download_url: Some(href),
            });
        }

        if let Ok(sub_id) = id_str.parse::<u64>() {
            submissions.push(SubmissionRecord {
                id: sub_id,
                submission_date: (!date_str.is_empty()).then_some(date_str),
                comment_text: String::new(),
                files,
            });
        } else if !files.is_empty()
            && let Some(last) = submissions.last_mut()
        {
            last.files.extend(files);
        }
    }

    submissions
}

/// Parses Brightspace's student assignment list HTML (`/d2l/lms/dropbox/user/folders_list.d2l`)
/// to extract each folder's real submission status (`submitted`) and graded score (`45/50 (90%)`).
pub(crate) fn parse_folders_list_status_html(
    html: &str,
) -> std::collections::HashMap<u64, (bool, Option<String>)> {
    use html5ever::{parse_document, tendril::TendrilSink};
    use markup5ever_rcdom::{Handle, NodeData, RcDom};

    fn elem_name(node: &Handle) -> Option<&str> {
        match &node.data {
            NodeData::Element { name, .. } => Some(name.local.as_ref()),
            _ => None,
        }
    }

    fn attr(node: &Handle, key: &str) -> Option<String> {
        let NodeData::Element { attrs, .. } = &node.data else {
            return None;
        };
        attrs
            .borrow()
            .iter()
            .find(|a| a.name.local.as_ref().eq_ignore_ascii_case(key))
            .map(|a| a.value.to_string())
    }

    fn collect_text(node: &Handle, out: &mut String) {
        match &node.data {
            NodeData::Text { contents } => out.push_str(&contents.borrow()),
            NodeData::Element { .. } | NodeData::Document => {
                for child in node.children.borrow().iter() {
                    collect_text(child, out);
                }
            }
            _ => {}
        }
    }

    fn clean_text(node: &Handle) -> String {
        let mut raw = String::new();
        collect_text(node, &mut raw);
        raw.replace('\u{00a0}', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn find_db_id(node: &Handle) -> Option<u64> {
        if elem_name(node) == Some("a")
            && let Some(href) = attr(node, "href")
            && let Some(rest) = href.split("db=").nth(1)
        {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(id) = digits.parse::<u64>() {
                return Some(id);
            }
        }
        for child in node.children.borrow().iter() {
            if let Some(id) = find_db_id(child) {
                return Some(id);
            }
        }
        None
    }

    fn collect_trs(node: &Handle, out: &mut Vec<Handle>) {
        if elem_name(node) == Some("tr") {
            out.push(node.clone());
        }
        for child in node.children.borrow().iter() {
            collect_trs(child, out);
        }
    }

    let dom = parse_document(RcDom::default(), Default::default()).one(html);
    let mut trs = Vec::new();
    collect_trs(&dom.document, &mut trs);

    let mut map = std::collections::HashMap::new();
    for tr in trs {
        let cells: Vec<Handle> = tr
            .children
            .borrow()
            .iter()
            .filter(|c| matches!(elem_name(c), Some("td" | "th")))
            .cloned()
            .collect();
        if cells.len() < 3 {
            continue;
        }
        let Some(folder_id) = find_db_id(&tr) else {
            continue;
        };
        let sub_text = clean_text(&cells[1]);
        let sub_lower = sub_text.to_ascii_lowercase();
        let submitted = if sub_lower.contains("not submitted") {
            false
        } else if sub_lower.contains("submission") {
            true
        } else {
            continue;
        };

        let raw_score = clean_text(&cells[2]);
        let score = if !raw_score.is_empty()
            && !raw_score.starts_with('-')
            && raw_score.chars().any(|c| c.is_ascii_digit())
        {
            let compact = raw_score.replace(" / ", "/").replace(" %", "%");
            let formatted = if let Some((pts, pct)) = compact.split_once(" - ") {
                format!("{} ({})", pts.trim(), pct.trim())
            } else {
                compact
            };
            Some(formatted)
        } else {
            None
        };
        map.insert(folder_id, (submitted, score));
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_update_preserves_completion_and_checks_the_learner_and_topic() {
        let mut data = serde_json::json!({
            "UserId": 12, "ObjectId": 34, "IsRead": false, "Completed": false,
            "TotalTime": 10, "NumVisits": 2, "IsExempt": false, "CompletedDate": null
        });
        let mut expected = data.clone();
        expected["IsRead"] = true.into();
        assert!(set_read_flag(&mut data, 99, 34).is_err());
        assert!(set_read_flag(&mut data, 12, 99).is_err());
        assert!(set_read_flag(&mut data, 12, 34).unwrap());
        assert_eq!(data, expected);
        assert!(!set_read_flag(&mut data, 12, 34).unwrap());
    }

    #[test]
    fn progress_counts_local_and_remote_reads_once_across_modules() {
        let toc: Toc = serde_json::from_value(serde_json::json!({
            "Modules": [{"ModuleId": 1, "Title": "Week", "Topics": [
                {"TopicId": 1, "Title": "A", "Unread": false},
                {"TopicId": 2, "Title": "B", "Unread": true}
            ], "Modules": [{"ModuleId": 2, "Title": "More", "Topics": [
                {"TopicId": 3, "Title": "C"}
            ]}]}]
        }))
        .unwrap();
        assert_eq!(toc.completion(&Default::default()), (1, 3));
        assert_eq!(toc.completion(&[1, 2, 3, 4].into()), (3, 3));
    }

    #[test]
    fn lecturer_detection_reads_enrollment_access_metadata() {
        for access in [
            serde_json::json!({"CanAccess": true, "ClasslistRoleName": "Lecturer"}),
            serde_json::json!({"CanAccess": true, "ClasslistRoleName": "Staff", "LISRoles": ["urn:lti:role:ims/lis/Instructor"]}),
        ] {
            assert!(
                serde_json::from_value::<Access>(access)
                    .unwrap()
                    .is_lecturer()
            );
        }
        for access in [
            serde_json::json!({"CanAccess": true}),
            serde_json::json!({"CanAccess": true, "ClasslistRoleName": null, "LISRoles": null}),
            serde_json::json!({"CanAccess": true, "ClasslistRoleName": "Student", "LISRoles": ["Learner"]}),
        ] {
            assert!(
                !serde_json::from_value::<Access>(access)
                    .unwrap()
                    .is_lecturer()
            );
        }
    }

    #[test]
    fn author_profile_uses_the_real_regular_thumbnail() {
        let actor = serde_json::json!({"entities": [
            {"rel": ["https://api.brightspace.com/rels/display-name"], "properties": {"name": " Paul Morrison "}},
            {"rel": ["https://api.brightspace.com/rels/user-profile"], "entities": [
                {"rel": ["https://api.brightspace.com/rels/profile-image"], "links": [
                    {"rel": ["alternate"], "href": "https://test.brightspace.com/full.png"},
                    {"rel": ["preview", "https://api.brightspace.com/rels/thumbnail#regular"], "href": "https://test.brightspace.com/photo.png?size=42"}
                ]}
            ]}
        ]});
        let (name, photo) = actor_profile(&actor);
        assert_eq!(name, "Paul Morrison");
        assert_eq!(
            photo.as_deref(),
            Some("https://test.brightspace.com/photo.png?size=42")
        );
        assert_eq!(
            actor_profile(&serde_json::json!({})),
            ("Course Update".into(), None)
        );
    }

    #[test]
    fn activity_cache_without_profile_photos_still_loads() {
        let post: ActivityPost = serde_json::from_value(serde_json::json!({
            "id": "post-1", "author": "Paul Morrison", "published": null,
            "html": "<p>Hello</p>", "text": "Hello", "attachments": []
        }))
        .unwrap();
        assert!(post.author_image.is_none());
        assert_eq!(post.text, "Hello");
    }

    #[test]
    fn feedback_without_score_keeps_files_and_html_comments() {
        let entry = serde_json::json!({
            "Entity": {"EntityId": 42, "EntityType": "User"},
            "Feedback": {
                "Score": null,
                "Feedback": {"Text": "", "Html": "<p>Please see attached</p>"},
                "Files": [
                    {"FileId": 7, "FileName": "comments.pdf", "Size": 2048},
                    {"FileId": 8, "FileName": "removed.pdf", "IsDeleted": true}
                ],
                "Links": [{"LinkName": "Recording", "Href": "https://example.com/feedback"}]
            }
        });
        let mut detail = AssignmentDetail {
            id: 11,
            course_id: 22,
            ..Default::default()
        };
        detail.read_feedback(&entry, "1.82");
        assert_eq!(detail.score, None);
        assert_eq!(detail.feedback_text.as_deref(), Some("Please see attached"));
        assert_eq!(detail.feedback_attachments.len(), 2);
        assert_eq!(detail.feedback_attachments[0].name, "comments.pdf");
        assert_eq!(
            detail.feedback_attachments[0].url,
            "/d2l/api/le/1.82/22/dropbox/folders/11/feedback/user/42/attachments/7"
        );
        assert_eq!(
            detail.feedback_attachments[1].url,
            "https://example.com/feedback"
        );
    }

    #[test]
    fn group_feedback_and_attachment_only_feedback_are_preserved() {
        let entry = serde_json::json!({
            "Entity": {"EntityId": 88, "EntityType": "Group"},
            "Feedback": {"Files": [{"FileId": 9, "FileName": "review.docx"}]}
        });
        let mut detail = AssignmentDetail::default();
        detail.read_feedback(&entry, "1.82");
        assert!(detail.feedback_text.is_none());
        assert_eq!(detail.feedback_attachments.len(), 1);
        assert!(
            detail.feedback_attachments[0]
                .url
                .contains("/feedback/group/88/attachments/9")
        );
        detail.read_feedback(&serde_json::json!({"Feedback": null}), "1.82");
        assert_eq!(detail.feedback_attachments.len(), 1);
    }

    #[test]
    fn current_course_content_schema() {
        let toc: Toc = serde_json::from_str(r#"{"Modules":[{"ModuleId":12,"Title":"Week 1","Modules":[{"ModuleId":13,"Title":"Lab","Topics":[{"TopicId":14,"Title":"Worksheet","TypeIdentifier":"File","Url":"/content/enforced/1/lab.pdf"}]}]}]}"#).unwrap();
        let root = &toc.modules[0];
        assert_eq!(root.count(), 1);
        let topic = &root.find(13).unwrap().topics[0];
        assert!(topic.file());
        assert_eq!(topic.kind(), "PDF");
        assert_eq!(root.find_topic(14).unwrap().title, "Worksheet");
        assert!(root.find_topic(999).is_none());
    }

    #[test]
    fn academic_year_comes_from_course_identifier() {
        let course = Course {
            id: 1,
            name: "Algorithms - CTEC2711C_2026_602".into(),
            code: String::new(),
            image_url: String::new(),
        };
        assert_eq!(course.year(), Some(2026));
        assert_eq!(course.title(), "Algorithms");
    }

    #[test]
    fn parses_news_grades_and_deadlines_schemas() {
        let news: Vec<NewsItem> = serde_json::from_str(
            r#"[{"Id":1,"Title":"Welcome","Body":{"Text":"Hello","Html":"<p>Hello</p>"},"StartDate":"2026-10-01T09:00:00.000Z","IsPublished":true,"IsHidden":false}]"#,
        )
        .unwrap();
        assert_eq!(news[0].title, "Welcome");
        let formatted_news_date = format_iso_short(news[0].start_date.as_deref().unwrap());
        assert_eq!(formatted_news_date.len(), 16);
        assert_eq!(
            format_unix_with_offset(
                parse_iso_unix(news[0].start_date.as_deref().unwrap()).unwrap(),
                0,
            ),
            "2026-10-01 09:00"
        );
        assert_eq!(
            format_unix_with_offset(
                parse_iso_unix(news[0].start_date.as_deref().unwrap()).unwrap(),
                7 * 3600,
            ),
            "2026-10-01 16:00"
        );

        let grades: Vec<GradeValue> = serde_json::from_str(
            r#"[{"GradeObjectIdentifier":"10","GradeObjectName":"Coursework 1","DisplayedGrade":"85 %","PointsNumerator":85.0,"PointsDenominator":100.0}]"#,
        )
        .unwrap();
        assert_eq!(grades[0].display_score(), "85 %");
        assert!((grades[0].ratio().unwrap() - 0.85).abs() < 0.001);

        let folders: Vec<DropboxFolder> = serde_json::from_str(
            r#"[{"Id":77,"Name":"Lab Report","DueDate":"2026-12-10T23:59:00.000Z","IsHidden":false}]"#,
        )
        .unwrap();
        assert_eq!(folders[0].name, "Lab Report");

        let quizzes: QuizPage = serde_json::from_str(
            r#"{"Objects":[{"QuizId":88,"Name":"Midterm Quiz","DueDate":"2026-12-05T17:00:00.000Z","IsActive":true}]}"#,
        )
        .unwrap();
        assert_eq!(quizzes.objects[0].quiz_id, 88);
    }

    #[test]
    fn parses_iso_unix_classifies_urgency_and_exports_ics() {
        let now = parse_iso_unix("2026-11-30T12:00:00Z").unwrap();
        let make = |id: u64, title: &str, due: Option<&str>| Deadline {
            id,
            course_id: 1,
            kind: DeadlineKind::Assignment,
            title: title.into(),
            due_date: due.map(str::to_owned),
            url: "https://learningzone.dmu.ac.uk/d2l/lms/dropbox/1".into(),
            submitted: None,
            score: None,
        };
        let overdue = make(1, "Past Lab", Some("2026-11-29T23:59:00Z"));
        let soon = make(2, "Essay, Part 1", Some("2026-12-01T18:00:00Z"));
        let week = make(3, "Weekly Quiz", Some("2026-12-05T12:00:00Z"));
        let later = make(4, "Final Project", Some("2027-01-15T23:59:00Z"));
        let undated = make(5, "Open Exercise", None);

        assert_eq!(overdue.urgency(now), DeadlineUrgency::Overdue);
        assert_eq!(soon.urgency(now), DeadlineUrgency::DueSoon);
        assert_eq!(week.urgency(now), DeadlineUrgency::ThisWeek);
        assert_eq!(later.urgency(now), DeadlineUrgency::Later);
        assert_eq!(undated.urgency(now), DeadlineUrgency::NoDueDate);

        let courses = vec![Course {
            id: 1,
            name: "Algorithms - CTEC2711".into(),
            code: "CTEC2711".into(),
            image_url: String::new(),
        }];
        let ics = export_deadlines_ics(&[soon, undated], &courses);
        assert!(ics.contains("BEGIN:VCALENDAR"));
        assert!(ics.contains("DTSTART:20261201T180000Z"));
        assert!(ics.contains("SUMMARY:[ASSIGNMENT] Essay\\, Part 1 — Algorithms"));
        assert!(ics.contains("TRIGGER:-PT24H"));
        assert!(!ics.contains("Open Exercise"));
    }

    #[test]
    fn parses_submission_history_html_and_preserves_human_dates() {
        let html = r#"
            <table id="z_e" summary="List of file submissions for the selected assignments">
              <tr><th>Submission ID</th><th>Submission(s)</th><th>Date Submitted</th></tr>
              <tr>
                <td><label>861098</label></td>
                <td><span class="dfl"><a href="/d2l/common/viewFile.d2lfile/Database/MTc2/Assessment%20Checklist.docx?ou=1548002"><span>Assessment Checklist.docx</span></a><span>&nbsp;(23.27 KB)</span></span></td>
                <td><label>09 November 2026 7:19 PM</label></td>
              </tr>
              <tr>
                <td><label>860391</label></td>
                <td><span class="dfl"><a href="/d2l/common/viewFile.d2lfile/Database/MTc3/CTEC2710Assignment.zip?ou=1548002"><span>CTEC2710Assignment.zip</span></a><span>&nbsp;(88.7 KB)</span></span></td>
                <td><label>08 November 2026 2:59 PM</label></td>
              </tr>
              <tr>
                <td>&nbsp;</td>
                <td><span class="dfl"><a href="/d2l/common/viewFile.d2lfile/Database/MTc4/Long_Submission_Journal.pdf?ou=1548002"><span>Long_Submission_...</span></a><span>&nbsp;(1.73 MB)</span></span></td>
                <td><br/></td>
              </tr>
            </table>
        "#;
        let subs = parse_submission_history_html(html);
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].id, 861098);
        assert_eq!(
            subs[0].submission_date.as_deref(),
            Some("09 November 2026 7:19 PM")
        );
        assert_eq!(subs[0].files.len(), 1);
        assert_eq!(subs[0].files[0].file_name, "Assessment Checklist.docx");
        assert_eq!(
            subs[0].files[0].download_url.as_deref(),
            Some(
                "/d2l/common/viewFile.d2lfile/Database/MTc2/Assessment%20Checklist.docx?ou=1548002"
            )
        );
        assert!(subs[0].files[0].size > 23_000);

        assert_eq!(subs[1].id, 860391);
        assert_eq!(subs[1].files.len(), 2);
        assert_eq!(subs[1].files[0].file_name, "CTEC2710Assignment.zip");
        assert_eq!(subs[1].files[1].file_name, "Long_Submission_Journal.pdf");
        assert!(subs[1].files[1].size > 1_700_000);

        assert_eq!(
            format_iso_short("09 November 2026 7:19 PM"),
            "09 November 2026 7:19 PM"
        );
        assert_eq!(
            format_unix_with_offset(
                parse_iso_unix("2026-11-11T05:00:00.000Z").unwrap(),
                7 * 3600
            ),
            "2026-11-11 12:00"
        );
        assert_eq!(
            format_unix_with_offset(
                parse_iso_unix("2026-12-08T16:59:00.000Z").unwrap(),
                7 * 3600
            ),
            "2026-12-08 23:59"
        );
    }

    #[test]
    fn parses_folders_list_submission_status_and_scores() {
        let html = r#"
            <table>
              <tr>
                <th><a href="/d2l/lms/dropbox/user/folder_submit_files.d2l?db=108587&ou=1548002">Assessment 2</a></th>
                <td><a href="/d2l/lms/dropbox/user/folders_history.d2l?db=108587&ou=1548002">2 Submissions, 4 Files</a></td>
                <td>45 / 50 - 90 %</td>
                <td>Feedback: Read</td>
              </tr>
              <tr>
                <th><a href="/d2l/lms/dropbox/user/folder_submit_files.d2l?db=99784&ou=1548002">Lab Journal</a></th>
                <td>Not Submitted</td>
                <td>- / 10 -</td>
                <td>&nbsp;</td>
              </tr>
            </table>
        "#;
        let map = parse_folders_list_status_html(html);
        assert_eq!(
            map.get(&108587),
            Some(&(true, Some("45/50 (90%)".to_owned())))
        );
        assert_eq!(map.get(&99784), Some(&(false, None)));
    }
}

#[cfg(test)]
mod upload_progress_tests {
    use super::*;

    #[test]
    fn streams_request_bytes_and_reports_initial_partial_and_complete_progress() {
        let body = b"multipart headers\r\nfile contents\r\n--boundary--";
        let mut updates = Vec::new();
        let mut reader = UploadReader::new(&body[..], body.len() as u64, |sent, total| {
            updates.push((sent, total))
        });
        let mut first = [0; 8];
        reader.last_emit = std::time::Instant::now() - Duration::from_secs(1);
        reader.read_exact(&mut first).unwrap();
        assert_eq!(reader.read(&mut []).unwrap(), 0);
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert_eq!([first.to_vec(), rest].concat(), body);
        drop(reader);
        assert_eq!(updates[0], (0, Some(body.len() as u64)));
        assert_eq!(updates[1], (8, Some(body.len() as u64)));
        assert_eq!(
            updates.last(),
            Some(&(body.len() as u64, Some(body.len() as u64)))
        );
    }

    #[test]
    fn read_failure_does_not_report_upload_completion() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("file read failed"))
            }
        }
        let mut updates = Vec::new();
        let mut reader = UploadReader::new(Broken, 100, |sent, _| updates.push(sent));
        assert!(reader.read(&mut [0; 8]).is_err());
        drop(reader);
        assert_eq!(updates, vec![0]);
    }
}
