// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Runs the checks over the fixtures in `repo_validation/tests` and checks that what the validator
//! prints as an error or a warning is a finding with that severity, so that `--report` and other
//! users of the findings count everything that the validator prints.

use repo_validator_rs::config::ValidatorConfig;
use repo_validator_rs::finding::{Output, Severity};
use repo_validator_rs::{checks, file_walker};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests");

/// The SHA that the `validate_c_build_tools_ref` fixtures expect for their c-build-tools submodule.
const TEST_SHA: &str = "aabbccdd00112233445566778899aabbccddeeff";

fn run_all_checks(repo_root: &str, submodule_sha: Option<&str>) -> Vec<Output> {
    let config = ValidatorConfig {
        repo_root: repo_root.to_string(),
        exclude_folders: vec!["deps".to_string(), "cmake".to_string()],
        check_exclude_folders: Default::default(),
        fix_mode: false,
        submodule_sha: submodule_sha.map(str::to_string),
    };
    let mut all_checks = checks::all_checks();
    let mut outputs = Vec::new();
    file_walker::run_checks(&config, &mut all_checks, &mut |output| outputs.push(output));
    outputs
}

/// Asserts that every `[ERROR]` or `[FAIL]` line is an error finding, every `[WARN]` line is a
/// warning finding, and no note has one of those markers; and that finding paths use `/`. Returns
/// the number of error and warning findings.
fn assert_findings_match_text(outputs: &[Output]) -> (usize, usize) {
    let (mut errors, mut warnings) = (0, 0);
    for output in outputs {
        match output {
            Output::Finding { finding, text } => {
                if text.contains("[ERROR]") || text.contains("[FAIL]") {
                    assert_eq!(finding.severity, Severity::Error, "{}", text);
                } else if text.contains("[WARN]") {
                    assert_eq!(finding.severity, Severity::Warning, "{}", text);
                }
                match finding.severity {
                    Severity::Error => errors += 1,
                    Severity::Warning => warnings += 1,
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
    (errors, warnings)
}

#[test]
fn every_error_line_of_the_fixtures_is_an_error_finding() {
    // arrange

    // act
    let outputs = run_all_checks(FIXTURES, None);

    // assert
    let (errors, _) = assert_findings_match_text(&outputs);
    assert!(errors > 0, "the fixtures should give error findings");
}

#[test]
fn every_warn_and_fail_line_of_the_c_build_tools_ref_fixtures_is_a_finding_with_that_severity() {
    // arrange
    let fixtures = format!("{}/validate_c_build_tools_ref", FIXTURES);
    let roots = [
        "valid_master_ref",
        "valid_sha_ref",
        "no_submodule",
        "invalid_sha_ref",
        "multiple_files",
        "missing_ref",
    ];
    let mut outputs = Vec::new();

    // act
    for root in roots {
        outputs.extend(run_all_checks(
            &format!("{}/{}", fixtures, root),
            Some(TEST_SHA),
        ));
    }

    // assert
    let (errors, warnings) = assert_findings_match_text(&outputs);
    assert!(
        errors > 0,
        "invalid_sha_ref and multiple_files should give [FAIL] findings"
    );
    assert!(warnings > 0, "missing_ref should give a [WARN] finding");
}
