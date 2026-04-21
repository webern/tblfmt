use anyhow::{Result, bail};
use comrak::nodes::NodeValue;
use comrak::{Arena, Options, parse_document};
use unicode_width::UnicodeWidthStr;

/// Format all markdown tables in the input, leaving everything else unchanged.
pub fn format_tables(input: &str) -> Result<String> {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;

    let root = parse_document(&arena, input, &options);

    // Collect table source ranges (start_line, end_line) using comrak's AST.
    let mut table_ranges: Vec<(usize, usize)> = Vec::new();
    collect_table_ranges(root, &mut table_ranges);

    if table_ranges.is_empty() {
        return Ok(input.to_string());
    }

    let lines: Vec<&str> = input.lines().collect();
    let mut result = String::with_capacity(input.len());
    let mut current_line = 0;

    for (start, end) in &table_ranges {
        let start = *start;
        let end = *end;

        if end >= lines.len() {
            bail!(
                "table range ({start}..{end}) exceeds line count ({})",
                lines.len()
            );
        }

        // Copy non-table lines before this table.
        for line in lines.iter().take(start).skip(current_line) {
            result.push_str(line);
            result.push('\n');
        }

        // Parse and reformat the table lines.
        let table_lines: Vec<&str> = (start..=end).map(|i| lines[i]).collect();
        let formatted = format_table(&table_lines)?;
        result.push_str(&formatted);

        current_line = end + 1;
    }

    // Copy remaining lines after last table.
    for line in lines.iter().skip(current_line) {
        result.push_str(line);
        result.push('\n');
    }

    // Preserve the original trailing newline behavior.
    if input.ends_with('\n') && !result.ends_with('\n') {
        result.push('\n');
    } else if !input.ends_with('\n') && result.ends_with('\n') {
        result.pop();
    }

    Ok(result)
}

fn collect_table_ranges<'a>(
    node: &'a comrak::nodes::AstNode<'a>,
    ranges: &mut Vec<(usize, usize)>,
) {
    let data = node.data.borrow();
    if let NodeValue::Table(_) = data.value {
        let sourcepos = data.sourcepos;
        if sourcepos.start.line > 0 && sourcepos.end.line > 0 {
            // comrak lines are 1-based, convert to 0-based.
            ranges.push((sourcepos.start.line - 1, sourcepos.end.line - 1));
        }
        return; // Don't recurse into table children.
    }
    drop(data);

    for child in node.children() {
        collect_table_ranges(child, ranges);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Alignment {
    None,
    Left,
    Right,
    Center,
}

/// Parse a single table from its source lines and produce formatted output.
fn format_table(lines: &[&str]) -> Result<String> {
    if lines.len() < 2 {
        bail!("table must have at least a header and separator row");
    }

    // Parse the separator row to determine alignments.
    let sep_line = lines[1];
    let sep_cells = split_row(sep_line);
    let alignments: Vec<Alignment> = sep_cells.iter().map(|c| parse_alignment(c)).collect();
    let num_cols = alignments.len();

    if num_cols == 0 {
        bail!("table has no columns");
    }

    // Parse all data rows (header + body, skipping separator).
    let mut rows: Vec<Vec<String>> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i == 1 {
            continue; // Skip separator.
        }
        let cells: Vec<String> = split_row(line)
            .into_iter()
            .map(|c| c.trim().to_string())
            .collect();
        rows.push(cells);
    }

    // Ensure all rows have the same number of columns.
    for row in &mut rows {
        row.resize(num_cols, String::new());
        row.truncate(num_cols);
    }

    // Calculate max content width per column using display width, not byte length.
    let mut col_widths: Vec<usize> = vec![0; num_cols];
    for row in &rows {
        for (col, cell) in row.iter().enumerate() {
            col_widths[col] = col_widths[col].max(cell.width());
        }
    }

    // Minimum content width of 1 so separator is at least `---`.
    for w in &mut col_widths {
        if *w < 1 {
            *w = 1;
        }
    }

    let mut result = String::new();

    // Format header row.
    result.push_str(&format_data_row(&rows[0], &col_widths, &alignments));
    result.push('\n');

    // Format separator row.
    result.push_str(&format_separator_row(&col_widths, &alignments));
    result.push('\n');

    // Format body rows.
    for row in &rows[1..] {
        result.push_str(&format_data_row(row, &col_widths, &alignments));
        result.push('\n');
    }

    Ok(result)
}

fn split_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();

    // Strip leading and trailing pipes.
    let inner = if trimmed.starts_with('|') && trimmed.ends_with('|') {
        &trimmed[1..trimmed.len() - 1]
    } else if let Some(s) = trimmed.strip_prefix('|') {
        s
    } else if let Some(s) = trimmed.strip_suffix('|') {
        s
    } else {
        trimmed
    };

    inner.split('|').map(|s| s.to_string()).collect()
}

fn parse_alignment(cell: &str) -> Alignment {
    let t = cell.trim();
    let left = t.starts_with(':');
    let right = t.ends_with(':');
    match (left, right) {
        (true, true) => Alignment::Center,
        (true, false) => Alignment::Left,
        (false, true) => Alignment::Right,
        (false, false) => Alignment::None,
    }
}

fn format_data_row(cells: &[String], widths: &[usize], alignments: &[Alignment]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (i, cell) in cells.iter().enumerate() {
        let width = widths[i];
        let aligned = align_cell(cell, width, alignments[i]);
        parts.push(format!(" {aligned} "));
    }
    format!("|{}|", parts.join("|"))
}

fn format_separator_row(widths: &[usize], alignments: &[Alignment]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (i, &width) in widths.iter().enumerate() {
        // Total width between pipes = content width + 2 (for padding spaces in data rows).
        let total = width + 2;
        let sep = match alignments[i] {
            Alignment::None => "-".repeat(total),
            Alignment::Left => format!(":{}", "-".repeat(total - 1)),
            Alignment::Right => format!("{}:", "-".repeat(total - 1)),
            Alignment::Center => format!(":{}:", "-".repeat(total - 2)),
        };
        parts.push(sep);
    }
    format!("|{}|", parts.join("|"))
}

fn align_cell(content: &str, width: usize, alignment: Alignment) -> String {
    let len = content.width();
    if len >= width {
        return content.to_string();
    }
    let pad = width - len;
    match alignment {
        Alignment::Right => format!("{}{}", " ".repeat(pad), content),
        Alignment::Center => {
            let left_pad = pad / 2;
            let right_pad = pad - left_pad;
            format!(
                "{}{}{}",
                " ".repeat(left_pad),
                content,
                " ".repeat(right_pad)
            )
        }
        _ => format!("{}{}", content, " ".repeat(pad)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_tables() {
        let input = "# Hello\n\nSome paragraph.\n";
        assert_eq!(format_tables(input).unwrap(), input);
    }

    #[test]
    fn simple_table() {
        let input = "\
|Name|Age|City|
|---|---|---|
|Alice|30|NYC|
|Bob|25|LA|
";
        let expected = "\
| Name  | Age | City |
|-------|-----|------|
| Alice | 30  | NYC  |
| Bob   | 25  | LA   |
";
        assert_eq!(format_tables(input).unwrap(), expected);
    }

    #[test]
    fn multibyte_col_width_over_wide() {
        // em dash in the widest cell makes col_widths use byte length (3) instead of display
        // width (1), setting the column 2 units wider than needed and over-padding other cells.
        let input = "\
| A | Section |
|---|---------|
| x | Foo — Bar |
| y | Baz |
";
        let expected = "\
| A | Section   |
|---|-----------|
| x | Foo — Bar |
| y | Baz       |
";
        assert_eq!(format_tables(input).unwrap(), expected);
    }

    #[test]
    fn multibyte_cell_under_padded() {
        // em dash in a non-widest cell is padded using byte length (3) instead of display
        // width (1), producing 2 fewer trailing spaces than required.
        let input = "\
| Config | Issue |
|--------|-------|
| foo | [#1377] |
| bar | — |
";
        let expected = "\
| Config | Issue   |
|--------|---------|
| foo    | [#1377] |
| bar    | —       |
";
        assert_eq!(format_tables(input).unwrap(), expected);
    }

    #[test]
    fn table_with_alignment() {
        let input = "\
|Left|Center|Right|
|:---|:---:|---:|
|a|b|c|
";
        let expected = "\
| Left | Center | Right |
|:-----|:------:|------:|
| a    |   b    |     c |
";
        assert_eq!(format_tables(input).unwrap(), expected);
    }

    #[test]
    fn preserves_surrounding_content() {
        let input = "\
# Title

Some text.

|A|B|
|---|---|
|1|2|

More text.
";
        let expected = "\
# Title

Some text.

| A | B |
|---|---|
| 1 | 2 |

More text.
";
        assert_eq!(format_tables(input).unwrap(), expected);
    }
}
