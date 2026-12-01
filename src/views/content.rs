use super::topic_icon_and_color;
use crate::{
    ContentPreview, ResourceRow, RustZone,
    api::{Module, Toc, Topic},
    cache::{self, ContentViewMode},
    theme::palette,
    ui::{Hint, caption, fs, icon, icon_button, r_md, tint},
};
use gpui::{prelude::*, *};
use std::sync::Arc;

#[derive(Clone)]
enum Entry {
    Folder {
        id: u64,
        title: String,
        count: usize,
        locked: bool,
    },
    Topic(Arc<Topic>),
}
impl Entry {
    fn title(&self) -> &str {
        match self {
            Self::Folder { title, .. } => title,
            Self::Topic(topic) => &topic.title,
        }
    }
    fn locked(&self) -> bool {
        match self {
            Self::Folder { locked, .. } => *locked,
            Self::Topic(topic) => topic.is_locked,
        }
    }
    fn appearance(&self) -> (&'static str, u32) {
        match self {
            Self::Folder { locked: true, .. } => ("lock", palette().muted),
            Self::Folder { .. } => ("folder", palette().accent),
            Self::Topic(topic) => topic_icon_and_color(topic, &topic.kind()),
        }
    }
    fn detail(&self) -> String {
        match self {
            Self::Folder { count, .. } => format!("{count} items"),
            Self::Topic(topic) => topic.kind(),
        }
    }
}

fn module_path(modules: &[Module], id: u64) -> Option<Vec<&Module>> {
    for module in modules {
        if module.module_id == id {
            return Some(vec![module]);
        }
        if let Some(mut path) = module_path(&module.modules, id) {
            path.insert(0, module);
            return Some(path);
        }
    }
    None
}

fn entries_for(toc: &Toc, module: Option<u64>, query: &str) -> Vec<Entry> {
    let path = module.and_then(|id| module_path(&toc.modules, id));
    let current = path.as_ref().and_then(|path| path.last().copied());
    let locked = path
        .as_ref()
        .is_some_and(|path| path.iter().any(|module| module.is_locked));
    let folders = current
        .map(|module| module.modules.as_slice())
        .unwrap_or(&toc.modules);
    let mut entries: Vec<_> = folders
        .iter()
        .map(|module| Entry::Folder {
            id: module.module_id,
            title: module.title.clone(),
            count: module.count(),
            locked: locked || module.is_locked,
        })
        .collect();
    if let Some(module) = current {
        entries.extend(module.topics.iter().map(|topic| {
            let mut topic = topic.clone();
            topic.is_locked |= locked;
            Entry::Topic(Arc::new(topic))
        }));
    }
    let query = query.to_lowercase();
    entries.retain(|entry| query.is_empty() || entry.title().to_lowercase().contains(&query));
    entries
}

fn readable_html(html: &str) -> String {
    use crate::reader::{Block, Document, plain};
    let doc = Document::parse(
        html,
        url::Url::parse(crate::api::BASE).expect("valid LearningZone URL"),
    );
    doc.blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading { text, .. }
            | Block::Paragraph(text)
            | Block::Item { text, .. }
            | Block::Quote(text) => Some(plain(text)),
            Block::Code(text) => Some(text.clone()),
            Block::Table(rows) => Some(
                rows.iter()
                    .map(|row| {
                        row.iter()
                            .map(|cell| plain(&cell.text))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Block::Image { alt, .. } if !alt.is_empty() => Some(alt.clone()),
            Block::Embed { title, .. } if !title.is_empty() => Some(title.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn browser_dimensions(width: f32, parents_visible: bool) -> (f32, f32) {
    let available = (width - 56.).max(400.);
    let parent = if parents_visible {
        (available * 0.18).clamp(170., 280.)
    } else {
        0.
    };
    let preview = (available * 0.5)
        .clamp(280., 1200.)
        .min((available - parent - 24. - 320.).max(240.));
    (parent, preview)
}

fn topic_module(modules: &[Module], id: u64) -> Option<u64> {
    modules.iter().find_map(|module| {
        if module.topics.iter().any(|topic| topic.topic_id == id) {
            Some(module.module_id)
        } else {
            topic_module(&module.modules, id)
        }
    })
}

fn copy_file_to_clipboard(path: &std::path::Path) -> anyhow::Result<()> {
    crate::platform::copy_file_to_clipboard(path)
}

const INLINE_PDF_INITIAL_PAGES: usize = 3;
const INLINE_PDF_CHUNK_PAGES: usize = 3;

fn load_document_preview(
    path: &std::path::Path,
    topic: &Topic,
    cache_limit: u64,
) -> anyhow::Result<ContentPreview> {
    let kind = topic.kind();
    let revision = cache::topic_revision(topic);
    if crate::office::is_native_office(&kind) {
        let mut document =
            crate::office::parse_office_file(path, topic.topic_id, &revision, &kind)?;
        let crate::office::NativeOfficeDoc::Workbook(sheets) = &mut document;
        sheets.truncate(1);
        for sheet in sheets {
            sheet.rows.truncate(25);
            for row in &mut sheet.rows {
                row.truncate(8);
            }
        }
        return Ok(ContentPreview::Workbook(document));
    }
    if crate::preview::is_previewable(&kind) {
        let pdf_path =
            crate::preview::ensure_pdf_path(path, topic.topic_id, &revision, &kind, cache_limit)?;
        let document = mupdf::Document::open(pdf_path.as_path())
            .map_err(|error| anyhow::anyhow!("Could not open PDF preview: {error}"))?;
        let total = document.page_count()?.max(0) as usize;
        let mut pages = Vec::new();
        for index in 0..total.min(INLINE_PDF_INITIAL_PAGES) {
            let page = document.load_page(index as i32)?;
            let bounds = page.bounds()?;
            let aspect = (bounds.y1 - bounds.y0) / (bounds.x1 - bounds.x0).max(1.);
            pages.push((
                crate::preview::render_page_to_gpu_image(&document, index, 1280.)?,
                aspect,
            ));
        }
        anyhow::ensure!(!pages.is_empty(), "This document has no readable pages.");
        return Ok(ContentPreview::Pdf {
            pdf_path,
            pages,
            total,
            loading_more: false,
        });
    }
    anyhow::ensure!(
        std::fs::metadata(path)?.len() <= 2 * 1024 * 1024,
        "Open this file in the viewer for a full preview."
    );
    let text = std::fs::read_to_string(path)?;
    let text = if matches!(kind.as_str(), "HTML" | "HTM") {
        readable_html(&text)
    } else {
        text
    };
    let mut excerpt = text.chars().take(16_000).collect::<String>();
    if excerpt.len() < text.len() {
        excerpt.push_str("\n\n… Open in viewer to read the full document.");
    }
    Ok(ContentPreview::Text(excerpt))
}

impl RustZone {
    pub(crate) fn return_from_content_viewer(&mut self, cx: &mut Context<Self>) {
        let topic = self
            .doc_preview
            .as_ref()
            .map(|preview| preview.topic.topic_id)
            .or_else(|| {
                self.reader
                    .as_ref()
                    .filter(|reader| !reader.is_announcement)
                    .map(|reader| reader.topic.topic_id)
            })
            .or_else(|| {
                self.assignment
                    .as_ref()
                    .and_then(|assignment| assignment.topic.as_ref())
                    .map(|topic| topic.topic_id)
            });
        self.save_reader_scroll();
        self.reader = None;
        self.clear_doc_preview(cx);
        self.assignment = None;
        self.lightbox_image = None;
        self.query.clear();
        self.searching = false;
        if self.course_tab == crate::CourseTab::Content {
            if let Some(topic) = topic {
                let container = self
                    .toc
                    .as_ref()
                    .and_then(|toc| topic_module(&toc.modules, topic));
                if let Some(container) = container {
                    if self.module != Some(container) {
                        self.select_module(Some(container), cx);
                    }
                }
                if let Some(index) = self.content_entries().iter().position(
                    |entry| matches!(entry, Entry::Topic(entry) if entry.topic_id == topic),
                ) {
                    self.content_choose(index, cx);
                }
            }
            self.warm_content_selection(cx);
        }
        cx.notify();
    }

    fn content_entries(&self) -> Vec<Entry> {
        self.toc
            .as_ref()
            .map(|toc| entries_for(toc, self.module, &self.query))
            .unwrap_or_default()
    }

    fn content_columns(&self) -> usize {
        let width = self.viewport_width
            - 56.
            - if self.state.sidebar_open {
                self.state.sidebar_width
            } else {
                0.
            };
        ((width + 12.) / (f32::from(fs(240.)) + 12.))
            .floor()
            .clamp(1., 5.) as usize
    }

    pub(crate) fn content_choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let next = index.min(self.content_entries().len().saturating_sub(1));
        if next != self.content_selected {
            self.content_preview_scroll.set_offset(point(px(0.), px(0.)));
            self.content_preview_zoom = 1.0;
            self.scroll_motion.remove(&crate::scroll::Area::ContentPreview);
        }
        self.content_selected = next;
        self.content_scroll.scroll_to_item(
            if self.state.content_view_mode == ContentViewMode::Cards {
                self.content_selected / self.content_columns()
            } else {
                self.content_selected
            },
        );
        self.warm_content_selection(cx);
        cx.notify();
    }

    pub(crate) fn adjust_content_preview_zoom(&mut self, delta: f32, cx: &mut Context<Self>) {
        let old_zoom = self.content_preview_zoom;
        let new_zoom = if delta == 0.0 {
            1.0
        } else {
            (old_zoom + delta).clamp(0.6, 2.2)
        };
        if (new_zoom - old_zoom).abs() < 1e-4 {
            return;
        }
        self.scroll_motion.remove(&crate::scroll::Area::ContentPreview);
        let scale = new_zoom / old_zoom;
        let cur = self.content_preview_scroll.offset();
        let next_y = (f32::from(cur.y) * scale).min(0.0);
        let next_x = (f32::from(cur.x) * scale).min(0.0);
        self.content_preview_scroll
            .set_offset(point(px(next_x), px(next_y)));
        self.content_preview_zoom = new_zoom;
        self.status = format!("Preview zoom {}%", (new_zoom * 100.0).round() as u32);
        cx.notify();
    }

    fn content_open(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(entry) = self.content_entries().get(index).cloned() {
            if entry.locked() {
                return;
            }
            match entry {
                Entry::Folder { id, .. } => self.select_module(Some(id), cx),
                Entry::Topic(topic) => self.resource(topic, true, cx),
            }
        }
    }

    fn content_up(&mut self, cx: &mut Context<Self>) {
        let previous = self.module;
        let parent = self
            .toc
            .as_ref()
            .and_then(|toc| previous.and_then(|id| module_path(&toc.modules, id)))
            .and_then(|path| path.iter().rev().nth(1).map(|module| module.module_id));
        self.select_module(parent, cx);
        if let Some(index) = self
            .content_entries()
            .iter()
            .position(|entry| matches!(entry, Entry::Folder { id, .. } if Some(*id) == previous))
        {
            self.content_choose(index, cx);
        }
    }

    pub(crate) fn content_browser_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        match key {
            "j" | "down" => self.content_choose(self.content_selected.saturating_add(1), cx),
            "k" | "up" => self.content_choose(self.content_selected.saturating_sub(1), cx),
            "h" | "left" | "backspace" => self.content_up(cx),
            "l" | "right" | "enter" => self.content_open(self.content_selected, cx),
            "d" => {
                if let Some(Entry::Topic(topic)) =
                    self.content_entries().get(self.content_selected).cloned()
                {
                    self.resource(topic, false, cx);
                }
            }
            "y" => self.yank_selected_entry(cx),
            "space" => {
                if let Some(Entry::Topic(topic)) = self.content_entries().get(self.content_selected)
                {
                    self.state.toggle_topic_completed(topic.topic_id);
                    cx.notify();
                }
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn yank_selected_entry(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.content_entries().get(self.content_selected).cloned() else {
            return;
        };
        if entry.locked() {
            self.status = "Item is locked".into();
            cx.notify();
            return;
        }
        let title = self.content_entry_title(&entry);
        match entry {
            Entry::Folder { .. } => {
                cx.write_to_clipboard(ClipboardItem::new_string(title.clone()));
                self.status = format!("Yanked {title}");
                cx.notify();
            }
            Entry::Topic(topic) => {
                if !topic.file() {
                    let url = if topic.url.starts_with("http://")
                        || topic.url.starts_with("https://")
                    {
                        topic.url.clone()
                    } else {
                        format!("https://learningzone.dmu.ac.uk{}", topic.url)
                    };
                    cx.write_to_clipboard(ClipboardItem::new_string(url));
                    self.status = format!("Yanked link · {title}");
                    cx.notify();
                    return;
                }
                let revision = cache::topic_revision(&topic);
                let existing = self
                    .downloads
                    .get_existing(topic.topic_id, &revision)
                    .or_else(|| cache::cached_resource_path_with_manifest(&topic, &self.downloads));
                if let Some(path) = existing {
                    match copy_file_to_clipboard(&path) {
                        Ok(()) => self.status = format!("Yanked {title}"),
                        Err(_) => {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                path.display().to_string(),
                            ));
                            self.status = format!("Yanked path · {title}");
                        }
                    }
                    cx.notify();
                    return;
                }
                let Some(client) = self.client.clone() else {
                    self.status = "Connect to LearningZone to yank this file".into();
                    cx.notify();
                    return;
                };
                self.status = format!("Fetching {title} to yank…");
                cx.notify();
                let topic_id = topic.topic_id;
                let (tx, rx) = async_channel::bounded(1);
                std::thread::spawn(move || {
                    let res = client.download(&topic).and_then(|path| {
                        copy_file_to_clipboard(&path)?;
                        Ok(path)
                    });
                    let _ = tx.send_blocking(res);
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(result) = rx.recv().await {
                        let _ = this.update(cx, |this, cx| {
                            match result {
                                Ok(_path) => {
                                    this.cached_topics.insert(topic_id);
                                    this.status = format!("Yanked {title}");
                                }
                                Err(err) => {
                                    this.status = format!("Could not yank {title}: {err}");
                                }
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
        }
    }

    pub(crate) fn maybe_load_more_inline_pdf(&mut self, cx: &mut Context<Self>) {
        let entries = self.content_entries();
        let selected = self.content_selected.min(entries.len().saturating_sub(1));
        let Some(Entry::Topic(topic)) = entries.get(selected) else {
            return;
        };
        let topic_id = topic.topic_id;
        let should_load = match self.content_previews.get(&topic_id) {
            Some(ContentPreview::Pdf {
                pages,
                total,
                loading_more,
                ..
            }) if !*loading_more && pages.len() < *total => {
                let max_y = f32::from(self.content_preview_scroll.max_offset().height);
                let cur_y = (-f32::from(self.content_preview_scroll.offset().y)).max(0.0);
                max_y <= 0.0 || (max_y - cur_y) <= 750.0
            }
            _ => false,
        };
        if should_load {
            self.load_more_inline_pdf_pages(topic_id, cx);
        }
    }

    pub(crate) fn load_more_inline_pdf_pages(&mut self, topic_id: u64, cx: &mut Context<Self>) {
        let (pdf_path, from, to) = match self.content_previews.get_mut(&topic_id) {
            Some(ContentPreview::Pdf {
                pdf_path,
                pages,
                total,
                loading_more,
            }) => {
                if *loading_more || pages.len() >= *total {
                    return;
                }
                *loading_more = true;
                let from = pages.len();
                let to = (from + INLINE_PDF_CHUNK_PAGES).min(*total);
                (pdf_path.clone(), from, to)
            }
            _ => return,
        };
        cx.notify();
        let generation = self.generation;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let result: anyhow::Result<Vec<(Arc<RenderImage>, f32)>> = (|| {
                let document = mupdf::Document::open(pdf_path.as_path())?;
                let mut batch = Vec::with_capacity(to.saturating_sub(from));
                for index in from..to {
                    let page = document.load_page(index as i32)?;
                    let bounds = page.bounds()?;
                    let aspect = (bounds.y1 - bounds.y0) / (bounds.x1 - bounds.x0).max(1.);
                    batch.push((
                        crate::preview::render_page_to_gpu_image(&document, index, 1280.)?,
                        aspect,
                    ));
                }
                Ok(batch)
            })();
            let _ = tx.send_blocking(result);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation != generation {
                        return;
                    }
                    if let Some(ContentPreview::Pdf {
                        pages,
                        loading_more,
                        ..
                    }) = this.content_previews.get_mut(&topic_id)
                    {
                        *loading_more = false;
                        if let Ok(batch) = result
                            && pages.len() == from
                        {
                            pages.extend(batch);
                        }
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn warm_content_selection(&mut self, cx: &mut Context<Self>) {
        if self.state.content_view_mode != ContentViewMode::Tree
            || self.course_tab != crate::CourseTab::Content
            || self.reader.is_some()
            || self.doc_preview.is_some()
            || self.assignment.is_some()
        {
            return;
        }
        let Some(Entry::Topic(topic)) = self.content_entries().get(self.content_selected).cloned()
        else {
            return;
        };
        if topic.is_locked
            || self.content_previews.contains_key(&topic.topic_id)
            || self.content_preview_pending.contains(&topic.topic_id)
            || !(crate::preview::is_previewable(&topic.kind())
                || matches!(
                    topic.kind().as_str(),
                    "HTML" | "HTM" | "TXT" | "MD" | "RS" | "GO" | "PY" | "JSON" | "CSV"
                ))
        {
            return;
        }
        let cached = cache::cached_resource_path_with_manifest(&topic, &self.downloads);
        let client = self.client.clone();
        if client.is_none() && cached.is_none() {
            return;
        }
        let id = topic.topic_id;
        self.content_preview_pending.insert(id);
        let generation = self.generation;
        let cache_limit = self.state.preview_cache_limit_mb;
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<ContentPreview> {
                let path = if let Some(path) = cached {
                    path
                } else {
                    client.unwrap().download(&topic)?
                };
                load_document_preview(&path, &topic, cache_limit)
            })()
            .map_err(|error| error.to_string());
            let _ = tx.send_blocking(result);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.generation != generation {
                        return;
                    }
                    this.content_preview_pending.remove(&id);
                    let active =
                        this.content_entries()
                            .get(this.content_selected)
                            .and_then(|entry| match entry {
                                Entry::Topic(topic) => Some(topic.topic_id),
                                _ => None,
                            });
                    if this.content_previews.len() >= 1 {
                        let victims: Vec<u64> = this
                            .content_previews
                            .keys()
                            .copied()
                            .filter(|cached| *cached != id && Some(*cached) != active)
                            .collect();
                        let mut dropped = Vec::new();
                        for victim in victims {
                            if let Some(ContentPreview::Pdf { pages, .. }) =
                                this.content_previews.remove(&victim)
                            {
                                dropped.extend(pages.into_iter().map(|(img, _)| img));
                            }
                        }
                        this.drop_gpu_images(dropped, cx);
                    }
                    if let Some(ContentPreview::Pdf { pages, .. }) = this
                        .content_previews
                        .insert(id, result.unwrap_or_else(ContentPreview::Error))
                    {
                        this.drop_gpu_images(pages.into_iter().map(|(img, _)| img).collect(), cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn content_entry_title(&self, entry: &Entry) -> String {
        match entry {
            Entry::Topic(topic) => self.resource_display_title(&ResourceRow {
                topic: topic.clone(),
                title: topic.title.clone().into(),
                folder: "".into(),
                kind: topic.kind().into(),
                is_cached: self.cached_topics.contains(&topic.topic_id),
            }),
            _ => entry.title().to_owned(),
        }
    }

    fn content_item(
        &self,
        index: usize,
        entry: &Entry,
        cards: bool,
        tree: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (name, color) = entry.appearance();
        let title = self.content_entry_title(entry);
        let full_title = entry.title().to_owned();
        let selected = self.content_selected == index;
        let mut item = div()
            .id(("content-entry", index))
            .min_w_0()
            .flex_shrink_0()
            .px_3()
            .py_3()
            .cursor_pointer()
            .rounded(r_md())
            .when(selected, |item| item.bg(tint(palette().accent, 0x16)))
            .hover(|item| item.bg(tint(palette().foreground, 0x09)))
            .tooltip(move |_, cx| cx.new(|_| Hint(full_title.clone().into())).into())
            .when(entry.locked(), |item| item.opacity(0.5))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if !tree || event.click_count() >= 2 {
                    this.content_open(index, cx);
                } else {
                    this.content_choose(index, cx);
                }
            }));
        if cards {
            item = item
                .flex_1()
                .h(px(104.) + fs(20.) * 3.)
                .border_1()
                .border_color(tint(palette().foreground, 0x12))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(icon(name).size(px(26.)).text_color(rgb(color)))
                        .child(caption(entry.detail())),
                )
                .child(
                    div()
                        .h(fs(20.) * 3.)
                        .flex_shrink_0()
                        .text_size(fs(13.))
                        .line_height(fs(20.))
                        .whitespace_normal()
                        .line_clamp(3)
                        .child(title),
                );
        } else {
            item = item
                .w_full()
                .min_h(px(44.))
                .flex()
                .items_center()
                .gap_3()
                .child(icon(name).size(px(19.)).text_color(rgb(color)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(fs(13.))
                        .truncate()
                        .child(title),
                )
                .when(!tree, |item| item.child(caption(entry.detail())));
        }
        if let Entry::Topic(topic) = entry {
            let done = topic.is_completed();
            if done || cards {
                item = item.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(done, |el| {
                            el.child(
                                div()
                                    .size(px(24.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        icon("check")
                                            .size(px(14.))
                                            .text_color(rgb(palette().green)),
                                    ),
                            )
                        })
                        .when(cards, |footer| {
                            footer.child(caption(if done { "Completed" } else { "Unread" }))
                        }),
                );
            }
        } else {
            item = item.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(cards, |footer| footer.child(caption("Open folder")))
                    .child(
                        icon_button(("content-enter", index), "chevron", "Open folder · L")
                            .size(px(24.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.content_open(index, cx);
                            })),
                    ),
            );
        }
        item.into_any_element()
    }

    fn content_preview(&self, entries: &[Entry], cx: &mut Context<Self>) -> AnyElement {
        let selected = self.content_selected.min(entries.len().saturating_sub(1));
        let is_pdf_preview = entries.get(selected).is_some_and(|entry| {
            matches!(entry, Entry::Topic(topic) if matches!(
                self.content_previews.get(&topic.topic_id),
                Some(ContentPreview::Pdf { .. })
            ))
        });
        let mut preview = div()
            .id("content-preview")
            .track_scroll(&self.content_preview_scroll)
            .size_full()
            .overflow_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .px_3()
            .pb_6();
        let Some(entry) = entries.get(selected) else {
            return self
                .smooth_surface(
                    crate::scroll::Area::ContentPreview,
                    preview.child(caption("Select an item to preview.")),
                    cx,
                )
                .into_any_element();
        };
        if !is_pdf_preview {
            let (name, color) = entry.appearance();
            preview = preview
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(icon(name).size(px(26.)).text_color(rgb(color)))
                        .child(caption(entry.detail()))
                        .child(div().flex_1())
                        .child(
                            icon_button("content-preview-open", "open", "Open full viewer · Enter")
                                .when(entry.locked(), |action| action.opacity(0.4))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.content_open(selected, cx)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(fs(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .whitespace_normal()
                        .child(self.content_entry_title(entry)),
                );
        }
        match entry {
            Entry::Folder { id, .. } => {
                if let Some(module) = self
                    .toc
                    .as_ref()
                    .and_then(|toc| toc.modules.iter().find_map(|module| module.find(*id)))
                {
                    let description = if module.description.text.trim().is_empty() {
                        readable_html(&module.description.html)
                    } else {
                        module.description.text.clone()
                    };
                    if !description.trim().is_empty() {
                        preview = preview.child(
                            div()
                                .flex_shrink_0()
                                .text_size(fs(12.))
                                .line_height(fs(20.))
                                .whitespace_normal()
                                .child(description),
                        );
                    }
                    for title in module
                        .modules
                        .iter()
                        .map(|child| child.title.as_str())
                        .chain(module.topics.iter().map(|topic| topic.title.as_str()))
                        .take(12)
                    {
                        preview = preview.child(
                            div()
                                .flex_shrink_0()
                                .text_size(fs(11.))
                                .text_color(rgb(palette().muted))
                                .whitespace_normal()
                                .child(title.to_owned()),
                        );
                    }
                }
            }
            Entry::Topic(topic) => {
                if let Some(document) = self.content_previews.get(&topic.topic_id) {
                    match document {
                        ContentPreview::Text(text) => {
                            preview = preview.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(fs(12.))
                                    .line_height(fs(20.))
                                    .whitespace_normal()
                                    .child(text.clone()),
                            );
                        }
                        ContentPreview::Error(error) => {
                            preview = preview.child(caption(error.clone()));
                        }
                        ContentPreview::Pdf {
                            pages,
                            total,
                            loading_more,
                            ..
                        } => {
                            let (_, width) = browser_dimensions(
                                self.viewport_width,
                                self.module.is_some()
                                    && self.state.sidebar_open
                                    && self.viewport_width >= 900.,
                            );
                            let base_width = (width - 36.).max(160.);
                            let page_width = (base_width * self.content_preview_zoom).max(160.);
                            for (image, aspect) in pages.iter() {
                                preview = preview.child(
                                    div()
                                        .w(px(page_width))
                                        .h(px(page_width * aspect))
                                        .flex_shrink_0()
                                        .rounded(px(2.))
                                        .overflow_hidden()
                                        .bg(rgb(0xffffff))
                                        .child(img(image.clone()).w_full().h_full()),
                                );
                            }
                            if *loading_more {
                                preview = preview.child(
                                    div()
                                        .w_full()
                                        .py_2()
                                        .flex()
                                        .justify_center()
                                        .child(caption("Loading more pages…")),
                                );
                            } else if *total > pages.len() {
                                let tid = topic.topic_id;
                                preview = preview.child(
                                    div()
                                        .w_full()
                                        .py_2()
                                        .flex()
                                        .justify_center()
                                        .child(
                                            div()
                                                .id(("inline-pdf-more", tid))
                                                .px_3()
                                                .py(px(4.))
                                                .rounded(crate::ui::r_sm())
                                                .bg(rgb(palette().raised))
                                                .border_1()
                                                .border_color(crate::ui::divider_color())
                                                .cursor_pointer()
                                                .text_size(fs(11.))
                                                .text_color(rgb(palette().muted))
                                                .hover(|s| {
                                                    s.text_color(rgb(palette().foreground))
                                                        .border_color(tint(palette().accent, 0x88))
                                                })
                                                .child("Load more pages")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.load_more_inline_pdf_pages(tid, cx);
                                                })),
                                        ),
                                );
                            }
                        }
                        ContentPreview::Workbook(crate::office::NativeOfficeDoc::Workbook(
                            sheets,
                        )) => {
                            for sheet in sheets {
                                preview = preview.child(caption(sheet.name.clone()));
                                let columns = sheet.rows.iter().map(Vec::len).max().unwrap_or(1);
                                let mut table =
                                    div().w(px(columns as f32 * 120.)).flex().flex_col();
                                for (row_index, cells) in sheet.rows.iter().enumerate() {
                                    let mut row = div()
                                        .w_full()
                                        .flex()
                                        .border_b_1()
                                        .border_color(crate::ui::divider_color());
                                    for column in 0..columns {
                                        row = row.child(
                                            div()
                                                .w(px(120.))
                                                .flex_shrink_0()
                                                .px_2()
                                                .py_2()
                                                .text_size(fs(11.))
                                                .when(row_index == 0, |cell| {
                                                    cell.font_weight(FontWeight::SEMIBOLD)
                                                })
                                                .truncate()
                                                .child(
                                                    cells.get(column).cloned().unwrap_or_default(),
                                                ),
                                        );
                                    }
                                    table = table.child(row);
                                }
                                preview = preview
                                    .child(
                                        div()
                                            .id("content-sheet-preview")
                                            .w_full()
                                            .min_w_0()
                                            .flex_shrink_0()
                                            .overflow_x_scroll()
                                            .child(table),
                                    )
                                    .child(caption(
                                        "First worksheet · up to 25 rows and 8 columns",
                                    ));
                            }
                        }
                    }
                } else if self.content_preview_pending.contains(&topic.topic_id) {
                    preview = preview.child(caption("Loading preview…"));
                } else {
                    preview = preview.child(caption(if entry.locked() {
                        "This item is locked."
                    } else {
                        "Open to read this document in the full viewer."
                    }));
                }
                if !is_pdf_preview
                    && let Some(date) = topic.last_modified_date.as_deref()
                {
                    preview = preview.child(caption(format!(
                        "Modified {}",
                        crate::api::format_iso_short(date)
                    )));
                }
            }
        }
        let zoom_view = cx.entity().downgrade();
        let viewport = div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .child(preview)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        window.on_mouse_event(
                            move |ev: &ScrollWheelEvent, phase, window, cx| {
                                if phase != DispatchPhase::Capture
                                    || !bounds.contains(&ev.position)
                                {
                                    return;
                                }
                                if !ev.modifiers.control {
                                    let _ = zoom_view.update(cx, |this, cx| {
                                        this.maybe_load_more_inline_pdf(cx);
                                    });
                                    return;
                                }
                                let dy: f32 = ev.delta.pixel_delta(px(20.)).y.into();
                                if dy.abs() > 0.5 {
                                    let step = if dy > 0.0 { 0.12 } else { -0.12 };
                                    let _ = zoom_view.update(cx, |this, cx| {
                                        this.adjust_content_preview_zoom(step, cx);
                                    });
                                }
                                window.prevent_default();
                                cx.stop_propagation();
                            },
                        );
                    },
                )
                .absolute()
                .inset_0(),
            );
        self.smooth_surface(crate::scroll::Area::ContentPreview, viewport, cx)
            .into_any_element()
    }

    pub(super) fn course_content_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.state.content_view_mode;
        let parents_visible =
            self.module.is_some() && self.state.sidebar_open && self.viewport_width >= 900.;
        let (parent_width, preview_width) =
            browser_dimensions(self.viewport_width, parents_visible);
        let mut switcher = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1()
            .flex_wrap();
        for (mode, name, label) in [
            (ContentViewMode::Overview, "book", "Overview"),
            (ContentViewMode::List, "list", "List"),
            (ContentViewMode::Cards, "grid", "Cards"),
            (ContentViewMode::Tree, "columns", "Tree"),
        ] {
            let active = self.state.content_view_mode == mode;
            switcher = switcher.child(
                crate::ui::button_icon(("content-view", mode as usize), name, label)
                    .px_2()
                    .py(px(5.))
                    .bg(if active {
                        tint(palette().accent, 0x18)
                    } else {
                        tint(palette().foreground, 0)
                    })
                    .border_color(tint(palette().foreground, 0))
                    .text_color(rgb(if active {
                        palette().accent
                    } else {
                        palette().muted
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.content_view_mode = mode;
                        this.state.save();
                        if mode == ContentViewMode::Overview && this.module.is_none() {
                            let first = this
                                .toc
                                .as_ref()
                                .and_then(|toc| toc.modules.first())
                                .map(|module| module.module_id);
                            this.select_module(first, cx);
                        }
                        this.content_scroll.set_offset(point(px(0.), px(0.)));
                        this.content_choose(0, cx);
                    })),
            );
        }
        let mut crumbs = div()
            .id("content-path")
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .child(
                icon_button("content-up", "back", "Parent folder · H")
                    .size(px(28.))
                    .on_click(cx.listener(|this, _, _, cx| this.content_up(cx))),
            )
            .child(
                icon_button("content-root", "folder_open", "Course root")
                    .size(px(28.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let root = if this.state.content_view_mode == ContentViewMode::Overview {
                            this.toc
                                .as_ref()
                                .and_then(|toc| toc.modules.first())
                                .map(|module| module.module_id)
                        } else {
                            None
                        };
                        this.select_module(root, cx);
                    })),
            );
        if let Some(path) = self
            .toc
            .as_ref()
            .and_then(|toc| self.module.and_then(|id| module_path(&toc.modules, id)))
        {
            for module in path {
                let id = module.module_id;
                crumbs = crumbs
                    .child(
                        icon("chevron")
                            .size(px(10.))
                            .text_color(rgb(palette().muted)),
                    )
                    .child(
                        div()
                            .id(("content-crumb", id))
                            .flex_shrink_0()
                            .px_2()
                            .py_2()
                            .text_size(fs(11.))
                            .cursor_pointer()
                            .child(module.title.clone())
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.select_module(Some(id), cx)),
                            ),
                    );
            }
        }
        let toolbar = div()
            .flex_shrink_0()
            .pb_3()
            .border_b_1()
            .border_color(crate::ui::divider_color())
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .mb_3()
            .child(crumbs)
            .child(switcher);
        let body = if mode == ContentViewMode::Overview {
            self.course_content_overview(cx)
        } else {
            let entries = self.content_entries();
            let mut list = div()
                .id("content-items")
                .track_scroll(&self.content_scroll)
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .pb_6();
            if entries.is_empty() {
                list = list.child(div().py_5().child(caption(if self.query.is_empty() {
                    "This folder is empty."
                } else {
                    "No matching items."
                })));
            }
            if mode == ContentViewMode::Cards {
                let cols = self.content_columns();
                for (row, chunk) in entries.chunks(cols).enumerate() {
                    let mut tiles = div().w_full().flex_shrink_0().flex().gap_3().mb_3();
                    for (col, entry) in chunk.iter().enumerate() {
                        tiles = tiles.child(self.content_item(
                            row * cols + col,
                            entry,
                            true,
                            false,
                            cx,
                        ));
                    }
                    for _ in chunk.len()..cols {
                        tiles = tiles.child(div().flex_1());
                    }
                    list = list.child(tiles);
                }
            } else {
                for (ix, entry) in entries.iter().enumerate() {
                    list = list.child(self.content_item(
                        ix,
                        entry,
                        false,
                        mode == ContentViewMode::Tree,
                        cx,
                    ));
                }
            }
            if mode == ContentViewMode::Tree {
                let mut parents = div()
                    .id("content-parents")
                    .w(px(parent_width))
                    .flex_shrink_0()
                    .min_h_0()
                    .h_full()
                    .pr_3()
                    .border_r_1()
                    .border_color(crate::ui::divider_color())
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_2()
                            .pb_2()
                            .mb_1()
                            .border_b_1()
                            .border_color(crate::ui::divider_subtle())
                            .child(caption("Parent folder")),
                    );
                let parent_id = self
                    .toc
                    .as_ref()
                    .and_then(|toc| self.module.and_then(|id| module_path(&toc.modules, id)))
                    .and_then(|path| path.iter().rev().nth(1).map(|parent| parent.module_id));
                if let Some(toc) = &self.toc {
                    for (ix, entry) in entries_for(toc, parent_id, "").into_iter().enumerate() {
                        let selected =
                            matches!(&entry, Entry::Folder { id, .. } if self.module == Some(*id));
                        let (name, color) = entry.appearance();
                        let title = entry.title().to_owned();
                        parents = parents.child(
                            div()
                                .id(("content-parent", ix))
                                .flex_shrink_0()
                                .px_2()
                                .py_3()
                                .cursor_pointer()
                                .flex()
                                .items_start()
                                .gap_2()
                                .when(selected, |row| row.bg(tint(palette().accent, 0x16)))
                                .hover(|row| row.bg(tint(palette().foreground, 0x08)))
                                .child(icon(name).size(px(15.)).text_color(rgb(color)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(fs(12.))
                                        .line_height(fs(18.))
                                        .whitespace_normal()
                                        .line_clamp(2)
                                        .child(title),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if entry.locked() {
                                        return;
                                    }
                                    match &entry {
                                        Entry::Folder { id, .. } => {
                                            this.select_module(Some(*id), cx)
                                        }
                                        Entry::Topic(topic) => {
                                            this.resource(topic.clone(), true, cx)
                                        }
                                    }
                                })),
                        );
                    }
                }
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .flex()
                            .gap_3()
                            .when(parents_visible, |browser| browser.child(parents))
                            .child(list)
                            .child(
                                div()
                                    .w(px(preview_width))
                                    .min_w_0()
                                    .min_h_0()
                                    .h_full()
                                    .flex_shrink_0()
                                    .pl_3()
                                    .border_l_1()
                                    .border_color(crate::ui::divider_color())
                                    .flex()
                                    .flex_col()
                                    .child({
                                        let selected =
                                            self.content_selected.min(entries.len().saturating_sub(1));
                                        let pdf_page_badge = entries
                                            .get(selected)
                                            .and_then(|entry| match entry {
                                                Entry::Topic(t) => {
                                                    self.content_previews.get(&t.topic_id)
                                                }
                                                _ => None,
                                            })
                                            .and_then(|doc| match doc {
                                                ContentPreview::Pdf { pages, total, .. }
                                                    if !pages.is_empty() =>
                                                {
                                                    let base_width = (preview_width - 36.).max(160.);
                                                    let page_width =
                                                        (base_width * self.content_preview_zoom)
                                                            .max(160.);
                                                    let scroll_y = (-f32::from(
                                                        self.content_preview_scroll.offset().y,
                                                    ))
                                                    .max(0.0)
                                                        + 80.0;
                                                    let mut acc = 0.0f32;
                                                    let mut cur = pages.len();
                                                    for (i, (_, aspect)) in
                                                        pages.iter().enumerate()
                                                    {
                                                        acc += page_width * aspect + 12.0;
                                                        if scroll_y < acc {
                                                            cur = i + 1;
                                                            break;
                                                        }
                                                    }
                                                    Some((cur.min(*total), *total))
                                                }
                                                _ => None,
                                            });
                                        div()
                                            .px_3()
                                            .pb_2()
                                            .mb_2()
                                            .border_b_1()
                                            .border_color(crate::ui::divider_subtle())
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(caption("Preview"))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .when(
                                                        (self.content_preview_zoom - 1.0).abs()
                                                            > 1e-3,
                                                        |badges| {
                                                            badges.child(
                                                                div()
                                                                    .id("content-preview-zoom-reset")
                                                                    .px_2()
                                                                    .py(px(1.))
                                                                    .rounded(crate::ui::r_sm())
                                                                    .bg(rgb(palette().raised))
                                                                    .cursor_pointer()
                                                                    .text_size(fs(11.))
                                                                    .text_color(rgb(
                                                                        palette().accent,
                                                                    ))
                                                                    .child(format!(
                                                                        "{}%",
                                                                        (self.content_preview_zoom
                                                                            * 100.0)
                                                                            .round()
                                                                            as u32
                                                                    ))
                                                                    .on_click(cx.listener(
                                                                        |this, _, _, cx| {
                                                                            this.adjust_content_preview_zoom(
                                                                                0.0, cx,
                                                                            );
                                                                        },
                                                                    )),
                                                            )
                                                        },
                                                    )
                                                    .when_some(
                                                        pdf_page_badge,
                                                        |badges, (cur, total)| {
                                                            badges.child(
                                                                div()
                                                                    .px_2()
                                                                    .py(px(1.))
                                                                    .rounded(crate::ui::r_sm())
                                                                    .bg(rgb(palette().raised))
                                                                    .text_size(fs(11.))
                                                                    .font_weight(
                                                                        FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(rgb(
                                                                        palette().foreground,
                                                                    ))
                                                                    .child(format!(
                                                                        "Page {cur} / {total}"
                                                                    )),
                                                            )
                                                        },
                                                    ),
                                            )
                                    })
                                    .child(self.content_preview(&entries, cx)),
                            ),
                    )
                    .child({
                        let selected = self.content_selected.min(entries.len().saturating_sub(1));
                        let mut left = div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0();
                        let mut right = div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0();

                        // Position pill
                        left = left.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded(crate::ui::r_sm())
                                .bg(rgb(palette().raised))
                                .text_size(fs(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(palette().foreground))
                                .child(if entries.is_empty() {
                                    "0 / 0".to_owned()
                                } else {
                                    format!("{} / {}", selected + 1, entries.len())
                                }),
                        );

                        if let Some(entry) = entries.get(selected) {
                            let (_, color) = entry.appearance();
                            match entry {
                                Entry::Folder {
                                    id, count, locked, ..
                                } => {
                                    left = left
                                        .child(crate::ui::pill("FOLDER", color))
                                        .child(crate::ui::v_divider(12.))
                                        .child(caption(format!(
                                            "{count} item{}",
                                            if *count == 1 { "" } else { "s" }
                                        )));
                                    if let Some((done, total)) = self
                                        .toc
                                        .as_ref()
                                        .and_then(|toc| toc.modules.iter().find_map(|m| m.find(*id)))
                                        .map(crate::api::Module::completion)
                                        .filter(|(_, total)| *total > 0)
                                    {
                                        right = right.child(crate::ui::pill(
                                            format!("{done} / {total} complete"),
                                            if done == total {
                                                palette().green
                                            } else {
                                                palette().accent
                                            },
                                        ));
                                    }
                                    if *locked {
                                        right = right.child(crate::ui::pill("Locked", palette().muted));
                                    }
                                }
                                Entry::Topic(topic) => {
                                    let kind = topic.kind();
                                    left = left.child(crate::ui::pill(kind, color));

                                    let revision = cache::topic_revision(topic);
                                    let local_path = self
                                        .downloads
                                        .get_existing(topic.topic_id, &revision)
                                        .or_else(|| {
                                            cache::cached_resource_path_with_manifest(
                                                topic,
                                                &self.downloads,
                                            )
                                        });
                                    if let Some(size) = local_path
                                        .as_deref()
                                        .and_then(|p| std::fs::metadata(p).ok())
                                        .map(|m| m.len())
                                    {
                                        left = left
                                            .child(crate::ui::v_divider(12.))
                                            .child(caption(cache::format_bytes(size)));
                                    }
                                    if let Some(ContentPreview::Pdf { total, .. }) =
                                        self.content_previews.get(&topic.topic_id)
                                    {
                                        left = left
                                            .child(crate::ui::v_divider(12.))
                                            .child(caption(format!(
                                                "{total} page{}",
                                                if *total == 1 { "" } else { "s" }
                                            )));
                                    }

                                    if let Some(date) = topic.last_modified_date.as_deref() {
                                        right = right.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    icon("clock")
                                                        .size(px(12.))
                                                        .text_color(rgb(palette().muted)),
                                                )
                                                .child(caption(crate::api::format_iso_short(date))),
                                        );
                                    }
                                    if local_path.is_some() {
                                        right = right.child(crate::ui::pill("Cached", palette().blue));
                                    }
                                    if topic.is_completed() {
                                        right = right.child(crate::ui::pill("Done", palette().green));
                                    }
                                    if topic.is_locked {
                                        right = right.child(crate::ui::pill("Locked", palette().muted));
                                    }
                                }
                            }
                        }

                        let show_status = self.status.starts_with("Yanked")
                            || self.status.starts_with("Fetching")
                            || self.status.starts_with("Could not yank")
                            || self.status.starts_with("Preview zoom");
                        if show_status {
                            left = left
                                .child(crate::ui::v_divider(12.))
                                .child(
                                    div()
                                        .text_size(fs(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(palette().accent))
                                        .truncate()
                                        .child(self.status.clone()),
                                );
                        }

                        div()
                            .flex_shrink_0()
                            .pt_2()
                            .pb_1()
                            .border_t_1()
                            .border_color(crate::ui::divider_color())
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(left)
                            .child(right)
                    })
                    .into_any_element()
            } else {
                list.into_any_element()
            }
        };
        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(body)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Entry, browser_dimensions, entries_for, load_document_preview, module_path, readable_html,
        topic_module,
    };
    use crate::{
        api::Toc,
        cache::{self, ContentViewMode},
    };
    fn toc() -> Toc {
        serde_json::from_value(serde_json::json!({"Modules":[{"ModuleId":1,"Title":"Weeks","IsLocked":true,
            "Modules":[{"ModuleId":2,"Title":"Week 1","Topics":[{"TopicId":3,"Title":"Worksheet","TypeIdentifier":"File","Url":"/content/lab.txt"}]}]}]})).unwrap()
    }
    #[test]
    fn preview_columns_scale_up_without_squeezing_the_file_list() {
        for (width, parents) in [(800., false), (952., true), (1274., true), (2554., true)] {
            let (parent, preview) = browser_dimensions(width, parents);
            assert!(width - 56. - parent - preview - 24. >= 319.);
        }
        assert!(browser_dimensions(2554., true).1 >= 1000.);
        assert_eq!(topic_module(&toc().modules, 3), Some(2));
        assert_eq!(topic_module(&toc().modules, 999), None);
    }

    #[test]
    fn pdf_preview_renders_pages_and_limits_the_inline_sample() {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R 9 0 R] /Count 4 >>".to_owned(),
        ];
        for index in 0..4 {
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << /Font << /F1 11 0 R >> >> /Contents {} 0 R >>", 4 + index * 2));
            let stream = format!(
                "BT /F1 18 Tf 20 350 Td (Preview page {}) Tj ET\n",
                index + 1
            );
            objects.push(format!(
                "<< /Length {} >>\nstream\n{}endstream",
                stream.len(),
                stream
            ));
        }
        objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
        let mut pdf = "%PDF-1.4\n".to_owned();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", index + 1, object));
        }
        let xref = pdf.len();
        pdf.push_str(&format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        ));
        for offset in offsets {
            pdf.push_str(&format!("{offset:010} 00000 n \n"));
        }
        pdf.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        ));
        let path = std::env::temp_dir().join(format!(
            "rustzone-inline-preview-{}.pdf",
            std::process::id()
        ));
        std::fs::write(&path, pdf).unwrap();
        let topic = serde_json::from_value(serde_json::json!({"TopicId":77,"Title":"Preview","TypeIdentifier":"File","Url":"/content/preview.pdf"})).unwrap();
        let result = load_document_preview(&path, &topic, 0);
        let _ = std::fs::remove_file(path);
        match result.unwrap() {
            crate::ContentPreview::Pdf { pages, total, .. } => {
                assert_eq!(total, 4);
                assert_eq!(pages.len(), 3);
                assert!((pages[0].1 - 4. / 3.).abs() < 0.001);
            }
            _ => panic!("expected rendered PDF preview"),
        }
    }

    #[test]
    fn html_previews_show_content_instead_of_scripts_and_styles() {
        let text = readable_html(
            "<html><head><style>body { color: red; }</style><script>document.addEventListener('test', () => {});</script></head><body><h1>Welcome</h1><p>Read &amp; learn.</p></body></html>",
        );
        assert!(text.contains("Welcome"));
        assert!(text.contains("Read & learn."));
        assert!(!text.contains("addEventListener"));
        assert!(!text.contains("color: red"));
    }
    #[test]
    fn browser_resolves_nested_parents_and_inherited_locks() {
        let toc = toc();
        let path = module_path(&toc.modules, 2).unwrap();
        assert_eq!(
            path.iter()
                .map(|module| module.module_id)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
        let entries = entries_for(&toc, Some(2), "work");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title(), "Worksheet");
        assert!(entries[0].locked());
        assert!(entries_for(&toc, Some(2), "missing").is_empty());
        assert!(module_path(&toc.modules, 999).is_none());
    }
    #[test]
    fn root_and_persisted_view_modes_are_supported() {
        let toc = toc();
        assert!(matches!(
            &entries_for(&toc, None, "")[0],
            Entry::Folder { id: 1, .. }
        ));
        let old: cache::AppState = serde_json::from_str("{}").unwrap();
        assert_eq!(old.content_view_mode, ContentViewMode::Tree);
        let mut state = old;
        state.content_view_mode = ContentViewMode::Tree;
        let saved = serde_json::to_string(&state).unwrap();
        assert_eq!(
            serde_json::from_str::<cache::AppState>(&saved)
                .unwrap()
                .content_view_mode,
            ContentViewMode::Tree
        );
    }
}
