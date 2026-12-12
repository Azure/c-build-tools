// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use crate::srs;
use std::path::MAIN_SEPARATOR;

pub struct RequirementsNaming;

impl RequirementsNaming {
    pub fn new() -> Self {
        Self
    }
}

/// Check if content contains an SRS tag pattern: SRS_XXXXXX_DD_DDD
fn content_has_srs_tag(content: &[u8]) -> bool {
    let len = content.len();
    if len < 16 {
        return false;
    }

    let mut i = 0;
    while i + 15 < len {
        if content[i] == b'S'
            && content[i + 1] == b'R'
            && content[i + 2] == b'S'
            && content[i + 3] == b'_'
        {
            let mut p = i + 4;
            let mut found_upper = false;

            while p < len.saturating_sub(6) {
                if content[p] >= b'A' && content[p] <= b'Z' {
                    found_upper = true;
                }
                if found_upper
                    && content[p] == b'_'
                    && content[p + 1].is_ascii_digit()
                    && content[p + 2].is_ascii_digit()
                    && content[p + 3] == b'_'
                    && content[p + 4].is_ascii_digit()
                    && content[p + 5].is_ascii_digit()
                    && content[p + 6].is_ascii_digit()
                {
                    return true;
                }
                if !srs::is_id_char(content[p]) {
                    break;
                }
                p += 1;
            }
        }
        i += 1;
    }
    false
}

impl Check for RequirementsNaming {
    fn name(&self) -> &'static str {
        "requirements_naming"
    }

    fn description(&self) -> &str {
        "Validates that requirement documents follow naming conventions"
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

    fn check_file(&mut self, file: &FileInfo, config: &ValidatorConfig) -> Vec<Output> {
        let mut outputs = Vec::new();
        if file.type_flags & FILE_TYPE_MD == 0 {
            return outputs;
        }
        if file.type_flags & FILE_FLAG_IN_DEVDOC == 0 {
            return outputs;
        }
        if !content_has_srs_tag(&file.content) {
            return outputs;
        }

        // Extract filename
        let filename = if let Some(pos) = file.path.rfind(MAIN_SEPARATOR) {
            &file.path[pos + 1..]
        } else if let Some(pos) = file.path.rfind('/') {
            &file.path[pos + 1..]
        } else {
            &file.path
        };

        if srs::has_requirements_doc_name(filename) {
            return outputs; // Already has correct naming
        }

        if config.fix_mode {
            // Rename: strip .md, append _requirements.md
            if file.path.len() < 3 {
                return outputs;
            }
            let base = &file.path[..file.path.len() - 3];
            let new_path = format!("{}{}", base, srs::REQUIREMENTS_DOC_SUFFIX);
            if std::fs::rename(&file.path, &new_path).is_ok() {
                let new_filename = if let Some(pos) = new_path.rfind(MAIN_SEPARATOR) {
                    &new_path[pos + 1..]
                } else if let Some(pos) = new_path.rfind('/') {
                    &new_path[pos + 1..]
                } else {
                    &new_path
                };
                outputs.push(Output::note(format!(
                    "  [FIXED] {} -> {}",
                    file.relative_path, new_filename
                )));
            } else {
                outputs.push(Output::Finding {
                    text: format!("  [ERROR] Failed to rename {}", file.relative_path),
                    finding: Finding {
                        check: self.name(),
                        severity: Severity::Error,
                        path: Some(slash_path(&file.relative_path)),
                        line: None,
                        message: "Failed to rename".to_string(),
                    },
                });
            }
        } else {
            let message = "requirement file should be named with '_requirements.md' suffix";
            outputs.push(Output::Finding {
                text: format!("  [ERROR] {} - {}", file.relative_path, message),
                finding: Finding {
                    check: self.name(),
                    severity: Severity::Error,
                    path: Some(slash_path(&file.relative_path)),
                    line: None,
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
