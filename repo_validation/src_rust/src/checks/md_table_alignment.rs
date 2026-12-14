// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Checks that the columns of every Markdown table line up in plain text.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use std::fs;

const MESSAGE: &str = "table columns are not aligned in plain text";
const EXTRA_CELLS_MESSAGE: &str = "table row has more cells than the header, and rendered Markdown drops the extra cells; \
     replace or escape (\\|) a | inside a cell, or give a header cell that spans columns its own empty cells";

pub struct MdTableAlignment;

impl MdTableAlignment {
    pub fn new() -> Self {
        Self
    }
}

/// One line of a file: its text and the line ending after it (`"\r\n"`, `"\n"` or `""`).
struct Line<'a> {
    text: &'a str,
    ending: &'a str,
}

fn split_lines(content: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut rest = content;
    while !rest.is_empty() {
        let (line, ending_len) = match rest.find('\n') {
            Some(newline) if newline > 0 && rest.as_bytes()[newline - 1] == b'\r' => {
                (&rest[..newline - 1], 2)
            }
            Some(newline) => (&rest[..newline], 1),
            None => (rest, 0),
        };
        let end = line.len() + ending_len;
        lines.push(Line {
            text: line,
            ending: &rest[line.len()..end],
        });
        rest = &rest[end..];
    }
    lines
}

/// A fence that opens a code block: its character (`` ` `` or `~`) and length.
fn fence_of(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let length = trimmed.chars().take_while(|&c| c == first).count();
    (length >= 3).then_some((first, length))
}

fn is_table_row(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

/// The number of columns `c` takes in a terminal or editor, as `wcwidth` counts them: 0 for
/// combining marks and other zero-width characters, 2 for wide East Asian characters and emoji,
/// and 1 for the rest.
fn char_width(c: char) -> usize {
    let code = u32::from(c);
    const ZERO: &[(u32, u32)] = &[
        (0x0300, 0x036F),
        (0x200B, 0x200F),
        (0x20D0, 0x20FF),
        (0xFE00, 0xFE0F),
        (0xFE20, 0xFE2F),
    ];
    const WIDE: &[(u32, u32)] = &[
        (0x1100, 0x115F),
        (0x231A, 0x231B),
        (0x23E9, 0x23EC),
        (0x23F0, 0x23F0),
        (0x23F3, 0x23F3),
        (0x25FD, 0x25FE),
        (0x2614, 0x2615),
        (0x2648, 0x2653),
        (0x267F, 0x267F),
        (0x2693, 0x2693),
        (0x26A1, 0x26A1),
        (0x26AA, 0x26AB),
        (0x26BD, 0x26BE),
        (0x26C4, 0x26C5),
        (0x26CE, 0x26CE),
        (0x26D4, 0x26D4),
        (0x26EA, 0x26EA),
        (0x26F2, 0x26F3),
        (0x26F5, 0x26F5),
        (0x26FA, 0x26FA),
        (0x26FD, 0x26FD),
        (0x2705, 0x2705),
        (0x270A, 0x270B),
        (0x2728, 0x2728),
        (0x274C, 0x274C),
        (0x274E, 0x274E),
        (0x2753, 0x2755),
        (0x2757, 0x2757),
        (0x2795, 0x2797),
        (0x27B0, 0x27B0),
        (0x27BF, 0x27BF),
        (0x2B1B, 0x2B1C),
        (0x2B50, 0x2B50),
        (0x2B55, 0x2B55),
        (0x2E80, 0x303E),
        (0x3041, 0x33FF),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xA000, 0xA4CF),
        (0xAC00, 0xD7A3),
        (0xF900, 0xFAFF),
        (0xFE30, 0xFE4F),
        (0xFF00, 0xFF60),
        (0xFFE0, 0xFFE6),
        (0x1F300, 0x1F64F),
        (0x1F680, 0x1F6FF),
        (0x1F900, 0x1F9FF),
        (0x1FA70, 0x1FAFF),
        (0x20000, 0x3FFFD),
    ];
    let within = |ranges: &[(u32, u32)]| {
        ranges
            .iter()
            .any(|&(low, high)| (low..=high).contains(&code))
    };
    if within(ZERO) {
        0
    } else if within(WIDE) {
        2
    } else {
        1
    }
}

/// The number of columns `text` takes (see [`char_width`]).
fn text_width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// The pipes that separate cells: every `|` not escaped by an odd number of backslashes. Returns
/// each pipe's char offset and the column it is displayed in.
fn pipes(line: &str) -> Vec<(usize, usize)> {
    let mut pipes = Vec::new();
    let mut backslashes = 0usize;
    let mut column = 0usize;
    for (offset, c) in line.chars().enumerate() {
        if c == '|' && backslashes.is_multiple_of(2) {
            pipes.push((offset, column));
        }
        backslashes = if c == '\\' { backslashes + 1 } else { 0 };
        column += char_width(c);
    }
    pipes
}

/// The char offsets of the pipes that separate cells (see [`pipes`]).
fn pipe_offsets(line: &str) -> Vec<usize> {
    pipes(line).into_iter().map(|(offset, _)| offset).collect()
}

/// The display columns of the pipes that separate cells (see [`pipes`]).
fn pipe_columns(line: &str) -> Vec<usize> {
    pipes(line).into_iter().map(|(_, column)| column).collect()
}

/// The cells of a row, without the pipes around them or the spaces at their ends.
fn cells(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.trim_end().chars().collect();
    let pipes = pipe_offsets(&chars.iter().collect::<String>());
    let mut cells: Vec<String> = pipes
        .windows(2)
        .map(|pair| {
            chars[pair[0] + 1..pair[1]]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        })
        .collect();
    if let Some(&last) = pipes.last() {
        if last + 1 < chars.len() {
            cells.push(
                chars[last + 1..]
                    .iter()
                    .collect::<String>()
                    .trim()
                    .to_string(),
            );
        }
    }
    cells
}

fn is_delimiter_cell(cell: &str) -> bool {
    let dashes = cell.trim_start_matches(':').trim_end_matches(':');
    !dashes.is_empty() && dashes.chars().all(|c| c == '-') && cell.len() - dashes.len() <= 2
}

fn is_delimiter_row(line: &str) -> bool {
    let cells = cells(line);
    !cells.is_empty() && cells.iter().all(|cell| is_delimiter_cell(cell))
}

/// Whether a table already lines up: every row has its pipes in the same display columns, ends
/// with a pipe, and each delimiter cell is dashes (with any alignment colons) that fill the cell,
/// with at most one space on either side.
fn is_aligned(rows: &[&str]) -> bool {
    let first = pipe_columns(rows[0].trim_end());
    if first.len() < 2 {
        return false;
    }
    let all_same = rows.iter().all(|row| {
        let trimmed = row.trim_end();
        let columns = pipe_columns(trimmed);
        columns == first && columns.last() == Some(&(text_width(trimmed) - 1))
    });
    if !all_same {
        return false;
    }
    let delimiter = rows[1].trim_end();
    let chars: Vec<char> = delimiter.chars().collect();
    pipe_offsets(delimiter).windows(2).all(|pair| {
        let cell: String = chars[pair[0] + 1..pair[1]].iter().collect();
        let inner = cell.strip_prefix(' ').unwrap_or(&cell);
        let inner = inner.strip_suffix(' ').unwrap_or(inner);
        is_delimiter_cell(inner)
    })
}

/// The column alignment that a delimiter cell's colons set.
#[derive(Clone, Copy)]
struct Colons {
    left: bool,
    right: bool,
}

/// Rewrites a table so that its columns line up, keeping the first row's indentation, each
/// column's alignment colons and the delimiter row's style (spaces around the dashes or not).
fn align(rows: &[&str]) -> Vec<String> {
    let indent: String = rows[0].chars().take_while(|c| c.is_whitespace()).collect();
    let table: Vec<Vec<String>> = rows.iter().map(|row| cells(row)).collect();
    let columns = table.iter().map(Vec::len).max().unwrap_or(0);
    let colons: Vec<Colons> = (0..columns)
        .map(|column| {
            let cell = table[1].get(column).map(String::as_str).unwrap_or("-");
            Colons {
                left: cell.starts_with(':'),
                right: cell.ends_with(':') && cell.len() > 1,
            }
        })
        .collect();
    let spaced = rows[1]
        .trim_start()
        .strip_prefix('|')
        .is_some_and(|rest| rest.starts_with(' '));
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            let content = table
                .iter()
                .enumerate()
                .filter(|&(row, _)| row != 1)
                .filter_map(|(_, cells)| cells.get(column))
                .map(|cell| text_width(cell))
                .max()
                .unwrap_or(0);
            let colon_count = usize::from(colons[column].left) + usize::from(colons[column].right);
            // At least one dash between the colons.
            let minimum = if spaced {
                colon_count + 1
            } else {
                colon_count.saturating_sub(1)
            };
            content.max(minimum)
        })
        .collect();

    table
        .iter()
        .enumerate()
        .map(|(row, cells)| {
            let mut line = format!("{indent}|");
            for (column, &width) in widths.iter().enumerate() {
                if row == 1 {
                    let Colons { left, right } = colons[column];
                    let dashes = if spaced { width } else { width + 2 }
                        - usize::from(left)
                        - usize::from(right);
                    let cell = format!(
                        "{}{}{}",
                        if left { ":" } else { "" },
                        "-".repeat(dashes),
                        if right { ":" } else { "" }
                    );
                    if spaced {
                        line.push_str(&format!(" {cell} |"));
                    } else {
                        line.push_str(&format!("{cell}|"));
                    }
                } else {
                    let cell = cells.get(column).map(String::as_str).unwrap_or("");
                    let padding = width - text_width(cell);
                    line.push_str(&format!(" {cell}{} |", " ".repeat(padding)));
                }
            }
            line
        })
        .collect()
}

/// A table: the index of its first line, and its rows.
struct Table<'a> {
    start: usize,
    rows: Vec<&'a str>,
}

/// Why a table fails the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    /// The columns don't line up. `--fix` aligns them.
    Misaligned,
    /// The row at this index in the table has more cells than the header row, so rendered Markdown
    /// drops its extra cells. A cell holds a literal `|`, or the table is drawn with cells that span
    /// columns, such as a byte layout whose header cells span several fields. `--fix` can't tell
    /// which pipes are columns, so a person fixes it.
    ExtraCells(usize),
}

fn problem(table: &Table) -> Option<Problem> {
    let header = cells(table.rows[0]).len();
    if let Some(row) = table.rows.iter().position(|row| cells(row).len() > header) {
        return Some(Problem::ExtraCells(row));
    }
    (!is_aligned(&table.rows)).then_some(Problem::Misaligned)
}

/// The tables of a Markdown file: runs of lines that start with `|` whose second line is a
/// delimiter row, outside fenced code blocks.
fn tables<'a>(lines: &[Line<'a>]) -> Vec<Table<'a>> {
    let mut tables = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut index = 0;
    while index < lines.len() {
        let text = lines[index].text;
        if let Some((fence_char, fence_len)) = fence {
            let closing = fence_of(text).is_some_and(|(c, len)| {
                c == fence_char && len >= fence_len && text.trim().chars().all(|x| x == c)
            });
            if closing {
                fence = None;
            }
            index += 1;
            continue;
        }
        if let Some(opening) = fence_of(text) {
            fence = Some(opening);
            index += 1;
            continue;
        }
        if is_table_row(text) {
            let start = index;
            while index < lines.len() && is_table_row(lines[index].text) {
                index += 1;
            }
            let rows: Vec<&str> = lines[start..index].iter().map(|line| line.text).collect();
            if rows.len() >= 2 && is_delimiter_row(rows[1]) {
                tables.push(Table { start, rows });
            }
            continue;
        }
        index += 1;
    }
    tables
}

impl Check for MdTableAlignment {
    fn name(&self) -> &'static str {
        "md_table_alignment"
    }

    fn description(&self) -> &str {
        "Validates that Markdown table columns are aligned in plain text"
    }

    fn file_types(&self) -> u32 {
        FILE_TYPE_MD
    }

    fn requires_devdoc(&self) -> bool {
        false
    }

    fn init(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }

    fn check_file(&mut self, file: &FileInfo, config: &ValidatorConfig) -> Vec<Output> {
        let Ok(content) = std::str::from_utf8(&file.content) else {
            return Vec::new();
        };
        let lines = split_lines(content);
        let found: Vec<(Table, Problem)> = tables(&lines)
            .into_iter()
            .filter_map(|table| problem(&table).map(|problem| (table, problem)))
            .collect();

        let mut outputs = Vec::new();
        if config.fix_mode {
            let misaligned: Vec<&Table> = found
                .iter()
                .filter(|(_, problem)| *problem == Problem::Misaligned)
                .map(|(table, _)| table)
                .collect();
            if !misaligned.is_empty() {
                let mut fixed: Vec<String> =
                    lines.iter().map(|line| line.text.to_string()).collect();
                for table in &misaligned {
                    for (offset, row) in align(&table.rows).into_iter().enumerate() {
                        fixed[table.start + offset] = row;
                    }
                }
                let mut new_content = String::with_capacity(content.len());
                for (line, text) in lines.iter().zip(&fixed) {
                    new_content.push_str(text);
                    new_content.push_str(line.ending);
                }
                if fs::write(&file.path, new_content).is_ok() {
                    outputs.push(Output::note(format!(
                        "  [FIXED] {} - aligned {} table(s)",
                        file.relative_path,
                        misaligned.len()
                    )));
                }
            }
        }

        for (table, problem) in &found {
            let (line, message) = match problem {
                Problem::Misaligned if config.fix_mode => continue,
                Problem::Misaligned => (table.start + 1, MESSAGE),
                Problem::ExtraCells(row) => (table.start + row + 1, EXTRA_CELLS_MESSAGE),
            };
            outputs.push(Output::Finding {
                text: format!("  [ERROR] {}:{} - {}", file.relative_path, line, message),
                finding: Finding {
                    check: self.name(),
                    severity: Severity::Error,
                    path: Some(slash_path(&file.relative_path)),
                    line: Some(line),
                    message: message.to_string(),
                },
            });
        }
        outputs
    }

    fn finalize(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn findings_in(content: &str) -> Vec<usize> {
        let lines = split_lines(content);
        tables(&lines)
            .into_iter()
            .filter_map(|table| match problem(&table)? {
                Problem::Misaligned => Some(table.start + 1),
                Problem::ExtraCells(row) => Some(table.start + row + 1),
            })
            .collect()
    }

    fn aligned(content: &str) -> String {
        let lines = split_lines(content);
        let mut fixed: Vec<String> = lines.iter().map(|line| line.text.to_string()).collect();
        for table in tables(&lines) {
            if problem(&table) != Some(Problem::Misaligned) {
                continue;
            }
            for (offset, row) in align(&table.rows).into_iter().enumerate() {
                fixed[table.start + offset] = row;
            }
        }
        lines
            .iter()
            .zip(&fixed)
            .map(|(line, text)| format!("{text}{}", line.ending))
            .collect()
    }

    fn config(fix_mode: bool) -> ValidatorConfig {
        ValidatorConfig {
            repo_root: "repo".to_string(),
            exclude_folders: Vec::new(),
            fix_mode,
            submodule_sha: None,
        }
    }

    #[test]
    fn aligned_tables_in_both_delimiter_styles_pass() {
        // arrange
        let content = "\
| Name | Value |
|------|-------|
| a    | 1     |

| Name | Value |
| ---- | ----- |
| a    | 1     |
";

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_misaligned_table_is_reported_at_its_first_row() {
        // arrange
        let content = "Text\n\n| Name | Value |\n|---|---|\n| a | 1 |\n";

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(findings, [3]);
    }

    #[test]
    fn a_table_whose_delimiter_dashes_do_not_fill_the_cells_is_reported() {
        // arrange
        let content = "| Name | Value |\n| -    | -     |\n| a    | 1     |\n";

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(findings, [1]);
    }

    #[test]
    fn a_table_with_rows_that_do_not_end_with_a_pipe_is_reported() {
        // arrange
        let content = "| Name | Value\n|------|------\n| a    | 1\n";

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(findings, [1]);
    }

    #[test]
    fn tables_in_fenced_code_blocks_are_ignored() {
        // arrange
        let content = "```\n| a | b |\n|---|---|\n| long cell | x |\n```\n~~~~\n| a |\n|---|\n~~~\n| b |\n~~~~\n";

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn pipe_lines_without_a_delimiter_row_are_not_a_table() {
        // arrange
        let content = "| one | two |\n| three |\n";

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_row_with_a_literal_pipe_in_a_cell_is_reported_and_not_aligned() {
        // arrange
        // "1|2" means "1 or 2"; the value row has more cells than the header
        let content = "|              | Type | Correlation ID |\n|--------------|------|----------------|\n| size (bytes) | 1    | 8              |\n| value        | 1|2  | varies         |\n";

        // act
        let findings = findings_in(content);
        let fixed = aligned(content);

        // assert
        assert_eq!(findings, [4]);
        assert_eq!(fixed, content);
    }

    #[test]
    fn a_drawn_layout_whose_header_cells_span_columns_is_reported_and_not_aligned() {
        // arrange
        let content = "| Header          | Payload   |\n|-------|-------|-----|-----|\n| count | sizes | buf | ... |\n";

        // act
        let findings = findings_in(content);
        let fixed = aligned(content);

        // assert
        assert_eq!(findings, [2]);
        assert_eq!(fixed, content);
    }

    #[test]
    fn check_file_in_fix_mode_still_reports_a_row_with_extra_cells() {
        // arrange
        let mut check = MdTableAlignment::new();
        let file = FileInfo {
            path: "repo/doc/a.md".to_string(),
            relative_path: "doc/a.md".to_string(),
            type_flags: FILE_TYPE_MD,
            content: b"| a | b |\n|---|---|\n| 1|2 | x |\n".to_vec(),
        };

        // act
        let outputs = check.check_file(&file, &config(true));

        // assert
        assert_eq!(
            outputs,
            [Output::Finding {
                finding: Finding {
                    check: "md_table_alignment",
                    severity: Severity::Error,
                    path: Some("doc/a.md".to_string()),
                    line: Some(3),
                    message: EXTRA_CELLS_MESSAGE.to_string(),
                },
                text: format!("  [ERROR] doc/a.md:3 - {EXTRA_CELLS_MESSAGE}"),
            }]
        );
    }

    #[test]
    fn escaped_pipes_stay_inside_their_cell() {
        // arrange
        let content = "| Op     | Meaning |\n|--------|---------|\n| a \\| b | or      |\n";

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn align_pads_cells_and_fills_the_delimiter_row() {
        // arrange
        let content = "| Name | Value |\n|---|---|\n| a long name | 1 |\n";

        // act
        let fixed = aligned(content);

        // assert
        assert_eq!(
            fixed,
            "| Name        | Value |\n|-------------|-------|\n| a long name | 1     |\n"
        );
    }

    #[test]
    fn align_keeps_spaced_delimiters_alignment_colons_and_indentation() {
        // arrange
        let content = "  | L | C | R |\n  | :-- | :-: | --: |\n  | left | centered | right |\n";

        // act
        let fixed = aligned(content);

        // assert
        assert_eq!(
            fixed,
            "  | L    | C        | R     |\n  | :--- | :------: | ----: |\n  | left | centered | right |\n"
        );
    }

    #[test]
    fn align_adds_missing_cells_and_closing_pipes() {
        // arrange
        let content = "| a | b | c\n|---|---|---\n| 1 |\n";

        // act
        let fixed = aligned(content);

        // assert
        assert_eq!(fixed, "| a | b | c |\n|---|---|---|\n| 1 |   |   |\n");
    }

    #[test]
    fn align_counts_display_columns_not_bytes() {
        // arrange
        let content = "| Arrow | x |\n|---|---|\n| a \u{2192} b | y |\n| \u{1F916} bot | z |\n";

        // act
        let fixed = aligned(content);

        // assert
        assert_eq!(
            fixed,
            "| Arrow  | x |\n|--------|---|\n| a \u{2192} b  | y |\n| \u{1F916} bot | z |\n"
        );
    }

    #[test]
    fn a_table_aligned_by_characters_but_not_by_columns_is_reported() {
        // arrange
        // the emoji is one character but takes two columns
        let content = "| abc | x |\n|-----|---|\n| \u{1F916}   | y |\n";

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(findings, [1]);
    }

    #[test]
    fn align_keeps_each_line_ending() {
        // arrange
        let content = "| a | b |\r\n|---|---|\r\n| long | x |\n";

        // act
        let fixed = aligned(content);

        // assert
        assert_eq!(fixed, "| a    | b |\r\n|------|---|\r\n| long | x |\n");
    }

    #[test]
    fn an_aligned_result_passes_the_check() {
        // arrange
        let content =
            "| a | b |\n| :-: | --: |\n| some text | 12 |\n\n  | x |\n  |---|\n  | y \\| z |\n";

        // act
        let findings = findings_in(&aligned(content));

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn check_file_reports_each_misaligned_table() {
        // arrange
        let mut check = MdTableAlignment::new();
        let file = FileInfo {
            path: "repo/doc/a.md".to_string(),
            relative_path: "doc/a.md".to_string(),
            type_flags: FILE_TYPE_MD,
            content: b"| a | b |\n|---|---|\n| long | x |\n\n| c |\n|---|\n| d |\n".to_vec(),
        };

        // act
        let outputs = check.check_file(&file, &config(false));

        // assert
        assert_eq!(
            outputs,
            [Output::Finding {
                finding: Finding {
                    check: "md_table_alignment",
                    severity: Severity::Error,
                    path: Some("doc/a.md".to_string()),
                    line: Some(1),
                    message: MESSAGE.to_string(),
                },
                text: "  [ERROR] doc/a.md:1 - table columns are not aligned in plain text"
                    .to_string(),
            }]
        );
    }

    #[test]
    fn check_file_skips_files_that_are_not_utf8() {
        // arrange
        let mut check = MdTableAlignment::new();
        let file = FileInfo {
            path: "repo/doc/a.md".to_string(),
            relative_path: "doc/a.md".to_string(),
            type_flags: FILE_TYPE_MD,
            content: b"| a | b |\n|---|---|\n| \xff\xfe | x |\n".to_vec(),
        };

        // act
        let outputs = check.check_file(&file, &config(false));

        // assert
        assert!(outputs.is_empty(), "{outputs:?}");
    }
}
