// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! SRS requirement IDs, requirement definitions and requirements documents.
//!
//! An SRS requirement ID is `SRS_<MODULE>_<DD>_<DDD>`: a module name made of `A`-`Z`, `0`-`9`
//! and `_`, a two-digit developer number and a three-digit sequence number, for example
//! `SRS_MY_MODULE_01_002`. A requirements document (a Markdown file in a `devdoc` directory,
//! normally named `<module>_requirements.md`) defines each requirement as
//! `**SRS_<MODULE>_<DD>_<DDD>: [** text **]**`.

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
                });

                p = te + 5;
            } else {
                p += 2;
            }
        } else {
            p += 1;
        }
    }

    requirements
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
        let found: Vec<(&str, &str)> = requirements.iter().map(|r| (r.id, r.text)).collect();
        assert_eq!(
            found,
            [("SRS_FOO_01_001", "one"), ("SRS_FOO_01_001", "two")]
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
