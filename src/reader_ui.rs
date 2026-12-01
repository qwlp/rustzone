use crate::{
    RustZone,
    api::{BASE, Topic},
    cache,
    reader::{Block, Document, Span},
    theme::palette,
    ui::{Hint, caption, fs, icon, icon_button, r_lg, r_md, r_sm, tint},
};
use gpui::{div, img, prelude::*, px, rgb, *};
use std::{path::PathBuf, sync::Arc, time::Duration};
use url::Url;

pub struct Reader {
    pub topic: Arc<Topic>,
    pub document: Option<Arc<Document>>,
    pub list: ListState,
    pub loading: bool,
    pub outline: bool,
    pub error: Option<String>,
    pub is_announcement: bool,
    pub copied_block: Option<usize>,
    match_index: usize,
    last_query: String,
}

enum Loaded {
    Page(Arc<Document>),
    Image(String, PathBuf),
    Error(String),
}

impl RustZone {
    pub fn save_reader_scroll(&mut self) {
        if let Some(reader) = &self.reader
            && !reader.is_announcement
        {
            let top = reader.list.logical_scroll_top().item_ix;
            self.state.remember_scroll(reader.topic.topic_id, top);
        }
    }

    pub fn close_reader(&mut self, cx: &mut Context<Self>) {
        self.return_from_content_viewer(cx);
    }

    pub fn read_announcement(
        &mut self,
        title: String,
        html: String,
        url: String,
        cx: &mut Context<Self>,
    ) {
        self.save_reader_scroll();
        self.scroll_motion.clear();
        let base = Url::parse(BASE)
            .and_then(|b| b.join(&url))
            .unwrap_or_else(|_| Url::parse(BASE).unwrap());
        let document = Arc::new(Document::parse(&html, base));
        let count = document.blocks.len();
        let topic = Arc::new(Topic {
            topic_id: 0,
            title,
            url,
            type_identifier: "Announcement".into(),
            is_locked: false,
            last_modified_date: None,
            tool_item_id: None,
            activity_type: None,
            unread: None,
        });
        let images: Vec<String> = document
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Image { url, .. } => Some(url.clone()),
                _ => None,
            })
            .collect();
        self.reader = Some(Reader {
            topic,
            document: Some(document),
            list: ListState::new(count, ListAlignment::Top, px(250.)),
            loading: false,
            outline: false,
            error: None,
            is_announcement: true,
            copied_block: None,
            match_index: 0,
            last_query: String::new(),
        });
        self.navigation += 1;
        self.query.clear();
        self.searching = false;
        if let Some(client) = self.client.clone()
            && !images.is_empty()
        {
            self.fetch_reader_images(client, images, cx);
        }
        cx.notify();
    }

    pub fn read_page(&mut self, topic: Arc<Topic>, cx: &mut Context<Self>) {
        self.read_page_inner(topic, true, cx);
    }

    pub fn read_page_inner(
        &mut self,
        topic: Arc<Topic>,
        record_history: bool,
        cx: &mut Context<Self>,
    ) {
        self.save_reader_scroll();
        if record_history
            && let Some(prev) = self.reader.as_ref().filter(|r| !r.is_announcement)
            && prev.topic.topic_id != topic.topic_id
        {
            self.reader_history.push(Arc::clone(&prev.topic));
            if self.reader_history.len() > 50 {
                self.reader_history.remove(0);
            }
            self.reader_forward.clear();
        }
        self.scroll_motion.clear();
        self.lightbox_image = None;
        if let Some(course) = &self.course {
            self.state.record_recent(cache::RecentTopic {
                course_id: course.id,
                course_title: course.title().to_owned(),
                topic_id: topic.topic_id,
                title: topic.title.clone(),
                kind: topic.kind(),
            });
            self.state.mark_topic_completed(topic.topic_id);
            self.new_topics.remove(&topic.topic_id);
        }
        let key = format!(
            "{}:{}",
            topic.url,
            topic.last_modified_date.as_deref().unwrap_or("")
        );
        let cached = self.page_cache.get(&key).cloned();
        let count = cached.as_ref().map_or(0, |d| d.blocks.len());
        let saved_top = self.state.page_scroll.get(&topic.topic_id).copied();
        let list = ListState::new(count, ListAlignment::Top, px(250.));
        if count > 0
            && let Some(ix) = saved_top
            && ix < count
        {
            list.scroll_to_reveal_item(ix);
        }
        self.reader = Some(Reader {
            topic: Arc::clone(&topic),
            document: cached,
            list,
            loading: count == 0,
            outline: false,
            error: None,
            is_announcement: false,
            copied_block: None,
            match_index: 0,
            last_query: String::new(),
        });
        self.navigation += 1;
        let filtered = !self.query.is_empty();
        self.query.clear();
        if filtered {
            self.rebuild_rows();
        }
        self.searching = false;
        self.error = None;
        if count > 0 {
            cx.notify();
            return;
        }
        let offline_path = cache::cached_resource_path_with_manifest(&topic, &self.downloads);
        let client = self.client.clone();
        if client.is_none() && offline_path.is_none() {
            if let Some(reader) = &mut self.reader {
                reader.loading = false;
                reader.error =
                    Some("Offline: this page has not been downloaded yet.".into());
            }
            cx.notify();
            return;
        }
        self.status = "Loading page…".into();
        let generation = self.generation;
        let id = topic.topic_id;
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let path = if let Some(client) = &client {
                    client.download(&topic)?
                } else {
                    offline_path.ok_or_else(|| anyhow::anyhow!("Offline cache miss"))?
                };
                anyhow::ensure!(
                    std::fs::metadata(&path)?.len() <= 10 * 1024 * 1024,
                    "This page is too large for the reader. Open the original page instead."
                );
                let html = std::fs::read_to_string(path)?;
                let base = Url::parse(BASE)?.join(&topic.url)?;
                let document = Arc::new(Document::parse(&html, base));
                let images: Vec<_> = document
                    .blocks
                    .iter()
                    .filter_map(|b| {
                        if let Block::Image { url, .. } = b {
                            Some(url.clone())
                        } else {
                            None
                        }
                    })
                    .collect();
                tx.send_blocking(Loaded::Page(document))?;
                if let Some(client) = client
                    && !images.is_empty()
                {
                    let (job_tx, job_rx) = async_channel::unbounded::<String>();
                    for url in images {
                        let _ = job_tx.send_blocking(url);
                    }
                    drop(job_tx);
                    let workers = 4usize;
                    let mut handles = Vec::with_capacity(workers);
                    for _ in 0..workers {
                        let job_rx = job_rx.clone();
                        let client = client.clone();
                        let tx = tx.clone();
                        handles.push(std::thread::spawn(move || {
                            while let Ok(url) = job_rx.recv_blocking() {
                                if tx.is_closed() {
                                    break;
                                }
                                if let Ok(path) = client.page_image(&url) {
                                    let _ = tx.send_blocking(Loaded::Image(url, path));
                                }
                            }
                        }));
                    }
                    for h in handles {
                        let _ = h.join();
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                let _ = tx.send_blocking(Loaded::Error(error.to_string()));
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
                            Loaded::Page(document) => {
                                this.page_cache.insert(key.clone(), Arc::clone(&document));
                                let saved_top = this.state.page_scroll.get(&id).copied();
                                if let Some(reader) =
                                    this.reader.as_mut().filter(|r| r.topic.topic_id == id)
                                {
                                    reader.loading = false;
                                    reader.list.reset(document.blocks.len());
                                    if let Some(ix) = saved_top
                                        && ix < document.blocks.len()
                                    {
                                        reader.list.scroll_to_reveal_item(ix);
                                    }
                                    reader.document = Some(document);
                                    this.status = "Page ready".into();
                                }
                            }
                            Loaded::Image(url, path) => {
                                this.page_images.insert(url.clone(), path);
                                if let Some(reader) = &this.reader
                                    && let Some(doc) = &reader.document
                                {
                                    for (ix, b) in doc.blocks.iter().enumerate() {
                                        if matches!(b, Block::Image { url: src, .. } if *src == url)
                                        {
                                            reader.list.splice(ix..ix + 1, 1);
                                        }
                                    }
                                }
                            }
                            Loaded::Error(error) => {
                                if let Some(reader) =
                                    this.reader.as_mut().filter(|r| r.topic.topic_id == id)
                                {
                                    reader.loading = false;
                                    reader.error = Some(error);
                                }
                                this.status = "Page unavailable".into();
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

    fn fetch_reader_images(
        &self,
        client: crate::api::Client,
        images: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            for url in images {
                if tx.is_closed() {
                    break;
                }
                if let Ok(path) = client.page_image(&url) {
                    let _ = tx.send_blocking((url, path));
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok((url, path)) = rx.recv().await {
                if this
                    .update(cx, |this, cx| {
                        if this.generation != generation {
                            return;
                        }
                        this.page_images.insert(url.clone(), path);
                        if let Some(reader) = &this.reader
                            && let Some(doc) = &reader.document
                        {
                            for (ix, b) in doc.blocks.iter().enumerate() {
                                if matches!(b, Block::Image { url: src, .. } if *src == url) {
                                    reader.list.splice(ix..ix + 1, 1);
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
    }

    pub fn reader_back(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.reader_history.pop() {
            if let Some(current) = self.reader.as_ref().filter(|r| !r.is_announcement) {
                self.reader_forward.push(Arc::clone(&current.topic));
            }
            self.read_page_inner(prev, false, cx);
        }
    }

    pub fn reader_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.reader_forward.pop() {
            if let Some(current) = self.reader.as_ref().filter(|r| !r.is_announcement) {
                self.reader_history.push(Arc::clone(&current.topic));
            }
            self.read_page_inner(next, false, cx);
        }
    }

    pub fn adjust_reader_zoom(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = if delta == 0.0 {
            crate::theme::DEFAULT_TEXT_SIZE
        } else {
            (self.state.reader_font_size + delta).clamp(11.0, 24.0)
        };
        self.state.reader_font_size = next;
        self.state.save();
        self.status = format!("Reader font size: {:.0}px", next);
        cx.notify();
    }

    pub fn toggle_prose_font(&mut self, cx: &mut Context<Self>) {
        self.state.reader_prose_font = !self.state.reader_prose_font;
        self.state.save();
        self.status = if self.state.reader_prose_font {
            "Reader font: Prose".into()
        } else {
            "Reader font: Monospace".into()
        };
        cx.notify();
    }

    pub fn find_in_page(&mut self, step: i32, cx: &mut Context<Self>) {
        let Some(reader) = &mut self.reader else {
            return;
        };
        let Some(doc) = &reader.document else { return };
        if self.query.is_empty() {
            reader.last_query.clear();
            return;
        }
        let query = self.query.to_lowercase();
        let matches: Vec<_> = doc
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| b.plain().to_lowercase().contains(&query))
            .map(|(ix, _)| ix)
            .collect();
        if query != reader.last_query {
            reader.match_index = 0;
            reader.last_query = query;
        } else if step != 0 && !matches.is_empty() {
            let len = matches.len() as isize;
            let next = (reader.match_index as isize + step as isize).rem_euclid(len) as usize;
            reader.match_index = next;
        }
        if let Some(ix) = matches.get(reader.match_index) {
            reader.list.scroll_to_reveal_item(*ix);
            self.status = format!("{} / {} matches", reader.match_index + 1, matches.len());
        } else {
            self.status = "No matches in this page".into();
        }
        cx.notify();
    }

    pub fn reader_link(&mut self, href: &str, label: &str, cx: &mut Context<Self>) {
        let Ok(url) = Url::parse(href) else { return };
        if let Some(reader) = &self.reader
            && let Some(doc) = &reader.document
        {
            let mut page = doc.base.clone();
            page.set_fragment(None);
            let mut target = url.clone();
            target.set_fragment(None);
            if page == target
                && let Some(fragment) = url.fragment()
            {
                if let Some(ix) = doc.anchors.get(fragment) {
                    reader.list.scroll_to_reveal_item(*ix);
                    cx.notify();
                }
                return;
            }
        }
        if url.scheme() == "https" && url.host_str() == Some("learningzone.dmu.ac.uk") {
            fn find(modules: &[crate::api::Module], url: &Url) -> Option<Topic> {
                for module in modules {
                    for topic in &module.topics {
                        if Url::parse(BASE)
                            .ok()?
                            .join(&topic.url)
                            .ok()
                            .is_some_and(|u| u == *url)
                        {
                            return Some(topic.clone());
                        }
                        let id = url
                            .path()
                            .split("/viewContent/")
                            .nth(1)
                            .and_then(|s| s.split('/').next())
                            .and_then(|s| s.parse::<u64>().ok());
                        if id == Some(topic.topic_id) {
                            return Some(topic.clone());
                        }
                    }
                    if let Some(found) = find(&module.modules, url) {
                        return Some(found);
                    }
                }
                None
            }
            if let Some(topic) = self.toc.as_ref().and_then(|toc| find(&toc.modules, &url)) {
                self.resource(Arc::new(topic), true, cx);
                return;
            }
            if url.path().starts_with("/content/") {
                use std::hash::{Hash, Hasher};
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                url.as_str().hash(&mut hash);
                let topic = Topic {
                    topic_id: hash.finish(),
                    title: label.to_owned(),
                    url: url.to_string(),
                    type_identifier: "File".into(),
                    is_locked: false,
                    last_modified_date: None,
                    tool_item_id: None,
                    activity_type: None,
                    unread: None,
                };
                self.resource(Arc::new(topic), true, cx);
                return;
            }
        }
        self.open_url(url.as_str(), cx);
    }

    fn rich_text(&self, id: ElementId, spans: &[Span], cx: &mut Context<Self>) -> AnyElement {
        let mut text = String::new();
        let mut highlights = vec![];
        let mut ranges = vec![];
        let mut links = vec![];
        for span in spans {
            let start = text.len();
            text.push_str(&span.text);
            let range = start..text.len();
            let mut style = HighlightStyle::default();
            if span.style.bold {
                style.font_weight = Some(FontWeight::SEMIBOLD);
            }
            if span.style.italic {
                style.font_style = Some(FontStyle::Italic);
            }
            if span.style.code {
                style.background_color = Some(rgb(palette().raised).into());
            }
            if let Some(url) = &span.style.link {
                style.color = Some(rgb(palette().accent).into());
                ranges.push(range.clone());
                links.push((url.clone(), span.text.clone()));
            }
            highlights.push((range, style));
        }

        // Highlight in-page search matches when a query is active.
        if !self.query.is_empty() {
            let needle = self.query.to_lowercase();
            let hay = text.to_lowercase();
            if hay.len() == text.len() {
                let mut offset = 0;
                while let Some(pos) = hay[offset..].find(&needle) {
                    let match_start = offset + pos;
                    let match_end = match_start + needle.len();
                    if text.is_char_boundary(match_start) && text.is_char_boundary(match_end) {
                        highlights.push((
                            match_start..match_end,
                            HighlightStyle {
                                background_color: Some(rgb(palette().accent).into()),
                                color: Some(rgb(palette().background).into()),
                                ..Default::default()
                            },
                        ));
                    }
                    offset = match_end;
                    if offset >= hay.len() {
                        break;
                    }
                }
            }
        }

        let click = cx.listener(move |this, ix: &usize, _, cx| {
            if let Some((url, label)) = links.get(*ix) {
                this.reader_link(url, label, cx);
            }
        });
        InteractiveText::new(id, StyledText::new(text).with_highlights(highlights))
            .on_click(ranges, move |ix, window, cx| click(&ix, window, cx))
            .into_any_element()
    }

    fn page_block(&self, index: usize, block: &Block, cx: &mut Context<Self>) -> AnyElement {
        let base_size = self.state.reader_font_size;
        let line_height = (base_size * 1.72).round();
        let copied = self
            .reader
            .as_ref()
            .is_some_and(|r| r.copied_block == Some(index));
        let content = match block {
            Block::Heading { level, text } => div()
                .pt_6()
                .pb_3()
                .font_weight(FontWeight::BOLD)
                .text_size(px(match level {
                    1 => base_size * 2.05,
                    2 => base_size * 1.55,
                    3 => base_size * 1.3,
                    _ => base_size * 1.12,
                }))
                .line_height(px(match level {
                    1 => base_size * 2.6,
                    2 => base_size * 2.1,
                    _ => base_size * 1.75,
                }))
                .when(*level == 1, |s| {
                    s.mb_3()
                        .border_b_1()
                        .border_color(tint(palette().foreground, 0x12))
                })
                .child(self.rich_text(("heading", index).into(), text, cx))
                .into_any_element(),
            Block::Paragraph(text) => div()
                .pb_4()
                .child(self.rich_text(("paragraph", index).into(), text, cx))
                .into_any_element(),
            Block::Item {
                marker,
                depth,
                text,
            } => div()
                .flex()
                .gap_3()
                .pb_2()
                .pl(px(8. + *depth as f32 * 20.))
                .child(
                    div()
                        .w(px(22.))
                        .flex_shrink_0()
                        .text_color(rgb(palette().muted))
                        .child(marker.clone()),
                )
                .child(div().flex_1().min_w_0().child(self.rich_text(
                    ("list-item", index).into(),
                    text,
                    cx,
                )))
                .into_any_element(),
            Block::Quote(text) => div()
                .rounded(r_md())
                .border_1()
                .border_color(tint(palette().foreground, 0x14))
                .px_5()
                .py_4()
                .mb_5()
                .bg(rgb(palette().raised))
                .child(self.rich_text(("quote", index).into(), text, cx))
                .into_any_element(),
            Block::Code(text) => {
                let code_to_copy = text.clone();
                div()
                    .mb_4()
                    .rounded(r_md())
                    .border_1()
                    .border_color(rgb(palette().border))
                    .bg(rgb(palette().raised))
                    .font_family(palette().font.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_1()
                            .border_b_1()
                            .border_color(rgb(palette().border))
                            .child(caption("Code"))
                            .child(
                                div()
                                    .id(("copy-code", index))
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(r_sm())
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .cursor_pointer()
                                    .text_size(fs(11.))
                                    .text_color(rgb(if copied {
                                        palette().green
                                    } else {
                                        palette().muted
                                    }))
                                    .hover(|s| {
                                        s.bg(rgb(palette().panel))
                                            .text_color(rgb(palette().foreground))
                                    })
                                    .child(
                                        icon(if copied { "check" } else { "copy" })
                                            .size(px(13.))
                                            .text_color(rgb(if copied {
                                                palette().green
                                            } else {
                                                palette().muted
                                            })),
                                    )
                                    .child(if copied { "Copied" } else { "Copy" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            code_to_copy.clone(),
                                        ));
                                        if let Some(reader) = &mut this.reader {
                                            reader.copied_block = Some(index);
                                        }
                                        this.status = "Code copied to clipboard".into();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id(("code", index))
                            .overflow_x_scroll()
                            .p_4()
                            .text_size(px((base_size - 2.0).max(11.0)))
                            .line_height(px((base_size * 1.4).max(18.0)))
                            .child(div().whitespace_nowrap().child(text.clone())),
                    )
                    .into_any_element()
            }
            Block::Rule => div()
                .h(px(1.))
                .my_5()
                .bg(tint(palette().foreground, 0x12))
                .into_any_element(),
            Block::Table(rows) => {
                let mut table = div()
                    .min_w(px(
                        rows.iter().map(|r| r.len()).max().unwrap_or(1) as f32 * 120.
                    ))
                    .flex()
                    .flex_col()
                    .rounded(r_md())
                    .overflow_hidden()
                    .border_1()
                    .border_color(tint(palette().foreground, 0x14));
                for (row_ix, cells) in rows.iter().enumerate() {
                    let mut row = div()
                        .flex()
                        .border_b_1()
                        .border_color(tint(palette().foreground, 0x10));
                    for (cell_ix, cell) in cells.iter().enumerate() {
                        row = row.child(
                            div()
                                .flex_basis(px(0.))
                                .map(|mut s| {
                                    s.style().flex_grow = Some(cell.columns as f32);
                                    s
                                })
                                .min_w_0()
                                .p_3()
                                .border_r_1()
                                .border_color(tint(palette().foreground, 0x10))
                                .when(cell.header, |s| {
                                    s.bg(rgb(palette().raised))
                                        .font_weight(FontWeight::SEMIBOLD)
                                })
                                .child(self.rich_text(
                                    ("cell", index * 10000 + row_ix * 100 + cell_ix).into(),
                                    &cell.text,
                                    cx,
                                )),
                        );
                    }
                    table = table.child(row);
                }
                div()
                    .id(("table", index))
                    .overflow_x_scroll()
                    .mb_5()
                    .child(table)
                    .into_any_element()
            }
            Block::Image { url, alt } => {
                let mut image = div().pb_5();
                if let Some(path) = self.page_images.get(url) {
                    let zoom_path = path.clone();
                    let zoom_alt = alt.clone();
                    image = image.child(
                        div()
                            .id(("image-zoom", index))
                            .cursor_pointer()
                            .rounded(r_md())
                            .overflow_hidden()
                            .border_1()
                            .border_color(tint(palette().foreground, 0x14))
                            .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                            .tooltip(|_, cx| cx.new(|_| Hint("Click to zoom".into())).into())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.lightbox_image = Some((zoom_path.clone(), zoom_alt.clone()));
                                cx.notify();
                            }))
                            .child(
                                img(Arc::<std::path::Path>::from(path.as_path()))
                                    .w_full()
                                    .max_h(px(460.))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    );
                } else {
                    let link = url.clone();
                    image = image.child(
                        div()
                            .id(("image", index))
                            .h(px(160.))
                            .rounded(r_md())
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rgb(palette().raised))
                            .cursor_pointer()
                            .child(icon("external"))
                            .on_click(cx.listener(move |this, _, _, cx| this.open_url(&link, cx))),
                    );
                }
                image
                    .when(!alt.is_empty(), |s| s.child(caption(alt.clone())))
                    .into_any_element()
            }
            Block::Embed { url, title } => {
                let link = url.clone();
                let host = Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(ToOwned::to_owned))
                    .unwrap_or_default();
                let is_video = host.contains("youtube")
                    || host.contains("youtu.be")
                    || host.contains("panopto")
                    || host.contains("vimeo")
                    || title.to_lowercase().contains("video");
                let (ico, col) = if is_video {
                    ("video", palette().purple)
                } else {
                    ("external", palette().blue)
                };
                div()
                    .id(("embed", index))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .p_4()
                    .mb_5()
                    .rounded(r_lg())
                    .border_1()
                    .border_color(tint(palette().foreground, 0x14))
                    .bg(rgb(palette().raised))
                    .cursor_pointer()
                    .hover(|s| s.border_color(tint(palette().accent, 0xaa)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .size(px(40.))
                                    .flex_shrink_0()
                                    .rounded(r_md())
                                    .bg(tint(col, 0x22))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon(ico).size(px(18.)).text_color(rgb(col))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(fs(14.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(title.clone()),
                                    )
                                    .when(!host.is_empty(), |s| s.child(caption(host))),
                            ),
                    )
                    .child(
                        div()
                            .px_3()
                            .py(px(6.))
                            .rounded(r_md())
                            .bg(tint(palette().accent, 0x20))
                            .text_size(fs(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette().accent))
                            .child("Open ↗"),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.open_url(&link, cx)))
                    .into_any_element()
            }
        };
        let font = if self.state.reader_prose_font {
            palette().prose_font.clone()
        } else {
            palette().font.clone()
        };
        div()
            .w_full()
            .flex()
            .justify_center()
            .px_10()
            .font_family(font)
            .child(
                div()
                    .w_full()
                    .max_w(px(1040.))
                    .text_size(px(base_size))
                    .line_height(px(line_height))
                    .child(content),
            )
            .into_any_element()
    }

    pub fn reader_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let reader = self.reader.as_ref().unwrap();
        let topic = Arc::clone(&reader.topic);
        let original = Arc::clone(&topic);
        let save = Arc::clone(&topic);
        let pages: Vec<_> = if reader.is_announcement {
            vec![]
        } else {
            self.rows
                .iter()
                .filter(|r| matches!(r.topic.kind().as_str(), "HTML" | "HTM"))
                .map(|r| Arc::clone(&r.topic))
                .collect()
        };
        let position = pages.iter().position(|p| p.topic_id == topic.topic_id);
        let previous = position
            .and_then(|ix| ix.checked_sub(1))
            .and_then(|ix| pages.get(ix))
            .cloned();
        let next = position.and_then(|ix| pages.get(ix + 1)).cloned();
        let has_history = !self.reader_history.is_empty();
        let has_forward = !self.reader_forward.is_empty();
        let mut toolbar = div()
            .h(px(54.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .border_b_1()
            .border_color(rgb(palette().border))
            .child(
                icon_button("close-reader", "close", "Close reader · Esc")
                    .on_click(cx.listener(|this, _, _, cx| this.close_reader(cx))),
            )
            .when(has_history || has_forward, |s| {
                s.child(
                    icon_button("history-back", "back", "Back in history · Alt+←")
                        .when(!has_history, |s| s.opacity(0.25))
                        .on_click(cx.listener(|this, _, _, cx| this.reader_back(cx))),
                )
                .child(
                    icon_button("history-forward", "arrow", "Forward in history · Alt+→")
                        .when(!has_forward, |s| s.opacity(0.25))
                        .on_click(cx.listener(|this, _, _, cx| this.reader_forward(cx))),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(fs(13.))
                    .truncate()
                    .child(topic.title.clone()),
            );

        // Typography controls: font toggle & zoom.
        toolbar = toolbar
            .child(
                div()
                    .id("reader-font-toggle")
                    .px_2()
                    .py_1()
                    .rounded(r_sm())
                    .border_1()
                    .border_color(rgb(palette().border))
                    .text_size(fs(11.))
                    .text_color(rgb(palette().muted))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(palette().raised))
                            .text_color(rgb(palette().foreground))
                    })
                    .tooltip(|_, cx| {
                        cx.new(|_| Hint("Toggle Prose / Monospace font".into()))
                            .into()
                    })
                    .child(if self.state.reader_prose_font {
                        "Aa"
                    } else {
                        "Mono"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_prose_font(cx))),
            )
            .child(
                div()
                    .id("reader-zoom-out")
                    .px_2()
                    .py_1()
                    .rounded(r_sm())
                    .text_size(fs(12.))
                    .text_color(rgb(palette().muted))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(palette().raised))
                            .text_color(rgb(palette().foreground))
                    })
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            Hint(format!("Smaller text · {}-", crate::platform::MOD_PREFIX).into())
                        })
                        .into()
                    })
                    .child("−")
                    .on_click(cx.listener(|this, _, _, cx| this.adjust_reader_zoom(-1.0, cx))),
            )
            .child(
                div()
                    .id("reader-zoom-in")
                    .px_2()
                    .py_1()
                    .rounded(r_sm())
                    .text_size(fs(12.))
                    .text_color(rgb(palette().muted))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(palette().raised))
                            .text_color(rgb(palette().foreground))
                    })
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            Hint(format!("Larger text · {}+", crate::platform::MOD_PREFIX).into())
                        })
                        .into()
                    })
                    .child("+")
                    .on_click(cx.listener(|this, _, _, cx| this.adjust_reader_zoom(1.0, cx))),
            );

        if !reader.is_announcement {
            toolbar = toolbar
                .child(
                    icon_button("previous-page", "back", "Previous page")
                        .when(previous.is_none(), |s| s.opacity(0.25))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(topic) = &previous {
                                this.read_page(Arc::clone(topic), cx);
                            }
                        })),
                )
                .child(
                    icon_button("next-page", "arrow", "Next page")
                        .when(next.is_none(), |s| s.opacity(0.25))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(topic) = &next {
                                this.read_page(Arc::clone(topic), cx);
                            }
                        })),
                );
        }
        if reader
            .document
            .as_ref()
            .is_some_and(|d| !d.outline.is_empty())
        {
            toolbar = toolbar.child(
                icon_button("page-outline", "book", "Page contents")
                    .when(reader.outline, |s| s.bg(rgb(palette().selection)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(reader) = &mut this.reader {
                            reader.outline = !reader.outline;
                        }
                        cx.notify();
                    })),
            );
        }
        if !reader.is_announcement
            && let Some(course) = &self.course
        {
            let cid = course.id;
            let tid = reader.topic.topic_id;
            let title = reader.topic.title.clone();
            let has_note = !cache::load_topic_note(cid, tid).trim().is_empty();
            toolbar = toolbar.child(
                icon_button(
                    "reader-note",
                    "file_text",
                    if cfg!(target_os = "macos") {
                        "Study note · ⌘N"
                    } else {
                        "Study note · Ctrl+N"
                    },
                )
                    .when(has_note, |s| s.bg(tint(palette().accent, 0x26)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_note_editor(cid, tid, title.clone(), cx);
                    })),
            );
        }
        if reader.document.is_some() {
            toolbar = toolbar.child(
                icon_button("copy-page-md", "copy", "Copy page as Markdown").on_click(
                    cx.listener(|this, _, _, cx| {
                        if let Some(md) = this
                            .reader
                            .as_ref()
                            .and_then(|r| r.document.as_ref())
                            .map(|d| d.to_markdown())
                        {
                            cx.write_to_clipboard(ClipboardItem::new_string(md));
                            this.status = "Copied page as Markdown".into();
                            cx.notify();
                        }
                    }),
                ),
            );
        }
        if !reader.is_announcement {
            toolbar = toolbar.child(
                icon_button("save-page", "download", "Save HTML page").on_click(
                    cx.listener(move |this, _, _, cx| this.resource(Arc::clone(&save), false, cx)),
                ),
            );
        }
        toolbar = toolbar.child(
            icon_button("original-page", "external", "Open original in LearningZone").on_click(
                cx.listener(move |this, _, _, cx| {
                    this.open_url(&original.url, cx);
                }),
            ),
        );
        let mut pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(toolbar);
        if reader.loading {
            pane = pane.child(div().p_8().child(caption("Loading page…")));
        }
        if let Some(error) = &reader.error {
            pane = pane.child(
                div()
                    .p_6()
                    .text_color(rgb(palette().red))
                    .child(error.clone()),
            );
        }
        if let Some(doc) = &reader.document {
            let article = list(
                reader.list.clone(),
                cx.processor(|this, index: usize, _, cx| {
                    this.reader
                        .as_ref()
                        .and_then(|r| r.document.as_ref())
                        .and_then(|d| d.blocks.get(index))
                        .map(|block| this.page_block(index, block, cx))
                        .unwrap_or_else(|| div().into_any_element())
                }),
            )
            .flex_1()
            .min_w_0()
            .h_full();
            let mut body = div()
                .flex()
                .flex_1()
                .min_h_0()
                .pt_5()
                .child(self.smooth_surface(crate::scroll::Area::Reader, article, cx));
            if reader.outline {
                let mut outline = div()
                    .id("page-outline-list")
                    .w(px(190.))
                    .flex_shrink_0()
                    .overflow_y_scroll()
                    .border_l_1()
                    .border_color(rgb(palette().border))
                    .px_3()
                    .py_4();
                for (ix, level, title) in &doc.outline {
                    let index = *ix;
                    let title: SharedString = title.clone().into();
                    let full = title.clone();
                    outline = outline.child(
                        div()
                            .id(("outline-heading", index))
                            .pl(px(level.saturating_sub(2) as f32 * 8.))
                            .py_2()
                            .text_size(fs(11.))
                            .line_height(px(18.))
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgb(palette().accent)))
                            .tooltip(move |_, cx| cx.new(|_| Hint(full.clone())).into())
                            .child(title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(reader) = &this.reader {
                                    reader.list.scroll_to_reveal_item(index);
                                }
                                cx.notify();
                            })),
                    );
                }
                body = body.child(outline);
            }
            pane = pane.child(body);
        }
        pane.with_animation(
            ("reader-enter", self.navigation),
            Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()),
            |pane, t| pane.opacity(0.7 + t * 0.3),
        )
        .into_any_element()
    }
}
