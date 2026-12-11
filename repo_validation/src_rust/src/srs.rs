// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! SRS requirement IDs, requirement definitions, source tags and requirements documents.
//!
//! An SRS requirement ID is `SRS_<MODULE>_<DD>_<DDD>`: a module name made of `A`-`Z`, `0`-`9`
//! and `_`, a two-digit developer number and a three-digit sequence number, for example
//! `SRS_MY_MODULE_01_002`. A requirements document (a Markdown file in a `devdoc` directory,
//! normally named `<module>_requirements.md`) defines each requirement as
//! `**SRS_<MODULE>_<DD>_<DDD>: [** text **]**`. Code and tests point back to a requirement with a
//! `Codes_SRS_<MODULE>_<DD>_<DDD>: [ text ]` or `Tests_SRS_<MODULE>_<DD>_<DDD>: [ text ]` comment.

use crate::text::LineIndex;

/// The prefix of every SRS requirement ID.
pub const ID_PREFIX: &str = "SRS_";

/// The file name suffix of a requirements document.
pub const REQUIREMENTS_DOC_SUFFIX: &str = "_requirements.md";

/// The parts of an SRS requirement ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SrsId<'a> {
    /// The module name between `SRS_` and the developer number. It can be empty (`SRS__01_001`);
    /// callers that need a module check for that.
    pub module: &'a str,
    /// The two-digit developer number.
    pub developer: &'a str,
    /// The three-digit sequence number.
    pub sequence: &'a str,
}

/// A requirement definition found by [`find_requirements`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirement<'a> {
    /// The requirement's SRS ID.
    pub id: &'a str,
    /// The text between `[**` and `**]**`, without the spaces and tabs around it. The text keeps
    /// its Markdown formatting and can span lines.
    pub text: &'a str,
    /// The byte offset of the `**` that opens the definition.
    pub offset: usize,
    /// The 1-based number of the line that contains `offset`.
    pub line: usize,
}

/// Whether a source tag points from code or from a test to its requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    /// A `Codes_SRS_...` tag, on the code that implements the requirement.
    Codes,
    /// A `Tests_SRS_...` tag, on a test of the requirement.
    Tests,
}

/// A requirement tag in a source comment, found by [`find_tags`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tag<'a> {
    /// Whether the tag is a `Codes_` or a `Tests_` tag.
    pub kind: TagKind,
    /// The requirement's SRS ID, without the `Codes_` or `Tests_` prefix.
    pub id: &'a str,
    /// The text after `[`, without the spaces and tabs around it. It ends at the closing `]`, or
    /// for an unclosed tag at the `*/` of a block comment or the end of a line comment.
    pub text: &'a str,
    /// Whether the text ends with its closing `]`.
    pub closed: bool,
    /// The comment as written: from its `/*` through its `*/`, or from its `//` through the
    /// closing `]` (through the end of the line if the tag is not closed).
    pub comment: &'a str,
    /// The byte offset of the comment's opening `/`.
    pub offset: usize,
    /// The 1-based number of the line that contains `offset`.
    pub line: usize,
}

/// Returns whether `b` can appear in an SRS ID: `A`-`Z`, `0`-`9` or `_`.
pub fn is_id_char(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'
}

/// Returns the index just past the run of ID characters (see [`is_id_char`]) that starts at
/// `start`, or `start` itself if there is none.
pub fn id_chars_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() && is_id_char(bytes[end]) {
        end += 1;
    }
    end
}

/// Returns whether `tag` ends with `_DD_DDD`, the developer and sequence numbers of an SRS ID.
pub fn has_id_suffix(tag: &[u8]) -> bool {
    let len = tag.len();
    len >= 7
        && tag[len - 7] == b'_'
        && tag[len - 6].is_ascii_digit()
        && tag[len - 5].is_ascii_digit()
        && tag[len - 4] == b'_'
        && tag[len - 3].is_ascii_digit()
        && tag[len - 2].is_ascii_digit()
        && tag[len - 1].is_ascii_digit()
}

/// Returns whether `id` is exactly an SRS ID; see [`parse_id`].
pub fn is_id(id: &[u8]) -> bool {
    id.len() >= ID_PREFIX.len() + 7
        && id.starts_with(ID_PREFIX.as_bytes())
        && id.iter().all(|&b| is_id_char(b))
        && has_id_suffix(id)
}

/// Splits `id` into its parts, or returns `None` if `id` is not exactly an SRS ID
/// (`SRS_<MODULE>_<DD>_<DDD>` made only of ID characters, see [`is_id_char`]).
pub fn parse_id(id: &str) -> Option<SrsId<'_>> {
    if !is_id(id.as_bytes()) {
        return None;
    }
    let len = id.len();
    Some(SrsId {
        module: &id[ID_PREFIX.len()..len - 7],
        developer: &id[len - 6..len - 4],
        sequence: &id[len - 3..],
    })
}

/// Finds the requirement definitions in the content of a requirements document.
///
/// A definition is `**SRS_<ID>: [** text **]**`; `**SRS_<ID>**: [** text **]**` and
/// `**SRS_<ID>:** [** text **]**` are accepted too. The text ends at the first `**]**`, which must
/// end within 4096 bytes of the text's start and come before the next `**SRS_`. Definitions without
/// a closing `**]**` are skipped. An ID defined more than once is returned once per definition.
pub fn find_requirements(content: &str) -> Vec<Requirement<'_>> {
    let mut requirements = Vec::new();

    let bytes = content.as_bytes();
    let len = bytes.len();
    let mut p = 0usize;

    while p + 10 < len {
        // Find "**SRS_"
        if p + 6 < len
            && bytes[p] == b'*'
            && bytes[p + 1] == b'*'
            && bytes[p + 2] == b'S'
            && bytes[p + 3] == b'R'
            && bytes[p + 4] == b'S'
            && bytes[p + 5] == b'_'
        {
            let tag_start = p + 2; // Start of "SRS_"
            let mut q = id_chars_end(bytes, p + 6);
            let tag_end = q;

            // Expect ':' (possibly after closing '**' if tag is **SRS_TAG**: [** pattern)
            if q >= len {
                p += 2;
                continue;
            }

            if bytes[q] == b':' {
                // Standard: **SRS_TAG: [** text **]**
                q += 1;
            } else if q + 2 < len
                && bytes[q] == b'*'
                && bytes[q + 1] == b'*'
                && bytes[q + 2] == b':'
            {
                // Alternate: **SRS_TAG**: [** text **]**
                q += 3;
            } else {
                p += 2;
                continue;
            }

            if !is_id(&bytes[tag_start..tag_end]) {
                p += 2;
                continue;
            }

            // Skip whitespace and bold close markers (**) between colon and opening bracket
            // Handles both: **SRS_TAG: [** text **]** and **SRS_TAG:** [** text **]**
            while q < len && (bytes[q] == b' ' || bytes[q] == b'\t' || bytes[q] == b'*') {
                q += 1;
            }

            // Expect "[**"
            if q + 3 > len || bytes[q] != b'[' || bytes[q + 1] != b'*' || bytes[q + 2] != b'*' {
                p += 2;
                continue;
            }
            q += 3;

            // Skip whitespace after [**
            while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                q += 1;
            }

            // Find "**]**" ending - scan across newlines (matching PS1 Singleline regex behavior)
            // Stop if we encounter another **SRS_ tag start to avoid crossing tag boundaries
            let text_start = q;
            let mut text_end = None;
            let scan_limit = std::cmp::min(len, text_start + 4096);
            while q + 5 <= scan_limit {
                if bytes[q] == b'*'
                    && bytes[q + 1] == b'*'
                    && bytes[q + 2] == b']'
                    && bytes[q + 3] == b'*'
                    && bytes[q + 4] == b'*'
                {
                    text_end = Some(q);
                    break;
                }
                // Stop at another **SRS_ tag (don't cross tag boundaries)
                if q > text_start
                    && q + 6 < len
                    && bytes[q] == b'*'
                    && bytes[q + 1] == b'*'
                    && bytes[q + 2] == b'S'
                    && bytes[q + 3] == b'R'
                    && bytes[q + 4] == b'S'
                    && bytes[q + 5] == b'_'
                {
                    break;
                }
                q += 1;
            }

            if let Some(te) = text_end {
                // Trim trailing whitespace from text
                let mut actual_end = te;
                while actual_end > text_start
                    && (bytes[actual_end - 1] == b' ' || bytes[actual_end - 1] == b'\t')
                {
                    actual_end -= 1;
                }

                // All the boundaries follow or precede ASCII bytes, so they are char boundaries
                requirements.push(Requirement {
                    id: &content[tag_start..tag_end],
                    text: &content[text_start..actual_end],
                    offset: p,
                    line: 0,
                });

                p = te + 5;
            } else {
                p += 2;
            }
        } else {
            p += 1;
        }
    }

    if !requirements.is_empty() {
        let line_index = LineIndex::new(bytes);
        for requirement in &mut requirements {
            requirement.line = line_index.line_of(requirement.offset);
        }
    }
    requirements
}

/// Finds the `Codes_SRS_...` and `Tests_SRS_...` tags in the content of a C, C# or Rust source file.
///
/// A tag is a comment that starts with the tag, optionally after spaces and tabs:
/// - a line comment, `// Codes_SRS_<ID>: [ text ]`, whose text ends at the last `]` on the line;
/// - a block comment, `/* Codes_SRS_<ID>: [ text ]*/` (more `*` and spaces are allowed around the
///   `/*` and `*/`), whose text ends at the last `]` on the line that is followed by `*/`. A block
///   comment whose text has no `]` is an unclosed tag if `*/` follows on the same line; otherwise
///   it is not a tag.
///
/// Spaces and tabs are allowed before the `:` and around the `[`. A line comment inside a block
/// comment tag is not reported again. The tags are returned in file order.
pub fn find_tags(content: &str) -> Vec<Tag<'_>> {
    let mut tags = Vec::new();
    let mut complete_ranges: Vec<(usize, usize)> = Vec::new();

    // Phase 1: Find complete block comments: /*..Codes/Tests_SRS_MODULE_DD_DDD: [ text ]*/
    let bytes = content.as_bytes();
    let len = bytes.len();

    // Find block comments
    {
        let mut p = 0usize;
        while p + 2 < len {
            if bytes[p] == b'/' && bytes[p + 1] == b'*' {
                let comment_start = p;
                // Skip additional * chars
                let mut q = p + 2;
                while q < len && bytes[q] == b'*' {
                    q += 1;
                }
                // Skip whitespace
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }

                // Check for Codes_ or Tests_ prefix
                let kind = if q + 6 <= len && &bytes[q..q + 6] == b"Codes_" {
                    q += 6;
                    TagKind::Codes
                } else if q + 6 <= len && &bytes[q..q + 6] == b"Tests_" {
                    q += 6;
                    TagKind::Tests
                } else {
                    p += 1;
                    continue;
                };

                // Expect "SRS_"
                if q + 4 > len || &bytes[q..q + 4] != b"SRS_" {
                    p += 1;
                    continue;
                }
                let tag_start = q; // Start of SRS_
                q += 4;

                // Scan tag chars
                q = id_chars_end(bytes, q);
                let tag_end = q;

                // Validate tag format
                if !is_id(&bytes[tag_start..tag_end]) {
                    p += 1;
                    continue;
                }

                // Skip optional whitespace before colon
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }

                // Expect ':'
                if q >= len || bytes[q] != b':' {
                    p += 1;
                    continue;
                }
                q += 1;

                // Skip whitespace
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }

                // Expect '['
                if q >= len || bytes[q] != b'[' {
                    p += 1;
                    continue;
                }
                q += 1;

                // Skip whitespace after [
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }
                let actual_text_start = q;

                // Scan for ]*/ (complete) on the same line
                // Limit scanning to same line
                let line_end = find_line_end(bytes, q);

                // Look for ] followed by optional whitespace and */
                let mut found_complete = false;
                let mut found_incomplete = false;
                let mut text_end_pos = q;
                let mut comment_end_pos = q;

                // Search for ]*/  or just */ (incomplete)
                let mut scan = q;
                while scan < line_end {
                    if bytes[scan] == b']' {
                        // Found ], look for */ after optional whitespace
                        let mut after_bracket = scan + 1;
                        while after_bracket < line_end
                            && (bytes[after_bracket] == b' ' || bytes[after_bracket] == b'\t')
                        {
                            after_bracket += 1;
                        }
                        // Check for */ (possibly with extra *)
                        if after_bracket + 1 < len
                            && bytes[after_bracket] == b'*'
                            && bytes[after_bracket + 1] == b'/'
                        {
                            text_end_pos = scan;
                            comment_end_pos = after_bracket + 2;
                            found_complete = true;
                            // Don't break - keep looking for LAST ]*/ on this line
                        } else if after_bracket + 2 < len
                            && bytes[after_bracket] == b'*'
                            && bytes[after_bracket + 1] == b'*'
                            && bytes[after_bracket + 2] == b'/'
                        {
                            text_end_pos = scan;
                            comment_end_pos = after_bracket + 3;
                            found_complete = true;
                        }
                    }
                    scan += 1;
                }

                if !found_complete {
                    // Look for incomplete: text followed by */ without ]
                    // PS1 incomplete pattern requires text to NOT contain ']'
                    scan = q;
                    let mut has_bracket_in_text = false;
                    while scan + 1 < line_end {
                        if bytes[scan] == b']' {
                            has_bracket_in_text = true;
                        }
                        if bytes[scan] == b'*' && bytes[scan + 1] == b'/' {
                            if !has_bracket_in_text {
                                text_end_pos = scan;
                                comment_end_pos = scan + 2;
                                found_incomplete = true;
                            }
                            break;
                        }
                        scan += 1;
                    }
                }

                if found_complete || found_incomplete {
                    complete_ranges.push((comment_start, comment_end_pos));

                    // All the boundaries follow or precede ASCII bytes, so they are char boundaries
                    tags.push(Tag {
                        kind,
                        id: &content[tag_start..tag_end],
                        text: content[actual_text_start..text_end_pos]
                            .trim_end_matches([' ', '\t']),
                        closed: found_complete,
                        comment: &content[comment_start..comment_end_pos],
                        offset: comment_start,
                        line: 0,
                    });

                    p = comment_end_pos;
                } else {
                    p += 1;
                }
            } else {
                p += 1;
            }
        }
    }

    // Phase 2: Find line comments: // Codes_SRS_MODULE_DD_DDD: [ text ]
    {
        let mut p = 0usize;
        while p + 2 < len {
            // Check if we are at start of a // comment (not inside a block comment match)
            if bytes[p] == b'/' && bytes[p + 1] == b'/' {
                let comment_start = p;
                let mut q = p + 2;

                // Skip whitespace
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }

                // Check for Codes_ or Tests_ prefix
                let kind = if q + 6 <= len && &bytes[q..q + 6] == b"Codes_" {
                    q += 6;
                    TagKind::Codes
                } else if q + 6 <= len && &bytes[q..q + 6] == b"Tests_" {
                    q += 6;
                    TagKind::Tests
                } else {
                    p += 1;
                    continue;
                };

                // Expect "SRS_"
                if q + 4 > len || &bytes[q..q + 4] != b"SRS_" {
                    p += 1;
                    continue;
                }
                let tag_start = q;
                q += 4;

                // Scan tag chars
                q = id_chars_end(bytes, q);
                let tag_end = q;

                if !is_id(&bytes[tag_start..tag_end]) {
                    p += 1;
                    continue;
                }

                // Skip optional whitespace before colon
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }

                // Expect ':'
                if q >= len || bytes[q] != b':' {
                    p += 1;
                    continue;
                }
                q += 1;

                // Skip whitespace
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }

                // Expect '['
                if q >= len || bytes[q] != b'[' {
                    p += 1;
                    continue;
                }
                q += 1;

                // Skip whitespace
                while q < len && (bytes[q] == b' ' || bytes[q] == b'\t') {
                    q += 1;
                }
                let text_start = q;

                // Find end of line
                let line_end = find_line_end(bytes, q);

                // Find the last ] on this line
                let mut last_bracket = None;
                for i in (text_start..line_end).rev() {
                    if bytes[i] == b']' {
                        last_bracket = Some(i);
                        break;
                    }
                }

                let text_end = last_bracket.unwrap_or(line_end);

                // Check that this doesn't overlap with a block comment match
                let overlaps = complete_ranges
                    .iter()
                    .any(|(s, e)| comment_start >= *s && comment_start < *e);
                if overlaps {
                    p += 1;
                    continue;
                }

                let original_end = if last_bracket.is_some() {
                    text_end + 1
                } else {
                    line_end
                };

                // All the boundaries follow or precede ASCII bytes (or the end of a line), so they
                // are char boundaries
                tags.push(Tag {
                    kind,
                    id: &content[tag_start..tag_end],
                    text: content[text_start..text_end].trim_end_matches([' ', '\t']),
                    closed: last_bracket.is_some(),
                    comment: &content[comment_start..original_end],
                    offset: comment_start,
                    line: 0,
                });

                p = line_end;
            } else {
                p += 1;
            }
        }
    }

    // Both phases find tags in file order; merge them
    tags.sort_by_key(|tag| tag.offset);
    if !tags.is_empty() {
        let line_index = LineIndex::new(bytes);
        for tag in &mut tags {
            tag.line = line_index.line_of(tag.offset);
        }
    }
    tags
}

/// Returns the index of the first `\n` or `\r` at or after `start`, or the length of `bytes`.
fn find_line_end(bytes: &[u8], start: usize) -> usize {
    let mut p = start;
    while p < bytes.len() && bytes[p] != b'\n' && bytes[p] != b'\r' {
        p += 1;
    }
    p
}

/// Returns whether `relative_path` names a file that lies directly in a `devdoc` directory, where
/// the validator looks for requirements documents. Both `/` and `\` separators are accepted.
pub fn is_in_devdoc_directory(relative_path: &str) -> bool {
    // Split path into components and check if any component is "devdoc"
    // and the file is a direct child of that devdoc directory
    let parts: Vec<&str> = relative_path.split(['/', '\\']).collect();
    for (i, part) in parts.iter().enumerate() {
        if *part == "devdoc" && i + 1 < parts.len() {
            // Check if the next component is the last (i.e., the filename)
            if i + 2 == parts.len() {
                return true;
            }
        }
    }
    false
}

/// Returns whether `file_name` has the name of a requirements document, `<module>_requirements.md`.
pub fn has_requirements_doc_name(file_name: &str) -> bool {
    file_name.ends_with(REQUIREMENTS_DOC_SUFFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_chars_end_stops_at_the_first_non_id_char() {
        // arrange
        let bytes = b"xSRS_FOO_01_001: [";

        // act
        let end = id_chars_end(bytes, 1);

        // assert
        assert_eq!(&bytes[1..end], b"SRS_FOO_01_001");
    }

    #[test]
    fn id_chars_end_rejects_lowercase_and_returns_start_when_no_id_char() {
        // arrange
        let bytes = b"SRS_Foo";

        // act
        let end_at_lowercase = id_chars_end(bytes, 0);
        let end_at_non_id = id_chars_end(bytes, 5);

        // assert
        assert_eq!(end_at_lowercase, 5);
        assert_eq!(end_at_non_id, 5);
    }

    #[test]
    fn id_chars_end_returns_the_length_when_the_run_reaches_the_end() {
        // arrange
        let bytes = b"ab SRS_X_01_001";

        // act
        let end = id_chars_end(bytes, 3);
        let end_past_the_end = id_chars_end(bytes, bytes.len());

        // assert
        assert_eq!(end, bytes.len());
        assert_eq!(end_past_the_end, bytes.len());
    }

    #[test]
    fn has_id_suffix_accepts_developer_and_sequence_numbers() {
        // arrange
        let tags: [&[u8]; 3] = [b"_01_001", b"Tests_FOO_99_999", b"SRS_A_00_000"];

        // act
        let results: Vec<bool> = tags.iter().map(|tag| has_id_suffix(tag)).collect();

        // assert
        assert_eq!(results, [true, true, true]);
    }

    #[test]
    fn has_id_suffix_rejects_wrong_digit_counts_and_short_tags() {
        // arrange
        let tags: [&[u8]; 6] = [
            b"",
            b"01_001",
            b"SRS_FOO_1_001",
            b"SRS_FOO_01_01",
            b"SRS_FOO_01_0011",
            b"SRS_FOO_0A_001",
        ];

        // act
        let results: Vec<bool> = tags.iter().map(|tag| has_id_suffix(tag)).collect();

        // assert
        assert_eq!(results, [false; 6]);
    }

    #[test]
    fn parse_id_splits_module_developer_and_sequence() {
        // arrange
        let id = "SRS_MY_MODULE_2_01_002";

        // act
        let parsed = parse_id(id);

        // assert
        assert_eq!(
            parsed,
            Some(SrsId {
                module: "MY_MODULE_2",
                developer: "01",
                sequence: "002",
            })
        );
    }

    #[test]
    fn parse_id_accepts_an_empty_module() {
        // arrange
        let id = "SRS__01_001";

        // act
        let parsed = parse_id(id);

        // assert
        assert_eq!(
            parsed,
            Some(SrsId {
                module: "",
                developer: "01",
                sequence: "001",
            })
        );
    }

    #[test]
    fn parse_id_rejects_ids_that_are_not_exactly_an_srs_id() {
        // arrange
        let ids = [
            "",
            "SRS_01_001",
            "XRS_FOO_01_001",
            "Codes_SRS_FOO_01_001",
            "SRS_Foo_01_001",
            "SRS_FOO_01_001:",
            "SRS_FOO-BAR_01_001",
            "SRS_FOO_01_001_",
            "SRS_FOO_1_001",
            "SRS_FOO_01_1234",
        ];

        // act
        let parsed: Vec<Option<SrsId>> = ids.iter().map(|id| parse_id(id)).collect();

        // assert
        let expected: [Option<SrsId>; 10] = [None; 10];
        assert_eq!(parsed, expected);
    }

    #[test]
    fn is_id_rejects_non_ascii_bytes() {
        // arrange
        let id = b"SRS_\xC3\x89_01_001";

        // act
        let result = is_id(id);

        // assert
        assert!(!result);
    }

    #[test]
    fn find_requirements_finds_a_single_line_definition() {
        // arrange
        let content = "# Title\n\n**SRS_FOO_01_001: [** The foo does `bar`. **]**\n";

        // act
        let requirements = find_requirements(content);

        // assert
        assert_eq!(
            requirements,
            [Requirement {
                id: "SRS_FOO_01_001",
                text: "The foo does `bar`.",
                offset: 9,
                line: 3,
            }]
        );
    }

    #[test]
    fn find_requirements_accepts_the_alternate_bold_placements() {
        // arrange
        let content = "**SRS_FOO_01_001**: [** first **]**\n\n**SRS_FOO_01_002:** [**second**]**\n";

        // act
        let requirements = find_requirements(content);

        // assert
        let found: Vec<(&str, &str)> = requirements.iter().map(|r| (r.id, r.text)).collect();
        assert_eq!(
            found,
            [("SRS_FOO_01_001", "first"), ("SRS_FOO_01_002", "second")]
        );
    }

    #[test]
    fn find_requirements_keeps_a_multi_line_text() {
        // arrange
        let content = "- **SRS_FOO_01_003: [** If the input is NULL,\r\n  fail. **]**\r\n";

        // act
        let requirements = find_requirements(content);

        // assert
        assert_eq!(requirements.len(), 1);
        assert_eq!(requirements[0].text, "If the input is NULL,\r\n  fail.");
        assert_eq!(requirements[0].offset, 2);
        assert_eq!(requirements[0].line, 1);
    }

    #[test]
    fn find_requirements_does_not_cross_into_the_next_definition() {
        // arrange
        let content = "**SRS_FOO_01_001: [** never closed\n\n**SRS_FOO_01_002: [** closed **]**\n";

        // act
        let requirements = find_requirements(content);

        // assert
        let found: Vec<(&str, &str)> = requirements.iter().map(|r| (r.id, r.text)).collect();
        assert_eq!(found, [("SRS_FOO_01_002", "closed")]);
    }

    #[test]
    fn find_requirements_skips_malformed_definitions() {
        // arrange
        let content = concat!(
            "**SRS_FOO_1_001: [** short developer number **]**\n",
            "**SRS_FOO_01_002 [** no colon **]**\n",
            "**SRS_FOO_01_003: [ no bold bracket ]**\n",
            "SRS_FOO_01_004: [** not bold **]**\n",
            "**SRS_FOO_01_005: [** valid **]**\n",
        );

        // act
        let requirements = find_requirements(content);

        // assert
        let ids: Vec<&str> = requirements.iter().map(|r| r.id).collect();
        assert_eq!(ids, ["SRS_FOO_01_005"]);
    }

    #[test]
    fn find_requirements_returns_every_definition_of_a_duplicated_id() {
        // arrange
        let content = "**SRS_FOO_01_001: [** one **]**\n\n**SRS_FOO_01_001: [** two **]**\n";

        // act
        let requirements = find_requirements(content);

        // assert
        let found: Vec<(&str, &str, usize)> = requirements
            .iter()
            .map(|r| (r.id, r.text, r.line))
            .collect();
        assert_eq!(
            found,
            [("SRS_FOO_01_001", "one", 1), ("SRS_FOO_01_001", "two", 3)]
        );
    }

    #[test]
    fn find_requirements_ignores_a_text_longer_than_the_scan_limit() {
        // arrange
        let long_text = "a".repeat(4096);
        let content = format!(
            "**SRS_FOO_01_001: [** {} **]**\n\n**SRS_FOO_01_002: [** short **]**\n",
            long_text
        );

        // act
        let requirements = find_requirements(&content);

        // assert
        let ids: Vec<&str> = requirements.iter().map(|r| r.id).collect();
        assert_eq!(ids, ["SRS_FOO_01_002"]);
    }

    #[test]
    fn find_requirements_returns_nothing_for_short_or_empty_content() {
        // arrange
        let contents = ["", "**SRS_X:"];

        // act
        let found: Vec<usize> = contents
            .iter()
            .map(|content| find_requirements(content).len())
            .collect();

        // assert
        assert_eq!(found, [0, 0]);
    }

    #[test]
    fn find_tags_finds_a_closed_block_comment_tag() {
        // arrange
        let content = "x = 1; /*Codes_SRS_FOO_01_001: [ The foo does bar. ]*/\n";

        // act
        let tags = find_tags(content);

        // assert
        assert_eq!(
            tags,
            [Tag {
                kind: TagKind::Codes,
                id: "SRS_FOO_01_001",
                text: "The foo does bar.",
                closed: true,
                comment: "/*Codes_SRS_FOO_01_001: [ The foo does bar. ]*/",
                offset: 7,
                line: 1,
            }]
        );
    }

    #[test]
    fn find_tags_accepts_extra_stars_and_spaces_in_a_block_comment() {
        // arrange
        let content = "/** Tests_SRS_FOO_01_002 :\t[\tIf x, fail. ] **/";

        // act
        let tags = find_tags(content);

        // assert
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].kind, TagKind::Tests);
        assert_eq!(tags[0].id, "SRS_FOO_01_002");
        assert_eq!(tags[0].text, "If x, fail.");
        assert!(tags[0].closed);
        assert_eq!(tags[0].comment, content);
    }

    #[test]
    fn find_tags_ends_a_block_comment_tag_at_the_last_closing_bracket_on_the_line() {
        // arrange
        let content = "/* Codes_SRS_FOO_01_003: [ a ]*/ b ]*/ c\n";

        // act
        let tags = find_tags(content);

        // assert
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].text, "a ]*/ b");
        assert_eq!(tags[0].comment, "/* Codes_SRS_FOO_01_003: [ a ]*/ b ]*/");
    }

    #[test]
    fn find_tags_returns_an_unclosed_block_comment_tag() {
        // arrange
        let content = "/* Codes_SRS_FOO_01_004: [ no closing bracket */\n";

        // act
        let tags = find_tags(content);

        // assert
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].text, "no closing bracket");
        assert!(!tags[0].closed);
        assert_eq!(
            tags[0].comment,
            "/* Codes_SRS_FOO_01_004: [ no closing bracket */"
        );
    }

    #[test]
    fn find_tags_skips_block_comments_that_are_not_tags() {
        // arrange
        let content = concat!(
            "/* Codes_SRS_FOO_01_005: [ a ] b */\n",
            "/* Codes_SRS_FOO_01_006: [ ends on the next line\n */\n",
            "/* See Codes_SRS_FOO_01_007: [ x ]*/\n",
            "/* SRS_FOO_01_008: [ x ]*/\n",
            "/* Codes_SRS_FOO_1_009: [ x ]*/\n",
            "/* Codes_SRS_FOO_01_010 [ x ]*/\n",
        );

        // act
        let tags = find_tags(content);

        // assert
        assert!(tags.is_empty(), "{tags:?}");
    }

    #[test]
    fn find_tags_finds_c_line_comment_tags() {
        // arrange
        let content = concat!(
            "    // Tests_SRS_FOO_01_011: [ If x is NULL, fail. ]\r\n",
            "    //Codes_SRS_FOO_01_012 : [ a [b] c ] trailing\r\n",
            "    // Codes_SRS_FOO_01_013: [ no closing bracket\r\n",
        );

        // act
        let tags = find_tags(content);

        // assert
        let found: Vec<(TagKind, &str, &str, bool, &str)> = tags
            .iter()
            .map(|t| (t.kind, t.id, t.text, t.closed, t.comment))
            .collect();
        assert_eq!(
            found,
            [
                (
                    TagKind::Tests,
                    "SRS_FOO_01_011",
                    "If x is NULL, fail.",
                    true,
                    "// Tests_SRS_FOO_01_011: [ If x is NULL, fail. ]"
                ),
                (
                    TagKind::Codes,
                    "SRS_FOO_01_012",
                    "a [b] c",
                    true,
                    "//Codes_SRS_FOO_01_012 : [ a [b] c ]"
                ),
                (
                    TagKind::Codes,
                    "SRS_FOO_01_013",
                    "no closing bracket",
                    false,
                    "// Codes_SRS_FOO_01_013: [ no closing bracket"
                ),
            ]
        );
    }

    #[test]
    fn find_tags_finds_rust_style_tags() {
        // arrange
        let content = concat!(
            "pub fn open() -> Result<(), Error> {\n",
            "    // Codes_SRS_X_42_001: [ text ]\n",
            "    Ok(())\n",
            "}\n",
            "\n",
            "#[test]\n",
            "fn open_succeeds() {\n",
            "    // Tests_SRS_X_42_001: [ text ]\n",
            "}\n",
        );

        // act
        let tags = find_tags(content);

        // assert
        assert_eq!(
            tags,
            [
                Tag {
                    kind: TagKind::Codes,
                    id: "SRS_X_42_001",
                    text: "text",
                    closed: true,
                    comment: "// Codes_SRS_X_42_001: [ text ]",
                    offset: 41,
                    line: 2,
                },
                Tag {
                    kind: TagKind::Tests,
                    id: "SRS_X_42_001",
                    text: "text",
                    closed: true,
                    comment: "// Tests_SRS_X_42_001: [ text ]",
                    offset: 120,
                    line: 8,
                },
            ]
        );
    }

    #[test]
    fn find_tags_returns_block_and_line_comment_tags_in_file_order() {
        // arrange
        let content = concat!(
            "// Codes_SRS_FOO_01_001: [ one ]\n",
            "/* Codes_SRS_FOO_01_002: [ two ]*/\n",
            "// Codes_SRS_FOO_01_003: [ three ]\n",
        );

        // act
        let tags = find_tags(content);

        // assert
        let found: Vec<(&str, usize)> = tags.iter().map(|t| (t.id, t.line)).collect();
        assert_eq!(
            found,
            [
                ("SRS_FOO_01_001", 1),
                ("SRS_FOO_01_002", 2),
                ("SRS_FOO_01_003", 3)
            ]
        );
    }

    #[test]
    fn find_tags_does_not_report_a_line_comment_inside_a_block_comment_tag() {
        // arrange
        let content = "/* Codes_SRS_FOO_01_001: [ see // Codes_SRS_FOO_01_002: [ x ] ]*/\n";

        // act
        let tags = find_tags(content);

        // assert
        let ids: Vec<&str> = tags.iter().map(|t| t.id).collect();
        assert_eq!(ids, ["SRS_FOO_01_001"]);
    }
    #[test]
    fn is_in_devdoc_directory_accepts_only_direct_children_of_devdoc() {
        // arrange
        let paths = [
            "devdoc/foo_requirements.md",
            "src/devdoc/foo.md",
            "src\\devdoc\\foo_requirements.md",
            "devdoc/sub/foo_requirements.md",
            "devdoc",
            "mydevdoc/foo.md",
            "devdoc_x/foo.md",
            "src/foo.md",
        ];

        // act
        let results: Vec<bool> = paths
            .iter()
            .map(|path| is_in_devdoc_directory(path))
            .collect();

        // assert
        assert_eq!(
            results,
            [true, true, true, false, false, false, false, false]
        );
    }

    #[test]
    fn has_requirements_doc_name_checks_the_suffix() {
        // arrange
        let names = [
            "foo_requirements.md",
            "_requirements.md",
            "foo.md",
            "foo_requirements.MD",
            "foo_requirements.md.bak",
        ];

        // act
        let results: Vec<bool> = names
            .iter()
            .map(|name| has_requirements_doc_name(name))
            .collect();

        // assert
        assert_eq!(results, [true, true, false, false, false]);
    }
}
