//! A plain text box: typing, selecting, copying, undo. The font is monospaced, which makes
//! every position a column and a row.

#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub text: String,
    pub at: usize,
    /// The other end of the selection.
    pub anchor: usize,
    pub scroll: usize,
    pub single: bool,
    undo: Vec<(String, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    WordLeft,
    WordRight,
}

impl Editor {
    pub fn line(text: &str) -> Editor {
        Editor { single: true, ..Editor::page(text) }
    }

    pub fn page(text: &str) -> Editor {
        Editor { text: text.into(), at: text.len(), anchor: text.len(), ..Default::default() }
    }

    pub fn set(&mut self, text: &str) {
        if self.text != text {
            self.remember();
            self.text = if self.single { text.replace(['\n', '\r'], " ") } else { text.replace('\r', "") };
            (self.at, self.anchor, self.scroll) = (self.text.len(), self.text.len(), 0);
        }
    }

    pub fn selection(&self) -> std::ops::Range<usize> {
        self.at.min(self.anchor)..self.at.max(self.anchor)
    }

    pub fn selected(&self) -> &str {
        &self.text[self.selection()]
    }

    fn remember(&mut self) {
        self.undo.push((self.text.clone(), self.at));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self) {
        if let Some((text, at)) = self.undo.pop() {
            (self.text, self.at, self.anchor) = (text, at, at);
        }
    }

    pub fn insert(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
        let s = if self.single { s.replace('\n', " ") } else { s }.replace('\t', "    ");
        self.remember();
        let r = self.selection();
        self.at = r.start + s.len();
        self.anchor = self.at;
        self.text.replace_range(r, &s);
    }

    pub fn erase(&mut self, go: Go) {
        if self.selection().is_empty() {
            self.at = self.step(go, 1);
        }
        if !self.selection().is_empty() {
            self.insert("");
        }
    }

    fn step(&self, go: Go, cols: usize) -> usize {
        let (before, after) = self.text.split_at(self.at);
        let word = |c: char| c.is_alphanumeric() || c == '\'';
        match go {
            Go::Left => before.char_indices().next_back().map_or(0, |(i, _)| i),
            Go::Right => after.chars().next().map_or(self.at, |c| self.at + c.len_utf8()),
            Go::WordLeft => {
                let b = before.trim_end_matches(|c| !word(c));
                b.trim_end_matches(word).len()
            }
            Go::WordRight => {
                let a = after.trim_start_matches(word);
                self.text.len() - a.trim_start_matches(|c| !word(c)).len()
            }
            Go::Up | Go::Down | Go::Home | Go::End => {
                let rows = self.rows(cols);
                let (row, col) = self.place(&rows, self.at);
                match go {
                    Go::Home => rows[row].start,
                    Go::End => rows[row].end,
                    Go::Up if row == 0 => 0,
                    Go::Up => self.offset(&rows, row - 1, col),
                    _ if row + 1 == rows.len() => self.text.len(),
                    _ => self.offset(&rows, row + 1, col),
                }
            }
        }
    }

    pub fn go(&mut self, go: Go, keep: bool, cols: usize) {
        let r = self.selection();
        self.at = match go {
            Go::Left if !keep && !r.is_empty() => r.start,
            Go::Right if !keep && !r.is_empty() => r.end,
            _ => self.step(go, cols),
        };
        if !keep {
            self.anchor = self.at;
        }
    }

    /// Each row on screen as a range of the text, wrapped at spaces where there are any.
    pub fn rows(&self, cols: usize) -> Vec<std::ops::Range<usize>> {
        if self.single {
            return std::iter::once(0..self.text.len()).collect();
        }
        wrap(&self.text, cols)
    }

    pub fn place(&self, rows: &[std::ops::Range<usize>], at: usize) -> (usize, usize) {
        let row = rows.iter().rposition(|r| r.start <= at).unwrap_or(0);
        (row, self.text[rows[row].start..at.min(rows[row].end)].chars().count())
    }

    pub fn offset(&self, rows: &[std::ops::Range<usize>], row: usize, col: usize) -> usize {
        let r = rows[row.min(rows.len() - 1)].clone();
        self.text[r.clone()].char_indices().nth(col).map_or(r.end, |(i, _)| r.start + i)
    }

    /// Scroll just far enough to see the cursor.
    pub fn reveal(&mut self, cols: usize, lines: usize) {
        let rows = self.rows(cols);
        let (row, col) = self.place(&rows, self.at);
        let (here, room) = if self.single { (col, cols) } else { (row, lines) };
        self.scroll = self.scroll.clamp((here + 1).saturating_sub(room.max(1)), here);
    }
}

pub fn wrap(text: &str, cols: usize) -> Vec<std::ops::Range<usize>> {
    let cols = cols.max(4);
    let mut rows = Vec::new();
    let mut line = 0;
    for part in text.split('\n') {
        let (end, mut start) = (line + part.len(), line);
        loop {
            let rest = &text[start..end];
            let Some((full, _)) = rest.char_indices().nth(cols) else { break };
            let cut = rest[..full].rfind(' ').map_or(full, |i| i + 1);
            rows.push(start..start + cut);
            start += cut;
        }
        rows.push(start..end);
        line = end + 1;
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_selecting_and_undoing() {
        let mut e = Editor::page("héllo world");
        e.go(Go::WordLeft, true, 80);
        assert_eq!(e.selected(), "world");
        e.insert("rust\n");
        assert_eq!(e.text, "héllo rust\n");
        e.erase(Go::Left);
        e.erase(Go::WordLeft);
        assert_eq!(e.text, "héllo ");
        e.undo();
        e.undo();
        e.undo();
        assert_eq!(e.text, "héllo world");
        (e.at, e.anchor) = (3, 3);
        e.erase(Go::Left);
        assert_eq!(e.text, "hllo world", "letters of two bytes go in one piece");
    }

    #[test]
    fn rows_wrap_and_the_cursor_follows() {
        let mut e = Editor::page("one two three\n\nfour");
        let rows = e.rows(8);
        assert_eq!(rows.iter().map(|r| &e.text[r.clone()]).collect::<Vec<_>>(), ["one two ", "three", "", "four"]);
        e.go(Go::Up, false, 8);
        e.go(Go::Up, false, 8);
        assert_eq!(e.place(&rows, e.at), (1, 0));
        e.go(Go::End, false, 8);
        assert_eq!(e.at, 13);
        e.at = 0;
        e.scroll = 2;
        e.reveal(8, 2);
        assert_eq!(e.scroll, 0);
        let mut l = Editor::line("");
        l.insert("a\nb");
        assert_eq!(l.text, "a b");
    }
}
