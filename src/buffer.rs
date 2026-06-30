use ropey::Rope;
use std::io::Write;
use std::ops::Range;
use std::path::Path;

/// A rope-backed text buffer that maintains an incremental byte-offset index
/// of logical line starts. Cloning is O(1) because the underlying rope shares
/// data copy-on-write.
#[derive(Clone, Debug)]
pub struct Buffer {
    rope: Rope,
    /// Byte offset where each logical line starts. A logical line does NOT
    /// include its trailing newline character. There is always at least one
    /// entry (even for an empty buffer).
    line_starts: Vec<usize>,
}

impl Default for Buffer {
    fn default() -> Self {
        Self::empty()
    }
}

impl Buffer {
    pub fn empty() -> Self {
        Self {
            rope: Rope::new(),
            line_starts: vec![0],
        }
    }

    pub fn from_text(text: &str) -> Self {
        Self::from_rope(Rope::from_str(text))
    }

    pub fn from_file(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let file = std::fs::File::open(path)?;
        let reader = std::io::BufReader::new(file);
        let rope = Rope::from_reader(reader)?;
        Ok(Self::from_rope(rope))
    }

    pub fn from_rope(rope: Rope) -> Self {
        let mut line_starts = vec![0usize];
        let mut byte = 0;
        for chunk in rope.chunks() {
            for (pos, _) in chunk
                .as_bytes()
                .iter()
                .enumerate()
                .filter(|(_, b)| **b == b'\n')
            {
                line_starts.push(byte + pos + 1);
            }
            byte += chunk.len();
        }
        Self { rope, line_starts }
    }

    pub fn clear(&mut self) {
        self.rope.remove(..);
        self.line_starts = vec![0];
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    pub fn floor_char_boundary(&self, offset: usize) -> usize {
        if offset >= self.len_bytes() {
            return self.len_bytes();
        }
        self.rope.char_to_byte(self.rope.byte_to_char(offset))
    }

    pub fn is_char_boundary(&self, offset: usize) -> bool {
        offset >= self.len_bytes() || self.floor_char_boundary(offset) == offset
    }

    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    pub fn line_start(&self, line_idx: usize) -> usize {
        *self.line_starts.get(line_idx).unwrap_or(&self.len_bytes())
    }

    pub fn line_end_byte(&self, line_idx: usize) -> usize {
        if line_idx + 1 < self.line_starts.len() {
            self.line_starts[line_idx + 1] - 1
        } else {
            self.len_bytes()
        }
    }

    pub fn line_range(&self, line_idx: usize) -> Range<usize> {
        self.line_start(line_idx)..self.line_end_byte(line_idx)
    }

    pub fn line_text(&self, line_idx: usize) -> String {
        self.slice(self.line_range(line_idx))
    }

    pub fn line_end_including_newline(&self, line_idx: usize) -> usize {
        let end = self.line_end_byte(line_idx);
        if end < self.len_bytes() && self.byte_at(end) == Some(b'\n') {
            end + 1
        } else {
            end
        }
    }

    pub fn byte_to_line(&self, offset: usize) -> usize {
        let offset = offset.min(self.len_bytes());
        match self.line_starts.binary_search(&offset) {
            Ok(idx) => idx,
            Err(idx) => idx.saturating_sub(1),
        }
    }

    pub fn slice(&self, range: Range<usize>) -> String {
        let end = range.end.min(self.len_bytes());
        let start = range.start.min(end);
        self.rope.byte_slice(start..end).to_string()
    }

    pub fn replace(&mut self, byte_range: Range<usize>, text: &str) {
        let start = self.round_to_char_boundary(byte_range.start.min(self.len_bytes()));
        let old_end = self.round_to_char_boundary(byte_range.end.min(self.len_bytes()));

        let start_char = self.rope.byte_to_char(start);
        let old_end_char = self.rope.byte_to_char(old_end);

        self.rope.remove(start_char..old_end_char);
        self.rope.insert(start_char, text);

        self.update_line_starts_after(start, old_end, text);
    }

    pub fn to_string(&self) -> String {
        String::from(&self.rope)
    }

    pub fn write_to_file(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let file = std::fs::File::create(path)?;
        let mut writer = std::io::BufWriter::new(file);
        self.rope.write_to(&mut writer)?;
        writer.flush()?;
        Ok(())
    }

    pub fn chars(&self) -> ropey::iter::Chars<'_> {
        self.rope.chars()
    }

    pub fn byte_at(&self, byte_offset: usize) -> Option<u8> {
        if byte_offset >= self.len_bytes() {
            return None;
        }
        let (chunk, chunk_byte, _, _) = self.rope.chunk_at_byte(byte_offset);
        chunk.as_bytes().get(byte_offset - chunk_byte).copied()
    }

    fn round_to_char_boundary(&self, offset: usize) -> usize {
        if offset >= self.len_bytes() {
            return self.len_bytes();
        }
        let char_idx = self.rope.byte_to_char(offset);
        self.rope.char_to_byte(char_idx)
    }

    fn update_line_starts_after(&mut self, start: usize, old_end: usize, text: &str) {
        let start_line = self.byte_to_line(start);
        let end_line = self.byte_to_line(old_end);

        let remove_start = start_line + 1;
        let remove_end_inclusive = end_line; // inclusive

        let text_len = text.len();
        let delta = text_len as isize - (old_end as isize - start as isize);

        let new_starts: Vec<usize> = text
            .as_bytes()
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'\n')
            .map(|(pos, _)| start + pos + 1)
            .collect();

        if remove_start <= remove_end_inclusive {
            self.line_starts.drain(remove_start..=remove_end_inclusive);
        }

        for s in self.line_starts.iter_mut().skip(remove_start) {
            *s = (*s as isize + delta) as usize;
        }

        self.line_starts
            .splice(remove_start..remove_start, new_starts);
    }
}

impl PartialEq for Buffer {
    fn eq(&self, other: &Self) -> bool {
        self.len_bytes() == other.len_bytes() && self.rope.bytes().eq(other.rope.bytes())
    }
}

impl Eq for Buffer {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_buffer() {
        let b = Buffer::empty();
        assert_eq!(b.len_bytes(), 0);
        assert_eq!(b.line_count(), 1);
        assert_eq!(b.line_range(0), 0..0);
    }

    #[test]
    fn lines_and_ranges() {
        let b = Buffer::from_text("a\nb\nc");
        assert_eq!(b.line_count(), 3);
        assert_eq!(b.line_range(0), 0..1);
        assert_eq!(b.line_range(1), 2..3);
        assert_eq!(b.line_range(2), 4..5);
        assert_eq!(b.byte_to_line(0), 0);
        assert_eq!(b.byte_to_line(1), 0);
        assert_eq!(b.byte_to_line(2), 1);
        assert_eq!(b.byte_to_line(5), 2);
    }

    #[test]
    fn trailing_newline() {
        let b = Buffer::from_text("a\n");
        assert_eq!(b.line_count(), 2);
        assert_eq!(b.line_range(0), 0..1);
        assert_eq!(b.line_range(1), 2..2);
    }

    #[test]
    fn replace_splits_and_joins_lines() {
        let mut b = Buffer::from_text("a\nb\nc");
        b.replace(1..2, "\n\n"); // replace the first newline with two newlines
        assert_eq!(b.to_string(), "a\n\nb\nc");
        assert_eq!(b.line_count(), 4);
        assert_eq!(b.line_range(0), 0..1);
        assert_eq!(b.line_range(1), 2..2);
        assert_eq!(b.line_range(2), 3..4);
        assert_eq!(b.line_range(3), 5..6);

        b.replace(1..3, ""); // join a and b back together
        assert_eq!(b.to_string(), "ab\nc");
        assert_eq!(b.line_count(), 2);
        assert_eq!(b.line_range(0), 0..2);
        assert_eq!(b.line_range(1), 3..4);
    }

    #[test]
    fn insert_at_start() {
        let mut b = Buffer::from_text("a\nb");
        b.replace(0..0, "x\n");
        assert_eq!(b.to_string(), "x\na\nb");
        assert_eq!(b.line_count(), 3);
        assert_eq!(b.line_range(0), 0..1);
        assert_eq!(b.line_range(1), 2..3);
        assert_eq!(b.line_range(2), 4..5);
    }

    #[test]
    fn remove_newline() {
        let mut b = Buffer::from_text("a\nb");
        b.replace(1..2, "");
        assert_eq!(b.to_string(), "ab");
        assert_eq!(b.line_count(), 1);
        assert_eq!(b.line_range(0), 0..2);
    }

    #[test]
    fn clear_buffer() {
        let mut b = Buffer::from_text("a\nb");
        b.clear();
        assert!(b.is_empty());
        assert_eq!(b.line_count(), 1);
    }

    #[test]
    fn equality_and_clone() {
        let a = Buffer::from_text("hello\nworld");
        let b = a.clone();
        assert_eq!(a, b);
        let mut c = a.clone();
        c.replace(0..0, "!");
        assert_ne!(a, c);
    }
}
