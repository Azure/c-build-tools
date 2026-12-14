// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Walks a repository and hands each matching file to the checks.

use std::fs;
use std::path::{Path, MAIN_SEPARATOR};

use crate::checks::Check;
use crate::config::*;
use crate::finding::Output;
use crate::srs;

/// Classify a filename by extension, returning a bitmask value.
/// Uses u32 bitmask (not an enum) because file_types flags are combined
/// with bitwise OR for multi-type checks and merged with location flags
/// (FILE_FLAG_IN_DEVDOC, FILE_FLAG_IS_UT) into a single type_flags field.
pub fn classify_file_type(filename: &str) -> u32 {
    if let Some(dot_pos) = filename.rfind('.') {
        match &filename[dot_pos..] {
            ".c" => FILE_TYPE_C,
            ".h" => FILE_TYPE_H,
            ".cpp" => FILE_TYPE_CPP,
            ".hpp" => FILE_TYPE_HPP,
            ".cs" => FILE_TYPE_CS,
            ".md" => FILE_TYPE_MD,
            ".txt" => FILE_TYPE_TXT,
            _ => 0,
        }
    } else {
        0
    }
}

/// Returns whether `relative_path` is one of `exclude_folders` or lies under one of them.
/// Both `/` and `\` separators are accepted in either argument.
pub fn is_path_excluded(relative_path: &str, exclude_folders: &[String]) -> bool {
    // Compare with '/' separators, so that a nested folder such as "a/b" is also excluded on Windows
    let relative_path = relative_path.replace('\\', "/");
    for folder in exclude_folders {
        if folder.is_empty() {
            continue;
        }
        let folder = folder.replace('\\', "/");
        if relative_path.starts_with(folder.as_str()) {
            let rest = &relative_path[folder.len()..];
            if rest.is_empty() || rest.starts_with('/') {
                return true;
            }
        }
    }
    false
}

/// Walks `config.repo_root` and passes every file that an active check reads to that check.
/// The checks' outputs are passed to `on_output` in the order the checks return them.
///
/// Hidden entries (names starting with `.`) and `config.exclude_folders` are skipped.
pub fn walk_repository(
    config: &ValidatorConfig,
    checks: &mut [Box<dyn Check>],
    on_output: &mut dyn FnMut(Output),
) {
    walk_directory_recursive(config, checks, Path::new(&config.repo_root), on_output);
}

/// Runs `checks` over the repository: each check's [`Check::init`], then [`walk_repository`], then
/// each check's [`Check::finalize`]. Every output is passed to `on_output` in that order.
pub fn run_checks(
    config: &ValidatorConfig,
    checks: &mut [Box<dyn Check>],
    on_output: &mut dyn FnMut(Output),
) {
    for check in checks.iter_mut() {
        check.init(config).into_iter().for_each(&mut *on_output);
    }
    walk_repository(config, checks, on_output);
    for check in checks.iter_mut() {
        check.finalize(config).into_iter().for_each(&mut *on_output);
    }
}

fn walk_directory_recursive(
    config: &ValidatorConfig,
    checks: &mut [Box<dyn Check>],
    dir: &Path,
    on_output: &mut dyn FnMut(Output),
) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries {
        // Skip entries that can't be read (e.g., permission errors)
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();

        // Skip hidden directories/files (starting with '.')
        if name_str.starts_with('.') {
            continue;
        }

        let full_path = entry.path();
        let full_path_str = full_path.to_string_lossy().to_string();

        // Compute relative path
        let relative = if full_path_str.len() > config.repo_root.len() {
            let r = &full_path_str[config.repo_root.len()..];
            if r.starts_with(MAIN_SEPARATOR) || r.starts_with('/') || r.starts_with('\\') {
                &r[1..]
            } else {
                r
            }
        } else {
            &name_str
        };
        let relative = relative.to_string();

        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };

        if file_type.is_dir() {
            if !is_path_excluded(&relative, &config.exclude_folders) {
                walk_directory_recursive(config, checks, &full_path, on_output);
            }
        } else if file_type.is_file() && !is_path_excluded(&relative, &config.exclude_folders) {
            process_file(config, checks, &full_path_str, &relative, on_output);
        }
    }
}

fn process_file(
    config: &ValidatorConfig,
    checks: &mut [Box<dyn Check>],
    full_path: &str,
    relative_path: &str,
    on_output: &mut dyn FnMut(Output),
) {
    // Extract filename
    let filename = if let Some(pos) = full_path.rfind(MAIN_SEPARATOR) {
        &full_path[pos + 1..]
    } else if let Some(pos) = full_path.rfind('/') {
        &full_path[pos + 1..]
    } else {
        full_path
    };

    let file_type = classify_file_type(filename);
    if file_type == 0 {
        return;
    }

    let in_devdoc = srs::is_in_devdoc_directory(relative_path);

    let mut flags = file_type;
    if in_devdoc {
        flags |= FILE_FLAG_IN_DEVDOC;
    }

    // Check if filename contains _ut.c or _ut.
    if filename.contains("_ut.c") || filename.contains("_ut.") {
        flags |= FILE_FLAG_IS_UT;
    }

    // Determine if any active check needs this file
    let needed = checks.iter().any(|check| {
        if check.requires_devdoc() && !in_devdoc {
            return false;
        }
        if check.file_types() & file_type == 0 {
            return false;
        }
        true
    });

    if !needed {
        return;
    }

    // Read file content (skip unreadable files with a silent continue,
    // matching the original PowerShell scripts' try/catch behavior that
    // printed [WARN] and continued to the next file)
    let content = match fs::read(full_path) {
        Ok(c) => c,
        Err(_) => return,
    };

    let mut file_info = FileInfo {
        path: full_path.to_string(),
        relative_path: relative_path.to_string(),
        type_flags: flags,
        content,
    };

    for check in checks.iter_mut() {
        if check.requires_devdoc() && !in_devdoc {
            continue;
        }
        if check.file_types() & file_type == 0 {
            continue;
        }
        for output in check.check_file(&file_info, config) {
            on_output(output);
        }
        // In fix mode the check may have rewritten the file; the next check reads what it wrote, so
        // that it doesn't write back the content from before that fix.
        if config.fix_mode {
            if let Ok(content) = fs::read(full_path) {
                file_info.content = content;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_path_excluded_matches_nested_folder_with_either_separator() {
        let exclude_folders = vec!["repo_validation/tests".to_string()];

        assert!(is_path_excluded("repo_validation\\tests", &exclude_folders));
        assert!(is_path_excluded(
            "repo_validation\\tests\\a\\b.c",
            &exclude_folders
        ));
        assert!(is_path_excluded(
            "repo_validation/tests/a/b.c",
            &exclude_folders
        ));
        assert!(!is_path_excluded(
            "repo_validation\\tests_2\\b.c",
            &exclude_folders
        ));
        assert!(!is_path_excluded(
            "repo_validation\\README.md",
            &exclude_folders
        ));
        assert!(is_path_excluded(
            "repo_validation/tests/a.c",
            &["repo_validation\\tests".to_string()]
        ));
    }

    #[test]
    fn run_checks_in_fix_mode_passes_each_check_the_file_the_previous_check_fixed() {
        // arrange
        // no_tabs replaces the tab, then md_table_alignment aligns the table; it must not write the
        // tab back
        let repo_root =
            std::env::temp_dir().join(format!("repo_validation_fix_chain_{}", std::process::id()));
        fs::create_dir_all(&repo_root).unwrap();
        let file = repo_root.join("doc.md");
        fs::write(&file, "| a\tb | c |\n|---|---|\n| long text | x |\n").unwrap();
        let config = ValidatorConfig {
            repo_root: repo_root.to_string_lossy().to_string(),
            exclude_folders: Vec::new(),
            fix_mode: true,
            submodule_sha: None,
        };
        let mut checks: Vec<Box<dyn Check>> = crate::checks::all_checks()
            .into_iter()
            .filter(|check| check.name() == "no_tabs" || check.name() == "md_table_alignment")
            .collect();

        // act
        run_checks(&config, &mut checks, &mut |_| {});

        // assert
        let fixed = fs::read_to_string(&file).unwrap();
        fs::remove_dir_all(&repo_root).unwrap();
        assert_eq!(
            fixed,
            "| a    b    | c |\n|-----------|---|\n| long text | x |\n"
        );
    }
}
