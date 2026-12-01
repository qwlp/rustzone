use gpui::*;
use std::borrow::Cow;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let bytes: &[u8] = match path {
            "icons/file-pdf.svg" => include_bytes!("../assets/icons/file-pdf.svg"),
            "icons/file-sheet.svg" => include_bytes!("../assets/icons/file-sheet.svg"),
            "icons/file-slides.svg" => include_bytes!("../assets/icons/file-slides.svg"),
            "icons/file-zip.svg" => include_bytes!("../assets/icons/file-zip.svg"),
            "icons/clipboard-check.svg" => include_bytes!("../assets/icons/clipboard-check.svg"),
            "icons/filter.svg" => include_bytes!("../assets/icons/filter.svg"),
            "icons/columns.svg" => include_bytes!("../assets/icons/columns.svg"),
            "icons/grid.svg" => include_bytes!("../assets/icons/grid.svg"),
            "icons/book.svg" => include_bytes!("../assets/icons/book.svg"),
            "icons/external.svg" => include_bytes!("../assets/icons/external.svg"),
            "icons/download.svg" => include_bytes!("../assets/icons/download.svg"),
            "icons/open.svg" => include_bytes!("../assets/icons/open.svg"),
            "icons/refresh.svg" => include_bytes!("../assets/icons/refresh.svg"),
            "icons/search.svg" => include_bytes!("../assets/icons/search.svg"),
            "icons/help.svg" => include_bytes!("../assets/icons/help.svg"),
            "icons/folder.svg" => include_bytes!("../assets/icons/folder.svg"),
            "icons/file.svg" => include_bytes!("../assets/icons/file.svg"),
            "icons/arrow.svg" => include_bytes!("../assets/icons/arrow.svg"),
            "icons/chevron.svg" => include_bytes!("../assets/icons/chevron.svg"),
            "icons/lock.svg" => include_bytes!("../assets/icons/lock.svg"),
            "icons/cap.svg" => include_bytes!("../assets/icons/cap.svg"),
            "icons/back.svg" => include_bytes!("../assets/icons/back.svg"),
            "icons/bell.svg" => include_bytes!("../assets/icons/bell.svg"),
            "icons/calendar.svg" => include_bytes!("../assets/icons/calendar.svg"),
            "icons/award.svg" => include_bytes!("../assets/icons/award.svg"),
            "icons/star.svg" => include_bytes!("../assets/icons/star.svg"),
            "icons/check.svg" => include_bytes!("../assets/icons/check.svg"),
            "icons/copy.svg" => include_bytes!("../assets/icons/copy.svg"),
            "icons/key.svg" => include_bytes!("../assets/icons/key.svg"),
            "icons/close.svg" => include_bytes!("../assets/icons/close.svg"),
            "icons/slides.svg" => include_bytes!("../assets/icons/slides.svg"),
            "icons/archive.svg" => include_bytes!("../assets/icons/archive.svg"),
            "icons/file_text.svg" => include_bytes!("../assets/icons/file_text.svg"),
            "icons/video.svg" => include_bytes!("../assets/icons/video.svg"),
            "icons/link.svg" => include_bytes!("../assets/icons/link.svg"),
            "icons/folder_open.svg" => include_bytes!("../assets/icons/folder_open.svg"),
            "icons/layers.svg" => include_bytes!("../assets/icons/layers.svg"),
            "icons/clock.svg" => include_bytes!("../assets/icons/clock.svg"),
            "icons/star_filled.svg" => include_bytes!("../assets/icons/star_filled.svg"),
            "icons/list.svg" => include_bytes!("../assets/icons/list.svg"),
            "icons/compact.svg" => include_bytes!("../assets/icons/compact.svg"),
            "icons/sort.svg" => include_bytes!("../assets/icons/sort.svg"),
            "icons/sidebar.svg" => include_bytes!("../assets/icons/sidebar.svg"),
            "icons/settings.svg" => include_bytes!("../assets/icons/settings.svg"),
            "icons/plus.svg" => include_bytes!("../assets/icons/plus.svg"),
            "icons/minus.svg" => include_bytes!("../assets/icons/minus.svg"),
            "icons/clipboard.svg" => include_bytes!("../assets/icons/clipboard.svg"),
            "icons/save.svg" => include_bytes!("../assets/icons/save.svg"),
            "icons/upload.svg" => include_bytes!("../assets/icons/upload.svg"),
            "icons/paperclip.svg" => include_bytes!("../assets/icons/paperclip.svg"),
            "icons/trash.svg" => include_bytes!("../assets/icons/trash.svg"),
            "icons/type.svg" => include_bytes!("../assets/icons/type.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
