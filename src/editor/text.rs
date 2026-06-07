use super::*;

impl DraftApp {
    pub(super) fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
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

        for ch in self.content.chars() {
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
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    pub(super) fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    pub(super) fn clamp_to_boundary(&self, offset: usize) -> usize {
        if offset >= self.content.len() || self.content.is_char_boundary(offset) {
            offset.min(self.content.len())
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

        while let Some((idx, ch)) = self.content[..start].char_indices().next_back() {
            if WordCharClass::of(ch) != class {
                break;
            }
            start = idx;
        }

        let mut end = start;
        while let Some(ch) = self.content[end..].chars().next() {
            if WordCharClass::of(ch) != class {
                break;
            }
            end += ch.len_utf8();
        }

        start..end
    }

    fn word_char_at(&self, offset: usize) -> Option<(usize, char)> {
        let next = self.content[offset..].chars().next();
        let previous = self.content[..offset].char_indices().next_back();

        match (previous, next) {
            (_, Some(ch)) if offset == 0 => Some((offset, ch)),
            (Some((idx, prev)), None) => Some((idx, prev)),
            (Some((idx, prev)), Some(ch)) => {
                let next_class = WordCharClass::of(ch);
                let previous_class = WordCharClass::of(prev);
                if next_class == WordCharClass::Whitespace
                    && previous_class != WordCharClass::Whitespace
                {
                    Some((idx, prev))
                } else {
                    Some((offset, ch))
                }
            }
            (_, Some(ch)) => Some((offset, ch)),
            _ => None,
        }
    }

    pub(super) fn paragraph_range_at(&self, offset: usize) -> Range<usize> {
        let lines = line_ranges(&self.content);
        let offset = self.clamp_to_boundary(offset);
        let mut line_index = lines
            .iter()
            .position(|line| offset >= line.start && offset <= line.end)
            .unwrap_or_else(|| lines.len().saturating_sub(1));

        if lines[line_index].is_empty()
            && lines[line_index].start == self.content.len()
            && line_index > 0
            && !self.content[lines[line_index - 1].clone()]
                .trim()
                .is_empty()
        {
            line_index -= 1;
        }

        if self.content[lines[line_index].clone()].trim().is_empty() {
            return lines[line_index].start
                ..line_end_with_newline(&lines[line_index], &self.content);
        }

        let mut start_line = line_index;
        while start_line > 0
            && !self.content[lines[start_line - 1].clone()]
                .trim()
                .is_empty()
        {
            start_line -= 1;
        }

        let mut end_line = line_index;
        while end_line + 1 < lines.len()
            && !self.content[lines[end_line + 1].clone()].trim().is_empty()
        {
            end_line += 1;
        }

        lines[start_line].start..line_end_with_newline(&lines[end_line], &self.content)
    }
}

pub(super) fn line_ranges(content: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for line in content.split('\n') {
        let end = start + line.len();
        ranges.push(start..end);
        start = end + 1;
    }
    if ranges.is_empty() {
        ranges.push(0..0);
    }
    ranges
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

pub(super) fn line_end_with_newline(line: &Range<usize>, content: &str) -> usize {
    if line.end < content.len() && content[line.end..].starts_with('\n') {
        line.end + 1
    } else {
        line.end
    }
}
