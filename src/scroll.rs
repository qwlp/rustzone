//! Scroll area identifiers (Rune handles smooth momentum scrolling natively via `El::scroll`).
#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Courses,
    Modules,
    Resources,
    Reader,
    Preview,
    ContentPreview,
    Assignment,
    Feed,
    Palette,
}

impl Area {
    pub fn key(self) -> &'static str {
        match self {
            Area::Courses => "scroll/courses",
            Area::Modules => "scroll/modules",
            Area::Resources => "scroll/resources",
            Area::Reader => "scroll/reader",
            Area::Preview => "scroll/preview",
            Area::ContentPreview => "scroll/content-preview",
            Area::Assignment => "scroll/assignment",
            Area::Feed => "scroll/feed",
            Area::Palette => "scroll/palette",
        }
    }
}
