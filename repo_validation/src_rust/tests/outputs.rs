// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Runs every check over the fixtures in `repo_validation/tests` and checks that what the
//! validator prints as an error or a warning is a finding with that severity, so that `--report`
//! and other users of the findings count everything that the validator prints.

use repo_validator_rs::config::ValidatorConfig;
use repo_validator_rs::finding::{Output, Severity};
use repo_validator_rs::{checks, file_walker};

#[test]
fn every_error_or_warning_line_of_the_fixtures_is_a_finding_with_that_severity() {
    // arrange
    let config = ValidatorConfig {
        repo_root: concat!(env!("CARGO_MANIFEST_DIR"), "/../tests").to_string(),
        exclude_folders: vec!["deps".to_string(), "cmake".to_string()],
        fix_mode: false,
        submodule_sha: None,
    };
    let mut all_checks = checks::all_checks();
    let mut outputs = Vec::new();

    // act
    file_walker::run_checks(&config, &mut all_checks, &mut |output| outputs.push(output));

    // assert
    let mut findings = 0;
    for output in &outputs {
        match output {
            Output::Finding { finding, text } => {
                findings += 1;
                if text.contains("[ERROR]") || text.contains("[FAIL]") {
                    assert_eq!(finding.severity, Severity::Error, "{}", text);
                } else if text.contains("[WARN]") {
                    assert_eq!(finding.severity, Severity::Warning, "{}", text);
                }
                if let Some(path) = &finding.path {
                    assert!(!path.contains('\\'), "{}", path);
                }
            }
            Output::Note(note) => {
                for marker in ["[ERROR]", "[FAIL]", "[WARN]"] {
                    assert!(!note.contains(marker), "note with {}: {}", marker, note);
                }
            }
        }
    }
    assert!(findings > 0, "the fixtures should give findings");
}
