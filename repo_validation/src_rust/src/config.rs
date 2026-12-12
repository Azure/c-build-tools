// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Validator configuration and the per-file data passed to the checks.

use crate::file_walker::is_path_excluded;
use std::collections::BTreeMap;

// File type classification bitmask
/// A C source file (`.c`).
pub const FILE_TYPE_C: u32 = 0x0001;
/// A C header file (`.h`).
pub const FILE_TYPE_H: u32 = 0x0002;
/// A C++ source file (`.cpp`).
pub const FILE_TYPE_CPP: u32 = 0x0004;
/// A C++ header file (`.hpp`).
pub const FILE_TYPE_HPP: u32 = 0x0008;
/// A C# source file (`.cs`).
pub const FILE_TYPE_CS: u32 = 0x0010;
/// A Markdown file (`.md`).
pub const FILE_TYPE_MD: u32 = 0x0020;
/// A text file (`.txt`).
pub const FILE_TYPE_TXT: u32 = 0x0040;

// File location flags
/// The file lies directly in a `devdoc` directory.
pub const FILE_FLAG_IN_DEVDOC: u32 = 0x0100;
/// The file name contains `_ut.` (a unit test file).
pub const FILE_FLAG_IS_UT: u32 = 0x0200;

/// A file handed to [`crate::checks::Check::check_file`].
pub struct FileInfo {
    /// The file's full path (the repository root joined with the relative path).
    pub path: String,
    /// The file's path relative to the repository root.
    pub relative_path: String,
    /// The file's `FILE_TYPE_*` bit combined with its `FILE_FLAG_*` bits.
    pub type_flags: u32,
    /// The file's raw content.
    pub content: Vec<u8>,
}

/// Options for a validation run.
pub struct ValidatorConfig {
    /// The repository root, without a trailing separator.
    pub repo_root: String,
    /// Folders (relative to the repository root) that are not scanned.
    pub exclude_folders: Vec<String>,
    /// Folders or files (relative to the repository root) that one check skips, by check name.
    /// The other checks still read them.
    pub check_exclude_folders: BTreeMap<String, Vec<String>>,
    /// Whether checks fix the violations they can fix instead of reporting them.
    pub fix_mode: bool,
    /// Optional override for the c-build-tools submodule SHA (used for testing)
    pub submodule_sha: Option<String>,
}

impl ValidatorConfig {
    /// Returns whether the check named `check` skips `relative_path`, because the path is one of
    /// the check's [`ValidatorConfig::check_exclude_folders`] or lies under one of them.
    pub fn excludes_for(&self, check: &str, relative_path: &str) -> bool {
        self.check_exclude_folders
            .get(check)
            .is_some_and(|folders| is_path_excluded(relative_path, folders))
    }
}
