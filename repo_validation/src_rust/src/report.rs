// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Counts of findings per check, which `repo_validator_rs --report` prints.

use crate::finding::{Finding, Severity};
use std::collections::{BTreeMap, HashSet};
use std::fmt;

/// Counts of findings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// The number of findings with [`Severity::Error`].
    pub errors: usize,
    /// The number of findings with [`Severity::Warning`].
    pub warnings: usize,
    /// The number of files with at least one finding. Findings without a path are not counted
    /// here.
    pub files: usize,
}

/// The counts of one check's findings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckCounts {
    /// The check's name.
    pub check: &'static str,
    /// The counts of the check's findings.
    pub counts: Counts,
}

/// Counts of findings per check.
///
/// Its [`Display`](fmt::Display) output is a table with a row per check and a total row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// One entry per check, sorted by check name.
    pub checks: Vec<CheckCounts>,
    /// The counts of all the findings. A file with findings of several checks is counted once.
    pub total: Counts,
}

impl Report {
    /// Counts `findings` per check. Every check named in `checks` gets an entry, also when it has
    /// no findings, and so does every other check that has findings.
    pub fn new(checks: &[&'static str], findings: &[Finding]) -> Self {
        let mut per_check: BTreeMap<&'static str, (Counts, HashSet<&str>)> = checks
            .iter()
            .map(|&check| (check, (Counts::default(), HashSet::new())))
            .collect();
        let mut total = Counts::default();
        let mut all_files = HashSet::new();

        for finding in findings {
            let (counts, files) = per_check.entry(finding.check).or_default();
            match finding.severity {
                Severity::Error => {
                    counts.errors += 1;
                    total.errors += 1;
                }
                Severity::Warning => {
                    counts.warnings += 1;
                    total.warnings += 1;
                }
            }
            if let Some(path) = &finding.path {
                files.insert(path.as_str());
                all_files.insert(path.as_str());
            }
        }
        total.files = all_files.len();

        let checks = per_check
            .into_iter()
            .map(|(check, (mut counts, files))| {
                counts.files = files.len();
                CheckCounts { check, counts }
            })
            .collect();
        Self { checks, total }
    }
}

fn write_row(f: &mut fmt::Formatter<'_>, name: &str, counts: &Counts) -> fmt::Result {
    writeln!(
        f,
        "  {:<25}{:>8}{:>10}{:>7}",
        name, counts.errors, counts.warnings, counts.files
    )
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "  {:<25}{:>8}{:>10}{:>7}",
            "Check", "Errors", "Warnings", "Files"
        )?;
        for check in &self.checks {
            write_row(f, check.check, &check.counts)?;
        }
        write_row(f, "Total", &self.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(check: &'static str, severity: Severity, path: Option<&str>) -> Finding {
        Finding {
            check,
            severity,
            path: path.map(str::to_string),
            line: None,
            message: "problem".to_string(),
        }
    }

    #[test]
    fn new_counts_errors_warnings_and_files_per_check_sorted_by_name() {
        // arrange
        let findings = [
            finding("no_tabs", Severity::Error, Some("a.c")),
            finding("c_build_tools_ref", Severity::Warning, Some("build/a.yml")),
            finding("no_tabs", Severity::Error, Some("a.c")),
            finding("c_build_tools_ref", Severity::Error, None),
            finding("no_tabs", Severity::Error, Some("b.h")),
        ];

        // act
        let report = Report::new(&["no_tabs", "file_endings", "c_build_tools_ref"], &findings);

        // assert
        assert_eq!(
            report.checks,
            [
                CheckCounts {
                    check: "c_build_tools_ref",
                    counts: Counts {
                        errors: 1,
                        warnings: 1,
                        files: 1,
                    },
                },
                CheckCounts {
                    check: "file_endings",
                    counts: Counts::default(),
                },
                CheckCounts {
                    check: "no_tabs",
                    counts: Counts {
                        errors: 3,
                        warnings: 0,
                        files: 2,
                    },
                },
            ]
        );
    }

    #[test]
    fn new_counts_a_file_with_findings_of_several_checks_once_in_the_total() {
        // arrange
        let findings = [
            finding("no_tabs", Severity::Error, Some("a.c")),
            finding("file_endings", Severity::Error, Some("a.c")),
            finding("file_endings", Severity::Warning, Some("b.c")),
        ];

        // act
        let report = Report::new(&["file_endings", "no_tabs"], &findings);

        // assert
        assert_eq!(
            report.total,
            Counts {
                errors: 2,
                warnings: 1,
                files: 2,
            }
        );
    }

    #[test]
    fn new_adds_checks_that_have_findings_but_are_not_named() {
        // arrange
        let findings = [finding("srs_format", Severity::Error, Some("devdoc/a.md"))];

        // act
        let report = Report::new(&[], &findings);

        // assert
        assert_eq!(
            report.checks,
            [CheckCounts {
                check: "srs_format",
                counts: Counts {
                    errors: 1,
                    warnings: 0,
                    files: 1,
                },
            }]
        );
    }

    #[test]
    fn display_writes_a_row_per_check_and_a_total_row() {
        // arrange
        let findings = [
            finding("no_tabs", Severity::Error, Some("a.c")),
            finding("c_build_tools_ref", Severity::Warning, Some("build/a.yml")),
        ];
        let report = Report::new(&["no_tabs", "c_build_tools_ref"], &findings);

        // act
        let text = report.to_string();

        // assert
        assert_eq!(
            text,
            concat!(
                "  Check                      Errors  Warnings  Files\n",
                "  c_build_tools_ref               0         1      1\n",
                "  no_tabs                         1         0      1\n",
                "  Total                           1         1      2\n",
            )
        );
    }
}
