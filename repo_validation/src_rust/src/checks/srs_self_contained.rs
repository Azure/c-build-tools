// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::finding::{slash_path, Finding, Output, Severity};
use crate::srs;

pub struct SrsSelfContained;

impl SrsSelfContained {
    pub fn new() -> Self {
        Self
    }
}

/// Returns the SRS IDs that `text` cites, in the order they first appear, each once.
///
/// A cited ID is a token `SRS_<MODULE>_<DD>_<DDD>` or `<MODULE>_<DD>_<DDD>`: a whole run of ID
/// characters (see [`srs::is_id_char`]) that starts with an uppercase letter and ends with the
/// developer and sequence numbers. A bare `DD_DDD`, such as the number `10_000`, is not an ID.
fn cited_ids(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut ids: Vec<&str> = Vec::new();
    let mut p = 0usize;
    while p < bytes.len() {
        if !srs::is_id_char(bytes[p]) {
            p += 1;
            continue;
        }
        let end = srs::id_chars_end(bytes, p);
        let token = &bytes[p..end];
        if token[0].is_ascii_uppercase() && srs::has_id_suffix(token) {
            // The token is ASCII and the bytes around it are not ID characters, so its ends are
            // char boundaries
            let id = &text[p..end];
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        p = end;
    }
    ids
}

impl Check for SrsSelfContained {
    fn name(&self) -> &'static str {
        "srs_self_contained"
    }

    fn description(&self) -> &str {
        "Validates SRS requirement text does not cite other SRS IDs"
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
        let Ok(content) = std::str::from_utf8(&file.content) else {
            return Vec::new();
        };

        let mut outputs = Vec::new();
        for requirement in srs::find_requirements(content) {
            let cited = cited_ids(requirement.text);
            if cited.is_empty() {
                continue;
            }
            let message = format!(
                "{} cites {}; state the behavior in full instead",
                requirement.id,
                cited.join(", ")
            );
            outputs.push(Output::Finding {
                text: format!(
                    "  [ERROR] {}:{} - {}",
                    file.relative_path, requirement.line, message
                ),
                finding: Finding {
                    check: self.name(),
                    severity: Severity::Error,
                    path: Some(slash_path(&file.relative_path)),
                    line: Some(requirement.line),
                    message,
                },
            });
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

    /// Runs the check on a requirements document with `content`, and returns the line and message
    /// of each finding.
    fn findings_in(content: &str) -> Vec<(usize, String)> {
        let mut check = SrsSelfContained::new();
        let file = FileInfo {
            path: "repo/devdoc/m_requirements.md".to_string(),
            relative_path: "devdoc/m_requirements.md".to_string(),
            type_flags: FILE_TYPE_MD | FILE_FLAG_IN_DEVDOC,
            content: content.as_bytes().to_vec(),
        };
        let config = ValidatorConfig {
            repo_root: "repo".to_string(),
            exclude_folders: Vec::new(),
            fix_mode: false,
            submodule_sha: None,
        };
        check
            .check_file(&file, &config)
            .iter()
            .filter_map(Output::finding)
            .map(|finding| (finding.line.unwrap(), finding.message.clone()))
            .collect()
    }

    #[test]
    fn check_file_passes_requirements_that_cite_no_ids() {
        // arrange
        let content = concat!(
            "# m requirements\n",
            "\n",
            "**SRS_M_01_001: [** If `handle` is `NULL`, `m_open` shall fail and return `NULL`. **]**\n",
            "\n",
            "**SRS_M_01_002: [** Otherwise, `m_open` shall return a new `M_HANDLE`. **]**\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn check_file_reports_a_requirement_that_cites_an_srs_id() {
        // arrange
        let content = concat!(
            "# m requirements\n",
            "\n",
            "**SRS_X_01_001: [** `m_open` shall open the file. **]**\n",
            "\n",
            "**SRS_X_01_003: [** `m_reopen` shall behave as in SRS_X_01_002. **]**\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(
            findings,
            [(
                5,
                "SRS_X_01_003 cites SRS_X_01_002; state the behavior in full instead".to_string()
            )]
        );
    }

    #[test]
    fn check_file_reports_a_requirement_that_cites_an_id_without_the_srs_prefix() {
        // arrange
        let content = "**SRS_M_01_002: [** `m_close` shall undo what MODULE_01_002 did. **]**\n";

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(
            findings,
            [(
                1,
                "SRS_M_01_002 cites MODULE_01_002; state the behavior in full instead".to_string()
            )]
        );
    }

    #[test]
    fn check_file_reports_a_requirement_that_cites_an_id_in_backticks() {
        // arrange
        let content = "**SRS_M_01_004: [** See `SRS_OTHER_42_007` for the errors. **]**\n";

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(
            findings,
            [(
                1,
                "SRS_M_01_004 cites SRS_OTHER_42_007; state the behavior in full instead"
                    .to_string()
            )]
        );
    }

    #[test]
    fn check_file_does_not_report_a_numeric_literal() {
        // arrange
        let content = concat!(
            "**SRS_M_01_005: [** `m_wait` shall wait 10_000 ms, then 1_000_000 ms. **]**\n",
            "\n",
            "**SRS_M_01_006: [** `m_size` shall return 0x10_000. **]**\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn check_file_does_not_report_lowercase_identifiers_or_tokens_that_run_on() {
        // arrange
        let content = concat!(
            "**SRS_M_01_007: [** `m_run` shall call `my_module_01_002` and `Mod_01_002`. **]**\n",
            "\n",
            "**SRS_M_01_008: [** `m_run` shall return FOO_01_0023 or XFOO_01_002_. **]**\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn check_file_does_not_report_ids_outside_the_requirement_text() {
        // arrange
        let content = concat!(
            "## m_open (see SRS_M_01_001)\n",
            "\n",
            "**SRS_M_01_009: [** `m_open` shall open the file. **]**\n",
            "\n",
            "Note: this replaces SRS_OLD_01_001 and `SRS_OLD_01_002`.\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn check_file_reports_nested_requirement_list_items_at_their_lines() {
        // arrange
        let content = concat!(
            "**SRS_M_01_010: [** `m_open` shall: **]**\n",
            "\n",
            "- **SRS_M_01_011: [** Allocate the handle. **]**\n",
            "\n",
            "  - **SRS_M_01_012: [** If allocating fails, do as SRS_M_01_020 says. **]**\n",
            "\n",
            "    - **SRS_M_01_013: [** Call `open`,\n",
            "      as `SRS_M_01_021` does. **]**\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(
            findings,
            [
                (
                    5,
                    "SRS_M_01_012 cites SRS_M_01_020; state the behavior in full instead"
                        .to_string()
                ),
                (
                    7,
                    "SRS_M_01_013 cites SRS_M_01_021; state the behavior in full instead"
                        .to_string()
                ),
            ]
        );
    }

    #[test]
    fn check_file_reports_a_requirement_that_cites_several_ids_once() {
        // arrange
        let content = concat!(
            "**SRS_M_01_014: [** `m_close` shall do as SRS_M_01_002 and `OTHER_02_040`, ",
            "and as SRS_M_01_002 again. **]**\n",
        );

        // act
        let findings = findings_in(content);

        // assert
        assert_eq!(
            findings,
            [(
                1,
                "SRS_M_01_014 cites SRS_M_01_002, OTHER_02_040; state the behavior in full instead"
                    .to_string()
            )]
        );
    }

    #[test]
    fn check_file_reports_the_path_and_text_of_a_finding() {
        // arrange
        let mut check = SrsSelfContained::new();
        let file = FileInfo {
            path: "repo/devdoc/m_requirements.md".to_string(),
            relative_path: "devdoc/m_requirements.md".to_string(),
            type_flags: FILE_TYPE_MD | FILE_FLAG_IN_DEVDOC,
            content: b"**SRS_M_01_001: [** Do as SRS_M_01_002. **]**\r\n".to_vec(),
        };
        let config = ValidatorConfig {
            repo_root: "repo".to_string(),
            exclude_folders: Vec::new(),
            fix_mode: false,
            submodule_sha: None,
        };

        // act
        let outputs = check.check_file(&file, &config);

        // assert
        let message = "SRS_M_01_001 cites SRS_M_01_002; state the behavior in full instead";
        assert_eq!(
            outputs,
            [Output::Finding {
                finding: Finding {
                    check: "srs_self_contained",
                    severity: Severity::Error,
                    path: Some("devdoc/m_requirements.md".to_string()),
                    line: Some(1),
                    message: message.to_string(),
                },
                text: format!("  [ERROR] devdoc/m_requirements.md:1 - {message}"),
            }]
        );
    }
}
