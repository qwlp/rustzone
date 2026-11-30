mod assignment;
mod course;
mod courses;
mod feeds;
mod modals;
mod preview;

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
        return ("award", p.accent);
    }
    if !topic.file() {
        return ("link", p.blue);
    }
    match kind {
        "PDF" => ("file_text", p.red),
        "PPTX" | "PPT" | "KEY" => ("slides", p.yellow),
        "HTML" | "HTM" => ("book", p.accent),
        "ZIP" | "TAR" | "GZ" | "7Z" | "RAR" => ("archive", p.purple),
        "DOCX" | "DOC" | "TXT" | "MD" | "CSV" | "RTF" => ("file_text", p.blue),
        _ => ("file", p.accent),
    }
}


pub(super) fn kind_icon_and_color(kind: &str) -> (&'static str, u32) {
    let p = palette();
    match kind {
        "PDF" => ("file_text", p.red),
        "PPTX" | "PPT" | "KEY" => ("slides", p.yellow),
        "HTML" | "HTM" => ("book", p.accent),
        "ZIP" | "TAR" | "GZ" | "7Z" | "RAR" => ("archive", p.purple),
        "DOCX" | "DOC" | "TXT" | "MD" | "CSV" => ("file_text", p.blue),
        "LINK" => ("link", p.blue),
        "ASSIGNMENT" => ("award", p.accent),
        _ => ("file", p.accent),
    }
}

