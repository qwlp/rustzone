use gpui::ScrollHandle;

const MAX_UNDO: usize = 200;

#[derive(Clone)]
pub struct NoteEditor {
    pub course_id: u64,
    pub topic_id: u64,
    pub title: String,
    pub content: String,
    pub saved_content: String,
    pub cursor: usize,
    pub anchor: Option<usize>,
    pub preferred_col: Option<usize>,
    pub undo_stack: Vec<(String, usize)>,
    pub redo_stack: Vec<(String, usize)>,
    pub scroll: ScrollHandle,
}

impl NoteEditor {
    pub fn new(course_id: u64, topic_id: u64, title: String, content: String) -> Self {
        let content = content.replace("\r\n", "\n").replace('\r', "\n");
        let cursor = content.len();
        Self {
            course_id,
            topic_id,
            title,
            saved_content: content.clone(),
            content,
            cursor,
            anchor: None,
            preferred_col: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.content != self.saved_content
    }

    pub fn word_count(&self) -> usize {
        self.content.split_whitespace().count()
    }

    pub fn line_count(&self) -> usize {
        if self.content.is_empty() {
            0
        } else {
            self.content.bytes().filter(|&b| b == b'\n').count() + 1
        }
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.cursor {
            None
        } else if anchor < self.cursor {
            Some((anchor, self.cursor))
        } else {
            Some((self.cursor, anchor))
        }
    }

    pub fn selected_text(&self) -> Option<&str> {
        let (start, end) = self.selection_range()?;
        self.content.get(start..end)
    }

    fn push_undo(&mut self) {
        if self
            .undo_stack
            .last()
            .is_some_and(|(text, _)| text == &self.content)
        {
            return;
        }
        self.undo_stack.push((self.content.clone(), self.cursor));
        if self.undo_stack.len() > MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) {
        if let Some((prev_content, prev_cursor)) = self.undo_stack.pop() {
            self.redo_stack.push((self.content.clone(), self.cursor));
            self.content = prev_content;
            self.cursor = clamp_char_boundary(&self.content, prev_cursor);
            self.anchor = None;
            self.preferred_col = None;
        }
    }

    pub fn redo(&mut self) {
        if let Some((next_content, next_cursor)) = self.redo_stack.pop() {
            self.undo_stack.push((self.content.clone(), self.cursor));
            self.content = next_content;
            self.cursor = clamp_char_boundary(&self.content, next_cursor);
            self.anchor = None;
            self.preferred_col = None;
        }
    }

    pub fn select_all(&mut self) {
        if self.content.is_empty() {
            self.anchor = None;
            self.cursor = 0;
        } else {
            self.anchor = Some(0);
            self.cursor = self.content.len();
        }
        self.preferred_col = None;
    }

    pub fn clear(&mut self) {
        if self.content.is_empty() {
            return;
        }
        self.push_undo();
        self.content.clear();
        self.cursor = 0;
        self.anchor = None;
        self.preferred_col = None;
    }

    fn delete_selection_raw(&mut self) -> bool {
        let Some((start, end)) = self.selection_range() else {
            return false;
        };
        self.content.replace_range(start..end, "");
        self.cursor = start;
        self.anchor = None;
        self.preferred_col = None;
        true
    }

    pub fn insert_str(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        self.push_undo();
        self.delete_selection_raw();
        self.content.insert_str(self.cursor, &normalized);
        self.cursor += normalized.len();
        self.anchor = None;
        self.preferred_col = None;
    }

    pub fn cut_selection(&mut self) -> Option<String> {
        let text = self.selected_text()?.to_string();
        self.push_undo();
        self.delete_selection_raw();
        Some(text)
    }

    pub fn backspace(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection_raw();
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let prev = prev_char_boundary(&self.content, self.cursor);
        self.push_undo();
        self.content.replace_range(prev..self.cursor, "");
        self.cursor = prev;
        self.preferred_col = None;
    }

    pub fn delete(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection_raw();
            return;
        }
        if self.cursor >= self.content.len() {
            return;
        }
        let next = next_char_boundary(&self.content, self.cursor);
        self.push_undo();
        self.content.replace_range(self.cursor..next, "");
        self.preferred_col = None;
    }

    pub fn delete_word_backward(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection_raw();
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let target = prev_word_boundary(&self.content, self.cursor);
        if target < self.cursor {
            self.push_undo();
            self.content.replace_range(target..self.cursor, "");
            self.cursor = target;
            self.preferred_col = None;
        }
    }

    pub fn delete_word_forward(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection_raw();
            return;
        }
        if self.cursor >= self.content.len() {
            return;
        }
        let target = next_word_boundary(&self.content, self.cursor);
        if target > self.cursor {
            self.push_undo();
            self.content.replace_range(self.cursor..target, "");
            self.preferred_col = None;
        }
    }

    pub fn indent_or_insert_tab(&mut self) {
        self.insert_str("  ");
    }

    pub fn unindent_line(&mut self) {
        let start = line_start(&self.content, self.cursor);
        let rest = &self.content[start..];
        let remove = if rest.starts_with("  ") {
            2
        } else if rest.starts_with(' ') || rest.starts_with('\t') {
            1
        } else {
            0
        };
        if remove > 0 {
            self.push_undo();
            self.content.replace_range(start..start + remove, "");
            self.cursor = self.cursor.saturating_sub(remove).max(start);
            self.anchor = None;
            self.preferred_col = None;
        }
    }

    fn set_cursor(&mut self, pos: usize, select: bool) {
        let pos = clamp_char_boundary(&self.content, pos);
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
            self.cursor = pos;
            if self.anchor == Some(self.cursor) {
                self.anchor = None;
            }
        } else {
            self.cursor = pos;
            self.anchor = None;
        }
    }

    pub fn move_to(&mut self, pos: usize, select: bool) {
        self.set_cursor(pos, select);
        self.preferred_col = None;
    }

    pub fn move_left(&mut self, select: bool) {
        if !select && let Some((start, _)) = self.selection_range() {
            self.move_to(start, false);
            return;
        }
        let target = prev_char_boundary(&self.content, self.cursor);
        self.move_to(target, select);
    }

    pub fn move_right(&mut self, select: bool) {
        if !select && let Some((_, end)) = self.selection_range() {
            self.move_to(end, false);
            return;
        }
        let target = next_char_boundary(&self.content, self.cursor);
        self.move_to(target, select);
    }

    pub fn move_word_left(&mut self, select: bool) {
        let target = prev_word_boundary(&self.content, self.cursor);
        self.move_to(target, select);
    }

    pub fn move_word_right(&mut self, select: bool) {
        let target = next_word_boundary(&self.content, self.cursor);
        self.move_to(target, select);
    }

    pub fn move_line_start(&mut self, select: bool) {
        let target = line_start(&self.content, self.cursor);
        self.move_to(target, select);
    }

    pub fn move_line_end(&mut self, select: bool) {
        let target = line_end(&self.content, self.cursor);
        self.move_to(target, select);
    }

    pub fn move_doc_start(&mut self, select: bool) {
        self.move_to(0, select);
    }

    pub fn move_doc_end(&mut self, select: bool) {
        self.move_to(self.content.len(), select);
    }

    pub fn move_up(&mut self, select: bool) {
        let cur_start = line_start(&self.content, self.cursor);
        let col = self
            .preferred_col
            .unwrap_or_else(|| self.content[cur_start..self.cursor].chars().count());
        self.preferred_col = Some(col);
        if cur_start == 0 {
            self.set_cursor(0, select);
            return;
        }
        let prev_end = cur_start - 1;
        let prev_start = line_start(&self.content, prev_end);
        let target = advance_chars(&self.content, prev_start, prev_end, col);
        self.set_cursor(target, select);
    }

    pub fn move_down(&mut self, select: bool) {
        let cur_start = line_start(&self.content, self.cursor);
        let cur_end = line_end(&self.content, self.cursor);
        let col = self
            .preferred_col
            .unwrap_or_else(|| self.content[cur_start..self.cursor].chars().count());
        self.preferred_col = Some(col);
        if cur_end >= self.content.len() {
            self.set_cursor(self.content.len(), select);
            return;
        }
        let next_start = cur_end + 1;
        let next_end = line_end(&self.content, next_start);
        let target = advance_chars(&self.content, next_start, next_end, col);
        self.set_cursor(target, select);
    }

    /// Returns `(line_start_byte, line_end_byte)` for every line in `content`.
    pub fn line_ranges(&self) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        let mut start = 0;
        for (idx, b) in self.content.bytes().enumerate() {
            if b == b'\n' {
                ranges.push((start, idx));
                start = idx + 1;
            }
        }
        ranges.push((start, self.content.len()));
        ranges
    }
}

fn clamp_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn prev_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = clamp_char_boundary(s, idx);
    if i == 0 {
        return 0;
    }
    i -= 1;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn next_char_boundary(s: &str, idx: usize) -> usize {
    let i = clamp_char_boundary(s, idx);
    if i >= s.len() {
        return s.len();
    }
    let ch = s[i..].chars().next().unwrap();
    i + ch.len_utf8()
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn prev_word_boundary(s: &str, idx: usize) -> usize {
    let mut i = clamp_char_boundary(s, idx);
    if i == 0 {
        return 0;
    }
    // Step over a single newline if right after one.
    if s.as_bytes()[i - 1] == b'\n' {
        return i - 1;
    }
    // Skip horizontal whitespace.
    while i > 0 {
        let prev = prev_char_boundary(s, i);
        let ch = s[prev..i].chars().next().unwrap();
        if ch == ' ' || ch == '\t' {
            i = prev;
        } else {
            break;
        }
    }
    if i == 0 || s.as_bytes()[i - 1] == b'\n' {
        return i;
    }
    let prev = prev_char_boundary(s, i);
    let first_is_word = is_word_char(s[prev..i].chars().next().unwrap());
    while i > 0 {
        let prev = prev_char_boundary(s, i);
        let ch = s[prev..i].chars().next().unwrap();
        if ch.is_whitespace() || is_word_char(ch) != first_is_word {
            break;
        }
        i = prev;
    }
    i
}

fn next_word_boundary(s: &str, idx: usize) -> usize {
    let mut i = clamp_char_boundary(s, idx);
    if i >= s.len() {
        return s.len();
    }
    if s.as_bytes()[i] == b'\n' {
        return i + 1;
    }
    // Skip horizontal whitespace.
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        if ch == ' ' || ch == '\t' {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    if i >= s.len() || s.as_bytes()[i] == b'\n' {
        return i;
    }
    let first_is_word = is_word_char(s[i..].chars().next().unwrap());
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        if ch.is_whitespace() || is_word_char(ch) != first_is_word {
            break;
        }
        i += ch.len_utf8();
    }
    i
}

fn line_start(s: &str, idx: usize) -> usize {
    let i = clamp_char_boundary(s, idx);
    s[..i].rfind('\n').map_or(0, |pos| pos + 1)
}

fn line_end(s: &str, idx: usize) -> usize {
    let i = clamp_char_boundary(s, idx);
    s[i..].find('\n').map_or(s.len(), |off| i + off)
}

fn advance_chars(s: &str, start: usize, end: usize, target_col: usize) -> usize {
    let mut pos = start;
    for (col, ch) in s[start..end].chars().enumerate() {
        if col >= target_col {
            break;
        }
        pos += ch.len_utf8();
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::NoteEditor;

    #[test]
    fn editing_selection_and_undo() {
        let mut ed = NoteEditor::new(1, 2, "Test".into(), "hello world".into());
        assert_eq!(ed.cursor, 11);

        ed.move_word_left(true);
        assert_eq!(ed.selected_text(), Some("world"));

        ed.insert_str("rust — 🚀");
        assert_eq!(ed.content, "hello rust — 🚀");
        assert!(ed.is_dirty());

        ed.undo();
        assert_eq!(ed.content, "hello world");

        ed.redo();
        assert_eq!(ed.content, "hello rust — 🚀");

        ed.backspace();
        assert_eq!(ed.content, "hello rust — ");
    }

    #[test]
    fn multiline_navigation_and_indent() {
        let mut ed = NoteEditor::new(1, 2, "Test".into(), "alpha\nbeta\ngamma".into());
        ed.move_up(false);
        assert_eq!(ed.cursor, 10); // end of "beta" (preferred col 5 clamped to 4)
        ed.move_up(false);
        assert_eq!(ed.cursor, 5); // end of "alpha" (preferred col 5 restored)

        ed.move_line_start(false);
        ed.indent_or_insert_tab();
        assert_eq!(ed.content, "  alpha\nbeta\ngamma");

        ed.unindent_line();
        assert_eq!(ed.content, "alpha\nbeta\ngamma");
    }
}
