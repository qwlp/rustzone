//! Topic note editor metadata + helper methods (text buffer lives in `RustZone::note_edit: TextEdit`).
use rune::TextEdit;

pub struct NoteEditor {
    pub course_id: u64,
    pub topic_id: u64,
    pub title: String,
    pub saved_content: String,
}

impl NoteEditor {
    pub fn new(
        course_id: u64,
        topic_id: u64,
        title: String,
        content: String,
        edit: &mut TextEdit,
    ) -> Self {
        let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
        *edit = TextEdit::new(&normalized);
        Self {
            course_id,
            topic_id,
            title,
            saved_content: normalized,
        }
    }

    pub fn is_dirty(&self, edit: &TextEdit) -> bool {
        edit.text != self.saved_content
    }

    pub fn word_count(edit: &TextEdit) -> usize {
        edit.text.split_whitespace().count()
    }

    pub fn line_count(edit: &TextEdit) -> usize {
        if edit.text.is_empty() {
            0
        } else {
            edit.text.bytes().filter(|&b| b == b'\n').count() + 1
        }
    }

    pub fn mark_saved(&mut self, edit: &TextEdit) {
        self.saved_content = edit.text.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_editor_tracks_dirty_word_and_line_counts() {
        let mut edit = TextEdit::default();
        let mut editor = NoteEditor::new(
            1,
            2,
            "Lecture 1".into(),
            "Hello world\nSecond line".into(),
            &mut edit,
        );
        assert!(!editor.is_dirty(&edit));
        assert_eq!(NoteEditor::word_count(&edit), 4);
        assert_eq!(NoteEditor::line_count(&edit), 2);

        edit.insert("!");
        assert!(editor.is_dirty(&edit));
        editor.mark_saved(&edit);
        assert!(!editor.is_dirty(&edit));

        edit.clear();
        assert_eq!(NoteEditor::word_count(&edit), 0);
        assert_eq!(NoteEditor::line_count(&edit), 0);
    }
}
