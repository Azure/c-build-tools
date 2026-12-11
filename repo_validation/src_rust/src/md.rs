// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Markdown helpers shared by the checks.

/// Strips leading whitespace, then one bullet list marker (`* ` or `- `) and the whitespace after
/// it. Other lines come back with only their leading whitespace removed.
pub fn strip_list_marker(line: &str) -> &str {
    let trimmed = line.trim_start();
    if trimmed.starts_with("* ") || trimmed.starts_with("- ") {
        trimmed[2..].trim_start()
    } else {
        trimmed
    }
}

/// Removes inline Markdown formatting from `text` and normalizes its whitespace:
/// - removes the `**` of bold text (`**text**`),
/// - removes the `*` of italic words (`*word*`), but not C pointer syntax such as `*ptr`,
/// - removes the backticks of code spans (`` `text` ``),
/// - unescapes backslash escapes (`\<` becomes `<`, `\\` becomes `\`),
/// - collapses each run of whitespace into one space and trims the ends.
///
/// The unescape step copies the text byte by byte, so each byte of a non-ASCII character comes
/// back as the char with that byte's value (U+0080 to U+00FF). That is why this function is not
/// public: only srs_consistency uses it, to compare requirement texts as it always has.
pub(crate) fn strip_inline_formatting(text: &str) -> String {
    let mut result = text.to_string();

    // Remove bold markers (**text**) - loop to handle nested
    loop {
        if let Some(start) = result.find("**") {
            if let Some(end) = result[start + 2..].find("**") {
                let inner = result[start + 2..start + 2 + end].to_string();
                result = format!(
                    "{}{}{}",
                    &result[..start],
                    inner,
                    &result[start + 2 + end + 2..]
                );
                continue;
            }
        }
        break;
    }

    // Remove italics *word* - only match word boundaries (not C pointers)
    // Pattern: *(\w+)* where surrounding context suggests it's italic, not pointer
    let mut new_result = String::with_capacity(result.len());
    let chars: Vec<char> = result.chars().collect();
    let clen = chars.len();
    let mut i = 0;
    while i < clen {
        if chars[i] == '*' && i + 1 < clen && chars[i + 1].is_alphanumeric() {
            // Look for closing * after word chars
            let word_start = i + 1;
            let mut j = word_start;
            while j < clen && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            if j < clen && chars[j] == '*' && j > word_start {
                // This is *word* pattern - remove the asterisks
                for &ch in &chars[word_start..j] {
                    new_result.push(ch);
                }
                i = j + 1;
                continue;
            }
        }
        new_result.push(chars[i]);
        i += 1;
    }
    result = new_result;

    // Remove backticks `text`
    let mut new_result = String::with_capacity(result.len());
    let chars: Vec<char> = result.chars().collect();
    let clen = chars.len();
    let mut i = 0;
    while i < clen {
        if chars[i] == '`' {
            let start = i + 1;
            let mut j = start;
            while j < clen && chars[j] != '`' {
                j += 1;
            }
            if j < clen {
                // Found matching backtick
                for &ch in &chars[start..j] {
                    new_result.push(ch);
                }
                i = j + 1;
                continue;
            }
        }
        new_result.push(chars[i]);
        i += 1;
    }
    result = new_result;

    // Unescape markdown: \X -> X for any character
    let mut new_result = String::with_capacity(result.len());
    let bytes = result.as_bytes();
    let blen = bytes.len();
    let mut i = 0;
    while i < blen {
        if bytes[i] == b'\\' && i + 1 < blen {
            new_result.push(bytes[i + 1] as char);
            i += 2;
        } else {
            new_result.push(bytes[i] as char);
            i += 1;
        }
    }
    result = new_result;

    // Normalize whitespace
    let parts: Vec<&str> = result.split_whitespace().collect();
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_list_marker_strips_bullets_and_the_whitespace_around_them() {
        // arrange
        let lines = ["* text", "  -   text", "\t* **SRS_X_01_001: [** a **]**"];

        // act
        let stripped: Vec<&str> = lines.iter().map(|line| strip_list_marker(line)).collect();

        // assert
        assert_eq!(stripped, ["text", "text", "**SRS_X_01_001: [** a **]**"]);
    }

    #[test]
    fn strip_list_marker_keeps_lines_without_a_bullet_marker() {
        // arrange
        let lines = [
            "  **SRS_X_01_001: [**",
            "*text",
            "-text",
            "+ text",
            "1. text",
            "   ",
            "",
        ];

        // act
        let stripped: Vec<&str> = lines.iter().map(|line| strip_list_marker(line)).collect();

        // assert
        assert_eq!(
            stripped,
            [
                "**SRS_X_01_001: [**",
                "*text",
                "-text",
                "+ text",
                "1. text",
                "",
                ""
            ]
        );
    }

    #[test]
    fn strip_list_marker_strips_only_one_marker() {
        // arrange
        let line = "- * text";

        // act
        let stripped = strip_list_marker(line);

        // assert
        assert_eq!(stripped, "* text");
    }

    #[test]
    fn strip_inline_formatting_removes_bold_italics_and_code_spans() {
        // arrange
        let text = "**Bold** then *italic* then `code_span()` and `x`.";

        // act
        let stripped = strip_inline_formatting(text);

        // assert
        assert_eq!(stripped, "Bold then italic then code_span() and x.");
    }

    #[test]
    fn strip_inline_formatting_keeps_pointers_and_unmatched_markers() {
        // arrange
        let text = "char *ptr = *(p + 1); a * b; unmatched ` tick";

        // act
        let stripped = strip_inline_formatting(text);

        // assert
        assert_eq!(stripped, "char *ptr = *(p + 1); a * b; unmatched ` tick");
    }

    #[test]
    fn strip_inline_formatting_unescapes_backslash_escapes() {
        // arrange
        let text = r"\<T\> and a\\b and \_name\_";

        // act
        let stripped = strip_inline_formatting(text);

        // assert
        assert_eq!(stripped, r"<T> and a\b and _name_");
    }

    #[test]
    fn strip_inline_formatting_collapses_and_trims_whitespace() {
        // arrange
        let text = "  If the input is NULL,\r\n   fail\tand  return. ";

        // act
        let stripped = strip_inline_formatting(text);

        // assert
        assert_eq!(stripped, "If the input is NULL, fail and return.");
    }

    #[test]
    fn strip_inline_formatting_returns_an_empty_string_for_blank_text() {
        // arrange
        let texts = ["", " \t\r\n"];

        // act
        let stripped: Vec<String> = texts
            .iter()
            .map(|text| strip_inline_formatting(text))
            .collect();

        // assert
        assert_eq!(stripped, ["", ""]);
    }
}
