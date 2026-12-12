// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use crate::srs;
use crate::text::LineIndex;
use std::fs;

pub struct NoBackticksInSrs;

impl NoBackticksInSrs {
    pub fn new() -> Self {
        Self
    }
}

/// Find SRS tags with backticks in the bracketed text, and return their byte offsets
/// Pattern: SRS_<MODULE>_DD_DDD : [ text with ` backticks ` ]
fn find_srs_backticks(content: &[u8]) -> Vec<usize> {
    let len = content.len();
    let mut offsets = Vec::new();
    let mut p = 0usize;

    while p + 4 < len {
        // Find 'S'
        let srs_start = match content[p..].iter().position(|&b| b == b'S') {
            Some(pos) => p + pos,
            None => break,
        };

        if srs_start + 4 >= len {
            break;
        }

        if content[srs_start + 1] == b'R'
            && content[srs_start + 2] == b'S'
            && content[srs_start + 3] == b'_'
        {
            // Scan module/tag chars
            let mut q = srs::id_chars_end(content, srs_start + 4);

            // Skip optional whitespace
            while q < len && (content[q] == b' ' || content[q] == b'\t') {
                q += 1;
            }

            // Check for colon
            if q < len && content[q] == b':' {
                q += 1;
                // Skip whitespace
                while q < len && (content[q] == b' ' || content[q] == b'\t') {
                    q += 1;
                }

                // Check for opening bracket
                if q < len && content[q] == b'[' {
                    q += 1;
                    let mut has_backtick = false;
                    while q < len && content[q] != b']' {
                        if content[q] == b'`' {
                            has_backtick = true;
                        }
                        q += 1;
                    }

                    if has_backtick && q < len && content[q] == b']' {
                        offsets.push(srs_start);
                    }
                }
            }
            p = if q < len { q } else { len };
        } else {
            p = srs_start + 1;
        }
    }

    offsets
}

/// Fix: remove backticks from SRS bracketed text
fn fix_srs_backticks(content: &[u8]) -> Vec<u8> {
    let len = content.len();
    let mut result = Vec::with_capacity(len);
    let mut p = 0usize;

    while p < len {
        if p + 4 <= len
            && content[p] == b'S'
            && content[p + 1] == b'R'
            && content[p + 2] == b'S'
            && content[p + 3] == b'_'
        {
            // Copy "SRS_"
            result.push(content[p]);
            result.push(content[p + 1]);
            result.push(content[p + 2]);
            result.push(content[p + 3]);
            p += 4;

            // Copy module/tag chars
            let tag_end = srs::id_chars_end(content, p);
            result.extend_from_slice(&content[p..tag_end]);
            p = tag_end;

            // Copy whitespace
            while p < len && (content[p] == b' ' || content[p] == b'\t') {
                result.push(content[p]);
                p += 1;
            }

            // Check for colon
            if p < len && content[p] == b':' {
                result.push(content[p]);
                p += 1;

                // Copy whitespace
                while p < len && (content[p] == b' ' || content[p] == b'\t') {
                    result.push(content[p]);
                    p += 1;
                }

                // Check for bracket
                if p < len && content[p] == b'[' {
                    result.push(content[p]);
                    p += 1;

                    // Inside bracket: copy everything except backticks until ]
                    while p < len && content[p] != b']' {
                        if content[p] != b'`' {
                            result.push(content[p]);
                        }
                        p += 1;
                    }

                    // Copy closing bracket if present
                    if p < len && content[p] == b']' {
                        result.push(content[p]);
                        p += 1;
                    }
                }
            }
        } else {
            result.push(content[p]);
            p += 1;
        }
    }

    result
}

impl Check for NoBackticksInSrs {
    fn name(&self) -> &'static str {
        "no_backticks_in_srs"
    }

    fn description(&self) -> &str {
        "Validates SRS comments do not contain markdown backticks"
    }

    fn file_types(&self) -> u32 {
        FILE_TYPE_C | FILE_TYPE_H | FILE_TYPE_CPP | FILE_TYPE_HPP | FILE_TYPE_CS
    }

    fn requires_devdoc(&self) -> bool {
        false
    }

    fn init(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }

    fn check_file(&mut self, file: &FileInfo, config: &ValidatorConfig) -> Vec<Output> {
        let mut outputs = Vec::new();
        let offsets = find_srs_backticks(&file.content);
        let match_count = offsets.len();

        if match_count > 0 {
            if config.fix_mode {
                let fixed = fix_srs_backticks(&file.content);
                if fs::write(&file.path, &fixed).is_ok() {
                    outputs.push(Output::note(format!(
                        "  [FIXED] {} - removed backticks from {} SRS requirement(s)",
                        file.relative_path, match_count
                    )));
                }
            } else {
                let message = format!("{} SRS requirement(s) contain backticks", match_count);
                outputs.push(Output::Finding {
                    text: format!("  [ERROR] {} - {}", file.relative_path, message),
                    finding: Finding {
                        check: self.name(),
                        severity: Severity::Error,
                        path: Some(slash_path(&file.relative_path)),
                        line: Some(LineIndex::new(&file.content).line_of(offsets[0])),
                        message,
                    },
                });
            }
        }
        outputs
    }

    fn finalize(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }
}
