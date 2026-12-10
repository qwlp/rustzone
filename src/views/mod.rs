mod assignment;
mod author_quiz;
mod content;
mod content_author;
mod course;
mod courses;
mod feeds;
mod lecturer;
mod lecturer_manage;
mod modals;
mod onboarding;
mod preview;
pub mod quiz;

use crate::theme::palette;

pub(super) fn topic_icon_and_color(topic: &crate::api::Topic, kind: &str) -> (&'static str, u32) {
    let p = palette();
    if topic.is_locked {
        return ("lock", p.muted);
    }
    let title_lower = topic.title.to_lowercase();
    if matches!(kind, "MP4" | "MOV" | "WEBM" | "MKV")
        || title_lower.contains("panopto")
        || title_lower.contains("recording")
        || title_lower.contains("video")
    {
        return ("video", p.purple);
    }
    if topic.dropbox_folder_id().is_some() {
        return ("clipboard-check", p.accent);
    }
    if !topic.file() {
        return ("link", p.blue);
    }
    match kind {
        "PDF" => ("file-pdf", p.red),
        "PPTX" | "PPT" | "KEY" => ("file-slides", p.yellow),
        "XLSX" | "XLS" | "ODS" | "CSV" => ("file-sheet", p.green),
        "HTML" | "HTM" => ("book", p.accent),
        "ZIP" | "TAR" | "GZ" | "7Z" | "RAR" => ("file-zip", p.purple),
        "DOCX" | "DOC" | "TXT" | "MD" | "RTF" => ("file_text", p.blue),
        _ => ("file", p.accent),
    }
}

pub(super) fn display_file_title(title: &str, kind: &str, is_file: bool) -> String {
    if is_file && !matches!(kind, "FILE" | "LINK" | "ASSIGNMENT" | "QUIZ") {
        let ext = format!(".{}", kind.to_ascii_lowercase());
        if !title.to_ascii_lowercase().ends_with(&ext) {
            return format!("{title}{ext}");
        }
    }
    title.to_owned()
}

pub(super) fn kind_icon_and_color(kind: &str) -> (&'static str, u32) {
    let p = palette();
    match kind {
        "PDF" => ("file-pdf", p.red),
        "PPTX" | "PPT" | "KEY" => ("file-slides", p.yellow),
        "XLSX" | "XLS" | "ODS" | "CSV" => ("file-sheet", p.green),
        "HTML" | "HTM" => ("book", p.accent),
        "ZIP" | "TAR" | "GZ" | "7Z" | "RAR" => ("file-zip", p.purple),
        "DOCX" | "DOC" | "TXT" | "MD" => ("file_text", p.blue),
        "LINK" => ("link", p.blue),
        "ASSIGNMENT" => ("clipboard-check", p.accent),
        _ => ("file", p.accent),
    }
}
