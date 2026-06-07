use super::*;

pub(super) fn visual_ranges(line: &WrappedLine, start_offset: usize) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for boundary in line.wrap_boundaries() {
        let end = line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index;
        ranges.push(start_offset + start..start_offset + end);
        start = end;
    }
    ranges.push(start_offset + start..start_offset + line.len());
    ranges
}

pub(super) fn visual_index_for_offset(lines: &[LineLayoutCache], offset: usize) -> usize {
    if let Some(index) = lines.iter().position(|line| offset == line.start) {
        return index;
    }

    lines
        .iter()
        .position(|line| offset > line.start && offset <= line.end)
        .unwrap_or_else(|| lines.len().saturating_sub(1))
}

pub(super) fn x_for_offset(line: &LineLayoutCache, offset: usize, line_height: Pixels) -> Pixels {
    let offset = offset
        .clamp(line.start, line.end)
        .saturating_sub(line.line_start);
    let row_start = line.start.saturating_sub(line.line_start);
    if offset == row_start && line.visual_index > 0 {
        return px(0.);
    }

    line.line
        .position_for_index(offset, line_height)
        .map(|position| position.x)
        .unwrap_or(px(0.))
}

pub(super) fn offset_for_visual_x(line: &LineLayoutCache, x: Pixels, line_height: Pixels) -> usize {
    let y = line_height * line.visual_index;
    let relative = line
        .line
        .closest_index_for_position(point(x, y), line_height)
        .unwrap_or_else(|index| index);
    line.line_start + relative
}

pub(super) fn marked_runs(
    base_run: &TextRun,
    marked_range: &Option<Range<usize>>,
    line_range: &Range<usize>,
) -> Vec<TextRun> {
    let Some(marked_range) = marked_range else {
        return if base_run.len > 0 {
            vec![base_run.clone()]
        } else {
            Vec::new()
        };
    };

    let start = marked_range.start.max(line_range.start);
    let end = marked_range.end.min(line_range.end);
    if start >= end {
        return if base_run.len > 0 {
            vec![base_run.clone()]
        } else {
            Vec::new()
        };
    }

    vec![
        TextRun {
            len: start - line_range.start,
            ..base_run.clone()
        },
        TextRun {
            len: end - start,
            underline: Some(UnderlineStyle {
                color: Some(base_run.color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..base_run.clone()
        },
        TextRun {
            len: line_range.end - end,
            ..base_run.clone()
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

pub(super) fn selection_includes_newline(selection: &Range<usize>, line: &Range<usize>) -> bool {
    selection.start <= line.end && selection.end > line.end
}
