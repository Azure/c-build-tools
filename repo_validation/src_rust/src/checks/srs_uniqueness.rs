// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::srs;
use std::collections::HashMap;
use std::path::MAIN_SEPARATOR;

struct SrsEntry {
    file_path: String,
    line_number: i32,
}

pub struct SrsUniqueness {
    tags: HashMap<String, SrsEntry>,
    total_tags: i32,
    duplicate_found: bool,
    files_scanned: i32,
}

impl SrsUniqueness {
    pub fn new() -> Self {
        Self {
            tags: HashMap::new(),
            total_tags: 0,
            duplicate_found: false,
            files_scanned: 0,
        }
    }
}

fn compute_line_number(content: &[u8], offset: usize) -> i32 {
    let mut line = 1;
    for &byte in &content[..offset] {
        if byte == b'\n' {
            line += 1;
        }
    }
    line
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
    fn name(&self) -> &str {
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

    fn init(&mut self, _config: &ValidatorConfig) {
        self.tags.clear();
        self.total_tags = 0;
        self.duplicate_found = false;
        self.files_scanned = 0;
    }

    fn check_file(&mut self, file: &FileInfo, _config: &ValidatorConfig) {
        if file.type_flags & FILE_TYPE_MD == 0 {
            return;
        }
        if file.type_flags & FILE_FLAG_IN_DEVDOC == 0 {
            return;
        }

        self.files_scanned += 1;

        let content = &file.content;
        let len = content.len();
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

                let line = compute_line_number(content, star);
                self.total_tags += 1;

                if let Some(existing) = self.tags.get(&tag) {
                    self.duplicate_found = true;

                    let fname1 = extract_filename(&existing.file_path);
                    let fname2 = extract_filename(&file.path);

                    println!("  [ERROR] Duplicate SRS tag: {}", tag);
                    println!(
                        "          First occurrence: {}:{}",
                        fname1, existing.line_number
                    );
                    println!("          Duplicate found in: {}:{}", fname2, line);
                } else {
                    self.tags.insert(
                        tag,
                        SrsEntry {
                            file_path: file.path.clone(),
                            line_number: line,
                        },
                    );
                }

                p = colon + 1;
            } else {
                p = star + 1;
            }
        }
    }

    fn finalize(&mut self, _config: &ValidatorConfig) -> i32 {
        println!();
        println!("  Requirement documents scanned: {}", self.files_scanned);
        println!("  Total SRS tags found: {}", self.total_tags);

        if self.duplicate_found {
            1
        } else {
            0
        }
    }
}
