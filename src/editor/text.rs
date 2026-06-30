use super::*;
use unicode_segmentation::UnicodeSegmentation;

impl DraftApp {
    pub(crate) fn content_changed(&mut self) {
        self.edit_generation = self.edit_generation.wrapping_add(1);
        self.shaped_cache = None;
    }

    pub(super) fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.buffer.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    pub(super) fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.buffer.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    pub(super) fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub(super) fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    pub(super) fn previous_boundary(&self, offset: usize) -> usize {
        if offset == 0 {
            return 0;
        }
        let mut window_start = offset.saturating_sub(1024);
        loop {
            window_start = self.buffer.floor_char_boundary(window_start);
            let slice = self.buffer.slice(window_start..offset);
            if let Some((idx, _)) = slice.grapheme_indices(true).next_back() {
                return window_start + idx;
            }
            if window_start == 0 {
                return 0;
            }
            window_start = window_start.saturating_sub(1024);
        }
    }

    pub(super) fn next_boundary(&self, offset: usize) -> usize {
        let len = self.buffer.len_bytes();
        if offset >= len {
            return len;
        }
        let mut window_end = (offset + 1024).min(len);
        loop {
            window_end = self.buffer.floor_char_boundary(window_end);
            if window_end <= offset {
                window_end = (window_end + 1024).min(len);
                continue;
            }
            let slice = self.buffer.slice(offset..window_end);
            if let Some((idx, _)) = slice.grapheme_indices(true).find(|(idx, _)| *idx > 0) {
                return offset + idx;
            }
            if window_end == len {
                return len;
            }
            window_end = (window_end + 1024).min(len);
        }
    }

    pub(super) fn clamp_to_boundary(&self, offset: usize) -> usize {
        if offset >= self.buffer.len_bytes() || self.buffer.is_char_boundary(offset) {
            offset.min(self.buffer.len_bytes())
        } else {
            self.previous_boundary(offset)
        }
    }

    pub(super) fn word_range_at(&self, offset: usize) -> Range<usize> {
        let offset = self.clamp_to_boundary(offset);
        let Some((mut start, ch)) = self.word_char_at(offset) else {
            return offset..offset;
        };
        let class = WordCharClass::of(ch);
        let line_idx = self.buffer.byte_to_line(start);
        let line_range = self.buffer.line_range(line_idx);
        let line_text = self.buffer.slice(line_range.clone());

        while let Some((idx, ch)) = line_text[..start - line_range.start]
            .char_indices()
            .next_back()
        {
            if WordCharClass::of(ch) != class {
                break;
            }
            start = line_range.start + idx;
        }

        let mut end = start;
        while let Some(ch) = line_text[end - line_range.start..].chars().next() {
            if WordCharClass::of(ch) != class {
                break;
            }
            end += ch.len_utf8();
        }

        start..end
    }

    fn word_char_at(&self, offset: usize) -> Option<(usize, char)> {
        let offset = self.clamp_to_boundary(offset);
        let line_idx = self.buffer.byte_to_line(offset);
        let line_range = self.buffer.line_range(line_idx);
        let line_text = self.buffer.slice(line_range.clone());
        let local = offset - line_range.start;
        let next = line_text[local..].chars().next();
        let previous = line_text[..local].char_indices().next_back();

        match (previous, next) {
            (_, Some(ch)) if offset == 0 => Some((offset, ch)),
            (Some((idx, prev)), None) => Some((line_range.start + idx, prev)),
            (Some((idx, prev)), Some(ch)) => {
                let next_class = WordCharClass::of(ch);
                let previous_class = WordCharClass::of(prev);
                if next_class == WordCharClass::Whitespace
                    && previous_class != WordCharClass::Whitespace
                {
                    Some((line_range.start + idx, prev))
                } else {
                    Some((offset, ch))
                }
            }
            (_, Some(ch)) => Some((offset, ch)),
            _ => None,
        }
    }

    pub(super) fn paragraph_range_at(&self, offset: usize) -> Range<usize> {
        let offset = self.clamp_to_boundary(offset);
        let mut line_index = self.buffer.byte_to_line(offset);
        let len = self.buffer.len_bytes();
        let line_count = self.buffer.line_count();

        let line_range = self.buffer.line_range(line_index);
        if line_range.is_empty()
            && line_range.start == len
            && line_index > 0
            && !self.buffer.line_text(line_index - 1).trim().is_empty()
        {
            line_index -= 1;
        }

        if self.buffer.line_text(line_index).trim().is_empty() {
            return self.buffer.line_start(line_index)
                ..self.buffer.line_end_including_newline(line_index);
        }

        let mut start_line = line_index;
        while start_line > 0 && !self.buffer.line_text(start_line - 1).trim().is_empty() {
            start_line -= 1;
        }

        let mut end_line = line_index;
        while end_line + 1 < line_count && !self.buffer.line_text(end_line + 1).trim().is_empty() {
            end_line += 1;
        }

        self.buffer.line_start(start_line)..self.buffer.line_end_including_newline(end_line)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WordCharClass {
    Word,
    Whitespace,
    Punctuation,
}

impl WordCharClass {
    fn of(ch: char) -> Self {
        if ch.is_alphanumeric() || ch == '_' {
            Self::Word
        } else if ch.is_whitespace() {
            Self::Whitespace
        } else {
            Self::Punctuation
        }
    }
}
