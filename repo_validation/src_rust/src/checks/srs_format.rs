// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use crate::{md, srs};

pub struct SrsFormat;

impl SrsFormat {
    pub fn new() -> Self {
        Self
    }

    /// Returns the error for the requirement `tag` at line `line` of `file`.
    fn tag_error(&self, file: &FileInfo, line: usize, tag: &str, problem: &str) -> Output {
        let message = format!("{} - {}", tag, problem);
        Output::Finding {
            text: format!("  [ERROR] {}:{} {}", file.relative_path, line, message),
            finding: Finding {
                check: self.name(),
                severity: Severity::Error,
                path: Some(slash_path(&file.relative_path)),
                line: Some(line),
                message,
            },
        }
    }
}

impl Check for SrsFormat {
    fn name(&self) -> &'static str {
        "srs_format"
    }

    fn description(&self) -> &str {
        "Validates SRS requirement tag formatting in markdown files"
    }

    fn file_types(&self) -> u32 {
        FILE_TYPE_MD
    }

    fn requires_devdoc(&self) -> bool {
        true
    }

    fn init(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }

    fn check_file(&mut self, file: &FileInfo, _config: &ValidatorConfig) -> Vec<Output> {
        let mut outputs = Vec::new();
        let content = match std::str::from_utf8(&file.content) {
            Ok(s) => s,
            Err(_) => return outputs,
        };

        let lines: Vec<&str> = content.lines().collect();

        for (line_idx, line) in lines.iter().enumerate() {
            let line_num = line_idx + 1;

            // Strip leading whitespace and optional list markers: "* " or "- "
            let after_marker = md::strip_list_marker(line);

            // Check for **SRS_ prefix
            if !after_marker.starts_with("**SRS_") {
                continue;
            }

            // Extract tag name: starts after "**", scan uppercase/digits/underscores
            let tag_start = &after_marker[2..];
            let tag_end = srs::id_chars_end(tag_start.as_bytes(), 0);

            let tag = &tag_start[..tag_end];

            // Validate the tag has proper SRS format with _DD_DDD suffix
            if !srs::is_id(tag.as_bytes()) {
                continue;
            }

            let has_bold_open = line.contains("[**");

            if !has_bold_open {
                outputs.push(self.tag_error(
                    file,
                    line_num,
                    tag,
                    "missing bold opening bracket [**",
                ));
                continue;
            }

            // Check for **]** closing on this line or subsequent lines
            if line.contains("**]**") {
                // Single-line tag, all good
                continue;
            }

            // Scan subsequent lines for **]** (multi-line tag)
            let max_scan = std::cmp::min(lines.len(), line_idx + 50);
            let mut close_line_idx: Option<usize> = None;
            for (scan_offset, subsequent) in lines[line_idx + 1..max_scan].iter().enumerate() {
                // Strip optional list markers before checking for new tag
                let after_list = md::strip_list_marker(subsequent);
                // Stop if we hit another SRS tag definition
                if after_list.starts_with("**SRS_") {
                    break;
                }
                if subsequent.contains("**]**") {
                    close_line_idx = Some(line_idx + 1 + scan_offset);
                    break;
                }
            }

            if let Some(close_idx) = close_line_idx {
                // Found closing on a subsequent line — check for gratuitous multi-line.
                // If all intermediate lines are blank AND the close line itself has no
                // content besides **]**, the tag should have been single-line.
                let all_intermediate_blank =
                    (line_idx + 1..close_idx).all(|i| lines[i].trim().is_empty());
                let close_has_content = !lines[close_idx].replace("**]**", "").trim().is_empty();
                if all_intermediate_blank && !close_has_content {
                    outputs.push(self.tag_error(
                        file,
                        line_num,
                        tag,
                        "gratuitous multi-line tag (closing **]** should be on same line)",
                    ));
                }
            } else {
                // No closing found
                let problem = if line.contains("]*/") {
                    "C-comment-style closing ]*/ (should be **]**)"
                } else if line.contains("**]") {
                    "missing trailing ** after **]"
                } else {
                    "missing closing **]**"
                };
                outputs.push(self.tag_error(file, line_num, tag, problem));
            }
        }
        outputs
    }

    fn finalize(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }
}
