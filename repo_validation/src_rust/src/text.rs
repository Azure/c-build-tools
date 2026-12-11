// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Plain text helpers shared by the checks.

/// Maps byte offsets in a text to 1-based line numbers, and line numbers to the lines' content.
///
/// Lines end at `\n`. Content with N `\n` bytes has N + 1 lines; the last one is empty when the
/// content ends with `\n`.
pub struct LineIndex<'a> {
    content: &'a [u8],
    /// The byte offset at which each line starts.
    starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    /// Indexes the lines of `content`.
    pub fn new(content: &'a [u8]) -> Self {
        let mut starts = vec![0];
        for (offset, &byte) in content.iter().enumerate() {
            if byte == b'\n' {
                starts.push(offset + 1);
            }
        }
        Self { content, starts }
    }

    /// Returns the number of lines, which is one more than the number of `\n` bytes.
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// Returns the 1-based number of the line that contains the byte at `offset`. A `\n` belongs to
    /// the line it ends, and offsets at or past the end of the content are on the last line.
    pub fn line_of(&self, offset: usize) -> usize {
        match self.starts.binary_search(&offset) {
            Ok(index) => index + 1,
            Err(index) => index,
        }
    }

    /// Returns the content of the line numbered `line` (1-based), without the `\n` that ends it
    /// and without one `\r` at its end.
    ///
    /// # Panics
    ///
    /// Panics if `line` is 0 or greater than [`LineIndex::line_count`].
    pub fn line(&self, line: usize) -> &'a [u8] {
        let start = self.starts[line - 1];
        let mut end = match self.starts.get(line) {
            Some(&next_start) => next_start - 1,
            None => self.content.len(),
        };
        if end > start && self.content[end - 1] == b'\r' {
            end -= 1;
        }
        &self.content[start..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_of_returns_1_based_line_numbers() {
        // arrange
        let index = LineIndex::new(b"ab\ncd\n\nef");

        // act
        let lines: Vec<usize> = (0..9).map(|offset| index.line_of(offset)).collect();

        // assert
        assert_eq!(lines, [1, 1, 1, 2, 2, 2, 3, 4, 4]);
    }

    #[test]
    fn line_of_puts_offsets_at_or_past_the_end_on_the_last_line() {
        // arrange
        let with_newline = LineIndex::new(b"ab\n");
        let without_newline = LineIndex::new(b"ab");

        // act
        let lines = [
            with_newline.line_of(3),
            with_newline.line_of(10),
            without_newline.line_of(2),
            without_newline.line_of(10),
        ];

        // assert
        assert_eq!(lines, [2, 2, 1, 1]);
    }

    #[test]
    fn line_of_counts_only_newlines_with_crlf_endings() {
        // arrange
        let index = LineIndex::new(b"a\r\nb\rc\r\n");

        // act
        let lines: Vec<usize> = (0..9).map(|offset| index.line_of(offset)).collect();

        // assert
        assert_eq!(lines, [1, 1, 1, 2, 2, 2, 2, 2, 3]);
    }

    #[test]
    fn line_count_is_one_more_than_the_number_of_newlines() {
        // arrange
        let contents: [&[u8]; 4] = [b"", b"a", b"a\n", b"a\r\n\nb"];

        // act
        let counts: Vec<usize> = contents
            .iter()
            .map(|content| LineIndex::new(content).line_count())
            .collect();

        // assert
        assert_eq!(counts, [1, 1, 2, 3]);
    }

    #[test]
    fn line_returns_each_line_without_its_line_ending() {
        // arrange
        let index = LineIndex::new(b"one\r\ntwo\n\nthree\r");

        // act
        let lines: Vec<&[u8]> = (1..=index.line_count())
            .map(|line| index.line(line))
            .collect();

        // assert
        let expected: [&[u8]; 4] = [b"one", b"two", b"", b"three"];
        assert_eq!(lines, expected);
    }

    #[test]
    fn line_keeps_a_carriage_return_that_does_not_end_the_line() {
        // arrange
        let index = LineIndex::new(b"a\rb\r\r\n\r");

        // act
        let lines = [index.line(1), index.line(2)];

        // assert
        let expected: [&[u8]; 2] = [b"a\rb\r", b""];
        assert_eq!(lines, expected);
    }

    #[test]
    fn line_returns_an_empty_line_for_empty_content() {
        // arrange
        let index = LineIndex::new(b"");

        // act
        let line = index.line(1);

        // assert
        assert_eq!(line, b"");
    }
}
