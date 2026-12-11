// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! What the checks report: [`Finding`]s, and the other lines of their output.

use std::path::MAIN_SEPARATOR;

/// How serious a [`Finding`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    /// A violation. A validation run fails when any check reports an error.
    Error,
    /// A problem that is reported but does not fail the run.
    Warning,
}

/// A problem that a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The [`Check::name`](crate::checks::Check::name) of the check that found it.
    pub check: &'static str,
    /// Whether the finding fails the run.
    pub severity: Severity,
    /// The file, relative to the repository root and with `/` separators on every platform (see
    /// [`slash_path`]), or `None` when the finding is not about a file (for example when `git`
    /// cannot be run).
    pub path: Option<String>,
    /// The 1-based line in `path` that the finding is about (the first one when the finding counts
    /// several occurrences), or `None` when the finding is about the file as a whole or not about
    /// a file.
    pub line: Option<usize>,
    /// What is wrong, without the location. A path in it, such as another file that the problem
    /// involves, uses `/` like [`Finding::path`].
    pub message: String,
}

/// One item of a check's output. A check returns its outputs in the order the validator prints
/// them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// A finding, with the text the validator prints for it.
    Finding {
        /// The finding.
        finding: Finding,
        /// The finding as the validator prints it: one or more lines, without the last newline.
        /// Each check keeps its own format here; tools other than the validator can use the
        /// fields of `finding` instead.
        text: String,
    },
    /// A line that is not a finding, such as statistics, a fix that the check applied or a file
    /// that passed. The validator prints it as is.
    Note(String),
}

impl Output {
    /// Returns an [`Output::Note`] with the line `note`.
    pub fn note(note: impl Into<String>) -> Self {
        Output::Note(note.into())
    }

    /// Returns the finding, or `None` for a note.
    pub fn finding(&self) -> Option<&Finding> {
        match self {
            Output::Finding { finding, .. } => Some(finding),
            Output::Note(_) => None,
        }
    }
}

/// Returns `path` with the platform's separator replaced by `/`, the form [`Finding::path`] holds,
/// so that a path is the same key on Windows and Linux. The text a check prints keeps the
/// platform's separator.
pub fn slash_path(path: &str) -> String {
    path.replace(MAIN_SEPARATOR, "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_path_replaces_the_platform_separator_with_a_slash() {
        // arrange
        let path = format!("src{0}checks{0}a.c", MAIN_SEPARATOR);

        // act
        let result = slash_path(&path);

        // assert
        assert_eq!(result, "src/checks/a.c");
    }
}
