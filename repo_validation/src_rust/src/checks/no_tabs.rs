// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use std::fs;

pub struct NoTabs;

impl NoTabs {
    pub fn new() -> Self {
        Self
    }
}

impl Check for NoTabs {
    fn name(&self) -> &'static str {
        "no_tabs"
    }

    fn description(&self) -> &str {
        "Validates that source files do not contain tab characters"
    }

    fn file_types(&self) -> u32 {
        FILE_TYPE_C | FILE_TYPE_H | FILE_TYPE_CPP | FILE_TYPE_HPP | FILE_TYPE_CS | FILE_TYPE_MD
    }

    fn requires_devdoc(&self) -> bool {
        false
    }

    fn init(&mut self, _config: &ValidatorConfig) -> Vec<Output> {
        Vec::new()
    }

    fn check_file(&mut self, file: &FileInfo, config: &ValidatorConfig) -> Vec<Output> {
        let content = &file.content;
        let mut tab_count = 0usize;
        let mut first_tab_line = 0usize;
        let mut current_line = 1usize;

        for &b in content.iter() {
            if b == b'\t' {
                tab_count += 1;
                if first_tab_line == 0 {
                    first_tab_line = current_line;
                }
            }
            if b == b'\n' {
                current_line += 1;
            }
        }

        let mut outputs = Vec::new();
        if tab_count > 0 {
            if config.fix_mode {
                let mut new_content = Vec::with_capacity(content.len() + tab_count * 3);
                for &b in content.iter() {
                    if b == b'\t' {
                        new_content.extend_from_slice(b"    ");
                    } else {
                        new_content.push(b);
                    }
                }
                if fs::write(&file.path, &new_content).is_ok() {
                    outputs.push(Output::note(format!(
                        "  [FIXED] {} - replaced {} tab(s) with spaces",
                        file.relative_path, tab_count
                    )));
                }
            } else {
                let message = format!("contains {} tab(s)", tab_count);
                outputs.push(Output::Finding {
                    text: format!(
                        "  [ERROR] {} - {}, first at line {}",
                        file.relative_path, message, first_tab_line
                    ),
                    finding: Finding {
                        check: self.name(),
                        severity: Severity::Error,
                        path: Some(slash_path(&file.relative_path)),
                        line: Some(first_tab_line),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_file_reports_an_error_at_the_first_tab() {
        // arrange
        let mut check = NoTabs::new();
        let config = ValidatorConfig {
            repo_root: "repo".to_string(),
            exclude_folders: Vec::new(),
            check_exclude_folders: Default::default(),
            fix_mode: false,
            submodule_sha: None,
        };
        let file = FileInfo {
            path: "repo/src/a.c".to_string(),
            relative_path: "src/a.c".to_string(),
            type_flags: FILE_TYPE_C,
            content: b"int a;\r\n\tint b;\r\n\tint c;\r\n".to_vec(),
        };

        // act
        let outputs = check.check_file(&file, &config);

        // assert
        assert_eq!(
            outputs,
            [Output::Finding {
                finding: Finding {
                    check: "no_tabs",
                    severity: Severity::Error,
                    path: Some("src/a.c".to_string()),
                    line: Some(2),
                    message: "contains 2 tab(s)".to_string(),
                },
                text: "  [ERROR] src/a.c - contains 2 tab(s), first at line 2".to_string(),
            }]
        );
    }
}
