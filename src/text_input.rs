#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextInput {
    pub value: String,
    pub cursor: usize,
}

impl TextInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>) {
        self.value = value.into().replace(['\r', '\n'], " ");
        self.cursor = self.char_count();
    }

    pub fn char_count(&self) -> usize {
        self.value.chars().count()
    }

    fn byte_index(&self) -> usize {
        self.value
            .char_indices()
            .nth(self.cursor)
            .map(|(index, _)| index)
            .unwrap_or(self.value.len())
    }

    pub fn insert_char(&mut self, ch: char) {
        let ch = if ch == '\r' || ch == '\n' { ' ' } else { ch };
        let index = self.byte_index();
        self.value.insert(index, ch);
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, text: &str) {
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\r' {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                self.insert_char(' ');
            } else if ch == '\n' {
                self.insert_char(' ');
            } else {
                self.insert_char(ch);
            }
        }
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let index = self.byte_index();
        if let Some((prev_index, _)) = self.value[..index].char_indices().next_back() {
            self.value.remove(prev_index);
            self.cursor -= 1;
            true
        } else {
            false
        }
    }

    pub fn delete(&mut self) -> bool {
        if self.cursor >= self.char_count() {
            return false;
        }
        let index = self.byte_index();
        self.value.remove(index);
        true
    }

    pub fn left(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
    }

    pub fn right(&mut self) {
        if self.cursor < self.char_count() {
            self.cursor += 1;
        }
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.char_count();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_cursor_movement_use_char_indices() {
        let mut t = TextInput::new();
        t.insert_str("a😀b");
        assert_eq!(t.cursor, 3);
        t.left();
        t.left();
        t.insert_char('x');
        assert_eq!(t.value(), "ax😀b");
        assert_eq!(t.char_count(), 4);
        t.home();
        assert_eq!(t.cursor, 0);
        assert!(!t.backspace());
        t.end();
        assert_eq!(t.cursor, 4);
        assert!(!t.delete());
    }

    #[test]
    fn insert_str_replaces_newlines_with_spaces() {
        let mut t = TextInput::new();
        t.insert_str("a\nb\r\nc");
        assert_eq!(t.value(), "a b c");
        assert_eq!(t.cursor, 5);
    }

    #[test]
    fn backspace_delete_at_boundaries_do_not_panic() {
        let mut t = TextInput::new();
        assert!(!t.backspace());
        assert!(!t.delete());
        t.insert_str("é");
        assert!(t.backspace());
        assert_eq!(t.value(), "");
    }
}
