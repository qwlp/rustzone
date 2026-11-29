use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub const BASE: &str = "https://learningzone.dmu.ac.uk";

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
    pub modules: Vec<Module>,
    #[serde(default)]
    pub topics: Vec<Topic>,
}
impl Module {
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
    pub last_modified_date: Option<String>,
}
impl Topic {
    pub fn file(&self) -> bool {
        self.type_identifier == "File"
            && (self.url.starts_with("/content/")
                || self
                    .url
                    .starts_with("https://learningzone.dmu.ac.uk/content/"))
    }
    pub fn kind(&self) -> String {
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

/// Formats an ISO-8601 timestamp (e.g. `2026-11-30T23:59:00.000Z`) as `2026-11-30 23:59`.
pub fn format_iso_short(iso: &str) -> String {
    let trimmed = iso.trim();
    if trimmed.len() >= 16 && trimmed.as_bytes().get(10) == Some(&b'T') {
        format!("{} {}", &trimmed[..10], &trimmed[11..16])
    } else if trimmed.len() >= 10 {
        trimmed[..10].to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    cookie: String,
    pub lp: String,
    pub le: String,
    pub cache: PathBuf,
}

pub fn private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

impl Client {
    pub fn connect(cookie_file: &Path) -> Result<Self> {
        let raw = fs::read_to_string(cookie_file).with_context(|| {
            format!(
                "Cannot read session file {}. Click the key icon to paste your LearningZone cookie, or use --cookie PATH.",
                cookie_file.display()
            )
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
        let mut url = Url::parse(BASE)?.join(path)?;
        for _ in 0..6 {
            ensure!(
                url.scheme() == "https"
                    && url.host_str() == Some("learningzone.dmu.ac.uk")
                    && url.port_or_known_default() == Some(443),
                "Refusing to send session cookies outside LearningZone."
            );
            let response = self
                .agent
                .get(url.as_str())
                .header("Cookie", &self.cookie)
                .header("User-Agent", "RustZone/0.2 (student desktop client)")
                .header("Referer", &format!("{BASE}/d2l/home"))
                .call()
                .map_err(|_| {
                    anyhow::anyhow!(
                        "Could not connect to LearningZone. Check your connection and try Refresh."
                    )
                })?;
            match response.status().as_u16() {
                200..=299 => return Ok(response),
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

    fn json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.response(path)?.body_mut().read_json().map_err(|_| {
            anyhow::anyhow!(
                "LearningZone did not return the expected data. Your session may have expired."
            )
        })
    }

    pub fn courses(&self) -> Result<Vec<Course>> {
        let mut courses = Vec::new();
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
            courses.extend(
                page.items
                    .into_iter()
                    .filter(|e| e.access.can_access)
                    .map(|e| e.org_unit),
            );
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
        courses.sort_by(|a, b| b.year().cmp(&a.year()).then_with(|| a.name.cmp(&b.name)));
        Ok(courses)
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

    pub fn grades(&self, course_id: u64) -> Result<Vec<GradeValue>> {
        self.json(&format!(
            "/d2l/api/le/{}/{course_id}/grades/values/myGradeValues/",
            self.le
        ))
    }

    pub fn deadlines(&self, course_id: u64) -> Vec<Deadline> {
        let mut items = Vec::new();
        if let Ok(folders) = self.json::<Vec<DropboxFolder>>(&format!(
            "/d2l/api/le/{}/{course_id}/dropbox/folders/",
            self.le
        )) {
            for folder in folders.into_iter().filter(|f| !f.is_hidden) {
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
                });
            }
        }
        if let Ok(page) = self.json::<QuizPage>(&format!(
            "/d2l/api/le/{}/{course_id}/quizzes/",
            self.le
        )) {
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
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&target)?;
        file.write_all(&bytes)?;
        Ok(target)
    }

    pub fn download(&self, topic: &Topic) -> Result<PathBuf> {
        ensure!(topic.file(), "This resource should open in your browser.");
        let dir = self.cache.join("resources");
        private_dir(&dir)?;
        let target = crate::cache::resource_target_path(&self.cache, topic)
            .context("Could not determine cache path for resource")?;
        let has_revision = !crate::cache::topic_revision(topic).is_empty();
        if has_revision && target.is_file() {
            return Ok(target);
        }
        self.download_to(topic, &target, 0o600)?;
        Ok(target)
    }

    /// Downloads a topic atomically to a user-facing destination path (e.g.
    /// `~/Downloads/LearningZone/<Course>/<Module>/<filename>`).
    pub fn download_to(&self, topic: &Topic, target: &Path, mode: u32) -> Result<()> {
        ensure!(topic.file(), "This resource should open in your browser.");
        let url = Url::parse(BASE)?.join(&topic.url)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut response = self.response(url.as_str())?;
        let is_html = response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|t| t.contains("text/html"));
        ensure!(
            !is_html || matches!(topic.kind().as_str(), "HTML" | "HTM"),
            "LearningZone returned a sign-in page instead of the file. Refresh your session cookie."
        );
        let temp = target.with_extension("part");
        let result = (|| -> Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(mode)
                .open(&temp)?;
            let mut reader = response.body_mut().as_reader().take(512 * 1024 * 1024 + 1);
            let size = std::io::copy(&mut reader, &mut file)?;
            ensure!(
                size <= 512 * 1024 * 1024,
                "This file exceeds the 512 MB download limit. Open it in LearningZone instead."
            );
            file.sync_all()?;
            fs::rename(&temp, target)?;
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
        let temp = target.with_extension("part");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(&data)?;
        fs::rename(temp, &target)?;
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_course_content_schema() {
        let toc: Toc = serde_json::from_str(r#"{"Modules":[{"ModuleId":12,"Title":"Week 1","Modules":[{"ModuleId":13,"Title":"Lab","Topics":[{"TopicId":14,"Title":"Worksheet","TypeIdentifier":"File","Url":"/content/enforced/1/lab.pdf"}]}]}]}"#).unwrap();
        let root = &toc.modules[0];
        assert_eq!(root.count(), 1);
        let topic = &root.find(13).unwrap().topics[0];
        assert!(topic.file());
        assert_eq!(topic.kind(), "PDF");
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
        assert_eq!(
            format_iso_short(news[0].start_date.as_deref().unwrap()),
            "2026-10-01 09:00"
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
}
