// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use crate::srs;
use crate::text::LineIndex;
use std::collections::HashMap;
use std::path::MAIN_SEPARATOR;

struct SrsEntry {
    file_path: String,
    relative_path: String,
    line_number: usize,
}

pub struct SrsUniqueness {
    tags: HashMap<String, SrsEntry>,
    total_tags: i32,
    files_scanned: i32,
}

impl SrsUniqueness {
    pub fn new() -> Self {
        Self {
            tags: HashMap::new(),
            total_tags: 0,
            files_scanned: 0,
        }
    }
}

fn extract_filename(path: &str) -> &str {
    if let Some(pos) = path.rfind(MAIN_SEPARATOR) {
        &path[pos + 1..]
    } else if let Some(pos) = path.rfind('/') {
        &path[pos + 1..]
    } else {
        path
    }
}

impl Check for SrsUniqueness {
    fn name(&self) -> &'static str {
        "srs_uniqueness"
    }

    fn description(&self) -> &str {
        "Validates that SRS tags are unique across requirement documents"
    }

    fn file_types(&self) -> u32 {
        FILE_TYPE_MD
    }

    fn requires_devdoc(&self) -> bool {
        true
    }

    fn init(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        self.tags.clear();
        self.total_tags = 0;
        self.files_scanned = 0;
        Vec::new()
    }

    fn check_file(&mut self, file: &FileInfo, _config: &ValidatorConfig) -> Vec<Output> {
        let mut outputs = Vec::new();
        if file.type_flags & FILE_TYPE_MD == 0 {
            return outputs;
        }
        if file.type_flags & FILE_FLAG_IN_DEVDOC == 0 {
            return outputs;
        }

        self.files_scanned += 1;

        let content = &file.content;
        let len = content.len();
        let line_index = LineIndex::new(content);
        let mut p = 0usize;

        while p + 6 < len {
            // Find '*'
            let star = match content[p..].iter().position(|&b| b == b'*') {
                Some(pos) => p + pos,
                None => break,
            };

            if star + 6 >= len {
                break;
            }

            if content[star + 1] == b'*'
                && content[star + 2] == b'S'
                && content[star + 3] == b'R'
                && content[star + 4] == b'S'
                && content[star + 5] == b'_'
            {
                let tag_start = star + 2; // 'S' of SRS

                // Scan forward for ':' (end of tag), after "**SRS_"
                let colon = srs::id_chars_end(content, star + 6);

                if colon >= len || content[colon] != b':' {
                    p = star + 2;
                    continue;
                }

                let tag = match std::str::from_utf8(&content[tag_start..colon]) {
                    Ok(s) => s,
                    Err(_) => {
                        p = star + 2;
                        continue;
                    }
                };

                // Also skip IDs with an empty module and IDs of 256 bytes or more
                let tag = match srs::parse_id(tag) {
                    Some(id) if !id.module.is_empty() && tag.len() < 256 => tag.to_string(),
                    _ => {
                        p = star + 2;
                        continue;
                    }
                };

                let line = line_index.line_of(star);
                self.total_tags += 1;

                if let Some(existing) = self.tags.get(&tag) {
                    let fname1 = extract_filename(&existing.file_path);
                    let fname2 = extract_filename(&file.path);

                    outputs.push(Output::Finding {
                        text: format!(
                            "  [ERROR] Duplicate SRS tag: {}\n          First occurrence: {}:{}\n          Duplicate found in: {}:{}",
                            tag, fname1, existing.line_number, fname2, line
                        ),
                        finding: Finding {
                            check: self.name(),
                            severity: Severity::Error,
                            path: Some(slash_path(&file.relative_path)),
                            line: Some(line),
                            message: format!(
                                "Duplicate SRS tag: {} (first occurrence: {}:{})",
                                tag,
                                slash_path(&existing.relative_path),
                                existing.line_number
                            ),
                        },
                    });
                } else {
                    self.tags.insert(
                        tag,
                        SrsEntry {
                            file_path: file.path.clone(),
                            relative_path: file.relative_path.clone(),
                            line_number: line,
                        },
                    );
                }

                p = colon + 1;
            } else {
                p = star + 1;
            }
        }
        outputs
    }

    fn finalize(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        vec![
            Output::note(""),
            Output::note(format!(
                "  Requirement documents scanned: {}",
                self.files_scanned
            )),
            Output::note(format!("  Total SRS tags found: {}", self.total_tags)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requirements_doc(name: &str) -> FileInfo {
        let relative_path = format!("devdoc{}{}", MAIN_SEPARATOR, name);
        FileInfo {
            path: format!("repo{}{}", MAIN_SEPARATOR, relative_path),
            relative_path,
            type_flags: FILE_TYPE_MD | FILE_FLAG_IN_DEVDOC,
            content: b"**SRS_M_42_001: [** `f` shall succeed. **]**\n".to_vec(),
        }
    }

    #[test]
    fn check_file_names_the_first_occurrence_with_a_slash_path() {
        // arrange
        let mut check = SrsUniqueness::new();
        let config = ValidatorConfig {
            repo_root: "repo".to_string(),
            exclude_folders: Vec::new(),
            check_exclude_folders: Default::default(),
            fix_mode: false,
            submodule_sha: None,
        };
        check.check_file(&requirements_doc("a_requirements.md"), &config);

        // act
        let outputs = check.check_file(&requirements_doc("b_requirements.md"), &config);

        // assert
        let finding = outputs[0].finding().expect("a duplicate tag is a finding");
        assert_eq!(
            finding.message,
            "Duplicate SRS tag: SRS_M_42_001 (first occurrence: devdoc/a_requirements.md:1)"
        );
        assert_eq!(finding.path.as_deref(), Some("devdoc/b_requirements.md"));
    }
}
