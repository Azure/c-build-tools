// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use crate::checks::Check;
use crate::config::*;
use crate::{md, srs};
use std::collections::HashMap;
use std::fs;

pub struct SrsConsistency {
    /// Markdown requirements: tag -> MarkdownReq
    md_requirements: HashMap<String, MarkdownReq>,
    /// Collected C tags for later comparison
    c_tags_collected: Vec<CollectedCTag>,
    /// Tag placement violations
    placement_violations: Vec<PlacementViolation>,
    /// Total requirements found in markdown
    total_md_requirements: i32,
    /// C files scanned
    c_files_scanned: i32,
}

#[allow(dead_code)]
struct MarkdownReq {
    clean_text: String,
    file_path: String,
}

#[allow(dead_code)]
struct CollectedCTag {
    tag: String,
    prefix: String,
    text: String,
    original_match: String,
    match_index: usize,
    has_duplication: bool,
    is_incomplete: bool,
    c_file_path: String,
    c_file_relative: String,
}

struct PlacementViolation {
    file_path: String,
    full_tag: String,
    violation: String,
}

struct InconsistencyRecord {
    tag: String,
    c_file: String,
    c_text: String,
    md_text: String,
    original_match: String,
    match_index: usize,
}

impl SrsConsistency {
    pub fn new() -> Self {
        Self {
            md_requirements: HashMap::new(),
            c_tags_collected: Vec::new(),
            placement_violations: Vec::new(),
            total_md_requirements: 0,
            c_files_scanned: 0,
        }
    }
}

/// Extract SRS tags from markdown content.
/// Pattern: **SRS_MODULE_DD_DDD: [** text **]**
fn extract_markdown_srs_tags(content: &str, file_path: &str) -> Vec<(String, MarkdownReq)> {
    srs::find_requirements(content)
        .into_iter()
        .map(|requirement| {
            (
                requirement.id.to_string(),
                MarkdownReq {
                    clean_text: md::strip_inline_formatting(requirement.text),
                    file_path: file_path.to_string(),
                },
            )
        })
        .collect()
}

struct CTag {
    tag: String,
    prefix: String,
    text: String,
    original_match: String,
    match_index: usize,
    has_duplication: bool,
    is_incomplete: bool,
}

/// Extract SRS tags from C code.
/// Handles block comments, incomplete block comments, and line comments.
fn extract_c_srs_tags(content: &str) -> Vec<CTag> {
    let mut tags = srs::find_tags(content);
    // Report the block comment tags first, then the line comment tags, each in file order
    tags.sort_by_key(|tag| !tag.comment.starts_with("/*"));
    tags.into_iter()
        .map(|tag| {
            let is_block_comment = tag.comment.starts_with("/*");
            CTag {
                tag: tag.id.to_string(),
                prefix: match tag.kind {
                    srs::TagKind::Codes => "Codes",
                    srs::TagKind::Tests => "Tests",
                }
                .to_string(),
                text: normalize_c_text(tag.text),
                original_match: tag.comment.to_string(),
                match_index: tag.offset,
                // Check for duplication
                has_duplication: is_block_comment && tag.comment.matches("]*/").count() > 1,
                is_incomplete: !tag.closed,
            }
        })
        .collect()
}

fn normalize_c_text(text: &str) -> String {
    let parts: Vec<&str> = text.split_whitespace().collect();
    parts.join(" ")
}

/// Determine if a file is a test file based on:
/// - C convention: parent directory name ending with _ut or _int
/// - C# convention: parent directory ending with UnitTests, IntTests, .UnitTests,
///   or .IntTests (e.g., MyProject.UnitTests\SomeTests.cs)
/// - C# convention: filename starting with "Test" (e.g., TestMyAdapter.cs),
///   ending with "Tests.cs" (e.g., AllocateAsyncOperationTests.cs),
///   or ending with "Test.cs" (e.g., AllocateAsyncOperationTest.cs)
fn is_test_file(relative_path: &str) -> bool {
    let parts: Vec<&str> = relative_path.split(['/', '\\']).collect();
    // Check all directory components (not the filename)
    for dir in parts.iter().take(parts.len().saturating_sub(1)) {
        // C convention: directory ends with _ut or _int
        if dir.ends_with("_ut") || dir.ends_with("_int") {
            return true;
        }
        // C# convention: directory ends with UnitTests or IntTests
        if dir.ends_with("UnitTests") || dir.ends_with("IntTests") {
            return true;
        }
    }
    // C# convention: filename starts with "Test", ends with "Tests.cs", or ends with "Test.cs"
    if let Some(filename) = parts.last() {
        if filename.ends_with(".cs")
            && (filename.starts_with("Test")
                || filename.ends_with("Tests.cs")
                || filename.ends_with("Test.cs"))
        {
            return true;
        }
    }
    false
}

/// Fix inconsistencies in a C file by replacing comment text to match markdown
fn fix_c_file_records(file_path: &str, inconsistencies: &[&InconsistencyRecord]) -> bool {
    let content = match fs::read_to_string(file_path) {
        Ok(c) => c,
        Err(_) => return false,
    };

    let mut result = content.clone();
    let mut fixed_count = 0;

    // Sort by match_index descending to avoid offset issues
    let mut sorted: Vec<&&InconsistencyRecord> = inconsistencies.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.match_index));

    for inc in &sorted {
        let old_comment = &inc.original_match;
        if let Some(pos) = result.find(old_comment) {
            if let Some(new_comment) = build_fixed_comment(old_comment, &inc.md_text) {
                result = format!(
                    "{}{}{}",
                    &result[..pos],
                    new_comment,
                    &result[pos + old_comment.len()..]
                );
                fixed_count += 1;
                println!(
                    "  [FIXED] {} in {}",
                    inc.tag,
                    extract_filename_str(file_path)
                );
            }
        }
    }

    fixed_count > 0 && fs::write(file_path, &result).is_ok()
}

fn extract_filename_str(path: &str) -> &str {
    if let Some(pos) = path.rfind(std::path::MAIN_SEPARATOR) {
        &path[pos + 1..]
    } else if let Some(pos) = path.rfind('/') {
        &path[pos + 1..]
    } else {
        path
    }
}

/// Build a fixed comment by replacing the text portion while preserving structure
fn build_fixed_comment(old_comment: &str, new_text: &str) -> Option<String> {
    let bytes = old_comment.as_bytes();

    // Detect comment type
    if bytes.len() >= 2 && bytes[0] == b'/' && bytes[1] == b'*' {
        // Block comment
        // Find the [ and the ] (or end)
        let bracket_open = old_comment.find('[')?;
        // Find the end: ]*/ for complete, or just */ for incomplete
        let after_bracket = &old_comment[bracket_open + 1..];

        // Check if there's a ] before */
        if let Some(bracket_close_rel) = find_last_bracket_before_end(after_bracket) {
            let bracket_close = bracket_open + 1 + bracket_close_rel;
            // Preserve whitespace after [ and before ]
            let ws_after_open = extract_leading_ws(&old_comment[bracket_open + 1..bracket_close]);
            let ws_before_close =
                extract_trailing_ws(&old_comment[bracket_open + 1..bracket_close]);
            let suffix = &old_comment[bracket_close..];
            Some(format!(
                "{}[{}{}{}{}",
                &old_comment[..bracket_open],
                ws_after_open,
                new_text,
                ws_before_close,
                suffix
            ))
        } else {
            // Incomplete comment - add closing bracket
            // Find */
            let end_pos = old_comment.rfind("*/")?;
            let ws_after_open = extract_leading_ws(&old_comment[bracket_open + 1..end_pos]);
            Some(format!(
                "{}[{}{} ]{}",
                &old_comment[..bracket_open],
                ws_after_open,
                new_text,
                &old_comment[end_pos..],
            ))
        }
    } else if bytes.len() >= 2 && bytes[0] == b'/' && bytes[1] == b'/' {
        // Line comment
        let bracket_open = old_comment.find('[')?;
        let after_bracket = &old_comment[bracket_open + 1..];
        if let Some(bracket_close_rel) = after_bracket.rfind(']') {
            let bracket_close = bracket_open + 1 + bracket_close_rel;
            let ws_after_open = extract_leading_ws(&old_comment[bracket_open + 1..bracket_close]);
            let ws_before_close =
                extract_trailing_ws(&old_comment[bracket_open + 1..bracket_close]);
            Some(format!(
                "{}[{}{}{}]",
                &old_comment[..bracket_open],
                ws_after_open,
                new_text,
                ws_before_close
            ))
        } else {
            Some(format!("{}[ {} ]", &old_comment[..bracket_open], new_text))
        }
    } else {
        None
    }
}

fn find_last_bracket_before_end(s: &str) -> Option<usize> {
    // Find the last ] that is followed (eventually) by */
    let bytes = s.as_bytes();
    let len = bytes.len();
    // Find */ position
    let mut end_pos = None;
    for i in (0..len.saturating_sub(1)).rev() {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            end_pos = Some(i);
            break;
        }
    }

    let end_pos = end_pos?;

    // Find last ] before end_pos
    (0..end_pos).rev().find(|&i| bytes[i] == b']')
}

fn extract_leading_ws(s: &str) -> &str {
    let len = s.len();
    let mut p = 0;
    while p < len {
        let b = s.as_bytes()[p];
        if b == b' ' || b == b'\t' {
            p += 1;
        } else {
            break;
        }
    }
    &s[..p]
}

fn extract_trailing_ws(s: &str) -> &str {
    let len = s.len();
    let mut p = len;
    while p > 0 {
        let b = s.as_bytes()[p - 1];
        if b == b' ' || b == b'\t' {
            p -= 1;
        } else {
            break;
        }
    }
    &s[p..]
}

impl Check for SrsConsistency {
    fn name(&self) -> &str {
        "srs_consistency"
    }

    fn description(&self) -> &str {
        "Validates SRS requirement consistency between markdown and C code"
    }

    fn file_types(&self) -> u32 {
        FILE_TYPE_MD | FILE_TYPE_C | FILE_TYPE_CS
    }

    fn requires_devdoc(&self) -> bool {
        false
    }

    fn init(&mut self, _config: &ValidatorConfig) {
        self.md_requirements.clear();
        self.c_tags_collected.clear();
        self.placement_violations.clear();
        self.total_md_requirements = 0;
        self.c_files_scanned = 0;
    }

    fn check_file(&mut self, file: &FileInfo, _config: &ValidatorConfig) {
        // Collect markdown requirements from devdoc
        if file.type_flags & FILE_TYPE_MD != 0 && file.type_flags & FILE_FLAG_IN_DEVDOC != 0 {
            let content = match std::str::from_utf8(&file.content) {
                Ok(s) => s,
                Err(_) => return,
            };

            let md_tags = extract_markdown_srs_tags(content, &file.relative_path);
            for (tag, req) in md_tags {
                if let std::collections::hash_map::Entry::Vacant(e) =
                    self.md_requirements.entry(tag)
                {
                    e.insert(req);
                    self.total_md_requirements += 1;
                }
            }
            return;
        }

        // Collect C/C# file tags
        if file.type_flags & (FILE_TYPE_C | FILE_TYPE_CS) == 0 {
            return;
        }

        self.c_files_scanned += 1;

        let content = match std::str::from_utf8(&file.content) {
            Ok(s) => s,
            Err(_) => return,
        };

        let c_tags = extract_c_srs_tags(content);
        let is_test = is_test_file(&file.relative_path);

        for ctag in c_tags {
            // Tag placement check
            if is_test && ctag.prefix == "Codes" {
                self.placement_violations.push(PlacementViolation {
                    file_path: file.relative_path.clone(),
                    full_tag: format!("{}_{}", ctag.prefix, ctag.tag),
                    violation: "Codes_SRS_ tag found in test file (should use Tests_SRS_)"
                        .to_string(),
                });
            } else if !is_test && ctag.prefix == "Tests" {
                self.placement_violations.push(PlacementViolation {
                    file_path: file.relative_path.clone(),
                    full_tag: format!("{}_{}", ctag.prefix, ctag.tag),
                    violation: "Tests_SRS_ tag found in production file (should use Codes_SRS_)"
                        .to_string(),
                });
            }

            self.c_tags_collected.push(CollectedCTag {
                tag: ctag.tag,
                prefix: ctag.prefix,
                text: ctag.text,
                original_match: ctag.original_match,
                match_index: ctag.match_index,
                has_duplication: ctag.has_duplication,
                is_incomplete: ctag.is_incomplete,
                c_file_path: file.path.clone(),
                c_file_relative: file.relative_path.clone(),
            });
        }
    }

    fn finalize(&mut self, config: &ValidatorConfig) -> i32 {
        // Now that all files have been collected, compare C tags against markdown
        let mut inconsistencies: Vec<InconsistencyRecord> = Vec::new();

        for ctag in &self.c_tags_collected {
            if let Some(md_req) = self.md_requirements.get(&ctag.tag) {
                // PS1 uses -ne which is case-insensitive in PowerShell
                let texts_match = ctag.text.eq_ignore_ascii_case(&md_req.clean_text);
                if !texts_match || ctag.has_duplication || ctag.is_incomplete {
                    inconsistencies.push(InconsistencyRecord {
                        tag: ctag.tag.clone(),
                        c_file: ctag.c_file_path.clone(),
                        c_text: ctag.text.clone(),
                        md_text: md_req.clean_text.clone(),
                        original_match: ctag.original_match.clone(),
                        match_index: ctag.match_index,
                    });
                }
            }
        }

        println!();
        println!(
            "  SRS requirements in markdown: {}",
            self.total_md_requirements
        );
        println!("  C source files scanned: {}", self.c_files_scanned);
        println!("  Inconsistencies found: {}", inconsistencies.len());
        println!(
            "  Tag placement violations: {}",
            self.placement_violations.len()
        );

        if !inconsistencies.is_empty() {
            if config.fix_mode {
                // Group by file
                let mut by_file: HashMap<String, Vec<&InconsistencyRecord>> = HashMap::new();
                for inc in &inconsistencies {
                    by_file.entry(inc.c_file.clone()).or_default().push(inc);
                }

                let mut fixed_count = 0;
                for (file_path, incs) in &by_file {
                    if fix_c_file_records(file_path, incs) {
                        fixed_count += incs.len();
                    }
                }
                println!("  Fixed {} inconsistencies", fixed_count);
            } else {
                for inc in &inconsistencies {
                    println!("  [ERROR] {}", inc.tag);
                    println!("          C file: {}", inc.c_file);
                    println!("          C text:  '{}'", inc.c_text);
                    println!("          MD text: '{}'", inc.md_text);
                }
            }
        }

        if !self.placement_violations.is_empty() {
            println!();
            println!("  Tag placement violations:");
            for v in &self.placement_violations {
                println!(
                    "    [ERROR] {}: {} - {}",
                    v.file_path, v.full_tag, v.violation
                );
            }
        }

        let unfixed = if config.fix_mode {
            0
        } else {
            inconsistencies.len()
        };
        (unfixed + self.placement_violations.len()) as i32
    }
}
