// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Runs the `repo_validator_rs` binary with the per-repository check settings: `--disable-check`
//! and `--check-exclude-folders`.

use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests");

/// The SHA that the `validate_c_build_tools_ref` fixtures expect for their c-build-tools submodule.
const TEST_SHA: &str = "aabbccdd00112233445566778899aabbccddeeff";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_repo_validator_rs"))
        .args(args)
        .output()
        .expect("repo_validator_rs runs")
}

fn has_tabs_fixture() -> String {
    format!("{}/validate_no_tabs/has_tabs", FIXTURES)
}

/// Returns the errors and files of `check`'s row in the `--report` table, or `None` when the table
/// has no row for it.
fn report_row(stdout: &str, check: &str) -> Option<(usize, usize)> {
    stdout.lines().find_map(|line| {
        let columns: Vec<&str> = line.split_whitespace().collect();
        match columns.as_slice() {
            [name, errors, _warnings, files] if *name == check => {
                Some((errors.parse().ok()?, files.parse().ok()?))
            }
            _ => None,
        }
    })
}

#[test]
fn disable_check_leaves_the_check_out_of_the_run() {
    // arrange
    let root = has_tabs_fixture();

    // act
    let output = run(&[
        "--repo-root",
        &root,
        "--check",
        "no_tabs",
        "--check",
        "file_endings",
        "--disable-check",
        "no_tabs",
        "--report",
    ]);

    // assert
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", stdout);
    assert!(stdout.contains("Disabled checks: no_tabs"), "{}", stdout);
    assert_eq!(report_row(&stdout, "no_tabs"), None, "{}", stdout);
    assert_eq!(
        report_row(&stdout, "file_endings"),
        Some((2, 2)),
        "{}",
        stdout
    );
}

#[test]
fn check_exclude_folders_skips_the_files_for_that_check_only() {
    // arrange
    let root = has_tabs_fixture();

    // act
    let output = run(&[
        "--repo-root",
        &root,
        "--check",
        "no_tabs",
        "--check",
        "file_endings",
        "--check-exclude-folders",
        "no_tabs=test_file.c,test_file.h",
        "--report",
    ]);

    // assert
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", stdout);
    assert!(
        stdout.contains("Excluded folders for no_tabs: test_file.c, test_file.h"),
        "{}",
        stdout
    );
    assert_eq!(report_row(&stdout, "no_tabs"), Some((1, 1)), "{}", stdout);
    assert_eq!(
        report_row(&stdout, "file_endings"),
        Some((2, 2)),
        "{}",
        stdout
    );
}

#[test]
fn check_exclude_folders_applies_to_a_check_that_finds_its_own_files() {
    // arrange
    let root = format!("{}/validate_c_build_tools_ref/multiple_files", FIXTURES);
    let args = [
        "--repo-root",
        &root,
        "--check",
        "c_build_tools_ref",
        "--submodule-sha",
        TEST_SHA,
    ];

    // act
    let without = run(&args);
    let with = run(&[
        &args[..],
        &[
            "--check-exclude-folders",
            "c_build_tools_ref=build/devops_gated_passthrough.yml",
        ],
    ]
    .concat());

    // assert
    assert!(!without.status.success());
    assert!(
        with.status.success(),
        "{}",
        String::from_utf8_lossy(&with.stdout)
    );
}

#[test]
fn an_unknown_check_in_disable_check_is_an_error() {
    // arrange
    let root = has_tabs_fixture();

    // act
    let output = run(&["--repo-root", &root, "--disable-check", "no_such_check"]);

    // assert
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("Error: unknown check 'no_such_check' in --disable-check"));
}

#[test]
fn an_unknown_check_in_check_exclude_folders_is_an_error() {
    // arrange
    let root = has_tabs_fixture();

    // act
    let output = run(&[
        "--repo-root",
        &root,
        "--check-exclude-folders",
        "no_such_check=src",
    ]);

    // assert
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("Error: unknown check 'no_such_check' in --check-exclude-folders"));
}

#[test]
fn check_exclude_folders_without_a_check_name_is_an_error() {
    // arrange
    let root = has_tabs_fixture();

    // act
    let output = run(&["--repo-root", &root, "--check-exclude-folders", "src"]);

    // assert
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("Error: --check-exclude-folders src is not <check>=<folders>"));
}
