// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

use repo_validator_rs::config::ValidatorConfig;
use repo_validator_rs::finding::{Output, Severity};
use repo_validator_rs::report::Report;
use repo_validator_rs::{checks, file_walker};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::process;

/// Prints the checks' outputs and remembers which checks reported errors.
struct Printer {
    failed_checks: HashSet<&'static str>,
}

impl Printer {
    fn print(&mut self, output: Output) {
        match output {
            Output::Finding { finding, text } => {
                if finding.severity == Severity::Error {
                    self.failed_checks.insert(finding.check);
                }
                println!("{}", text);
            }
            Output::Note(note) => println!("{}", note),
        }
    }
}

/// Runs `checks` without printing their outputs, and returns the counts of their findings.
fn run_report(config: &ValidatorConfig, checks: &mut [Box<dyn checks::Check>]) -> Report {
    let mut findings = Vec::new();
    file_walker::run_checks(config, checks, &mut |output| {
        if let Output::Finding { finding, .. } = output {
            findings.push(finding);
        }
    });

    let names: Vec<&'static str> = checks.iter().map(|check| check.name()).collect();
    Report::new(&names, &findings)
}

/// Prints the checks that `--disable-check` turns off and the folders that
/// `--check-exclude-folders` excludes for each check, when there are any.
fn print_check_settings(config: &ValidatorConfig, disabled_check_names: &[String]) {
    if !disabled_check_names.is_empty() {
        println!("Disabled checks: {}", disabled_check_names.join(", "));
    }
    for (check, folders) in &config.check_exclude_folders {
        println!("Excluded folders for {}: {}", check, folders.join(", "));
    }
}

fn print_usage(program_name: &str, checks: &[Box<dyn checks::Check>]) {
    println!("Usage: {} --repo-root <path> [options]\n", program_name);
    println!("Options:");
    println!("  --repo-root <path>        Repository root directory (required)");
    println!("  --exclude-folders <list>   Comma-separated list of folders to exclude");
    println!("  --fix                      Automatically fix validation errors");
    println!("  --report                   Print each check's number of errors, warnings and files with findings");
    println!("                             (not the findings) and exit 0 even if checks fail; not with --fix");
    println!("  --check <name>             Run only the specified check (can be repeated)");
    println!("  --disable-check <name>     Do not run the specified check (can be repeated)");
    println!("  --check-exclude-folders <check>=<list>");
    println!("                             Comma-separated list of folders or files that the check skips");
    println!("                             (can be repeated)");
    println!("  --submodule-sha <sha>      Override c-build-tools submodule SHA (for testing)");
    println!("  --list-checks              List all available checks");
    println!("  --help                     Show this help message");
    println!("\nAvailable checks:");
    for check in checks {
        println!("  {:<25} {}", check.name(), check.description());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let program_name = &args[0];

    let all_checks = checks::all_checks();

    let mut repo_root: Option<String> = None;
    let mut exclude_str = String::new();
    let mut fix_mode = false;
    let mut report_mode = false;
    let mut enabled_check_names: Vec<String> = Vec::new();
    let mut disabled_check_names: Vec<String> = Vec::new();
    let mut check_exclude_args: Vec<String> = Vec::new();
    let mut list_checks = false;
    let mut submodule_sha: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--repo-root" | "-RepoRoot" => {
                if i + 1 < args.len() {
                    i += 1;
                    repo_root = Some(args[i].clone());
                }
            }
            "--exclude-folders" | "-ExcludeFolders" => {
                if i + 1 < args.len() {
                    i += 1;
                    exclude_str = args[i].clone();
                }
            }
            "--fix" | "-Fix" => {
                fix_mode = true;
            }
            "--report" => {
                report_mode = true;
            }
            "--check" => {
                if i + 1 < args.len() {
                    i += 1;
                    enabled_check_names.push(args[i].clone());
                }
            }
            "--disable-check" => {
                if i + 1 < args.len() {
                    i += 1;
                    disabled_check_names.push(args[i].clone());
                }
            }
            "--check-exclude-folders" => {
                if i + 1 < args.len() {
                    i += 1;
                    check_exclude_args.push(args[i].clone());
                }
            }
            "--submodule-sha" | "-SubmoduleSha" => {
                if i + 1 < args.len() {
                    i += 1;
                    let val = args[i].trim().to_string();
                    if !val.is_empty() {
                        submodule_sha = Some(val);
                    }
                }
            }
            "--list-checks" => {
                list_checks = true;
            }
            "--help" | "-h" => {
                print_usage(program_name, &all_checks);
                process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }

    if list_checks {
        println!("Available checks:");
        for check in &all_checks {
            println!("  {:<25} {}", check.name(), check.description());
        }
        process::exit(0);
    }

    if report_mode && fix_mode {
        eprintln!("Error: --report cannot be used with --fix");
        process::exit(1);
    }

    // A misspelled check name would otherwise turn nothing off
    let known_checks: Vec<&'static str> = all_checks.iter().map(|check| check.name()).collect();
    for name in &disabled_check_names {
        if !known_checks.contains(&name.as_str()) {
            eprintln!("Error: unknown check '{}' in --disable-check", name);
            process::exit(1);
        }
    }
    let mut check_exclude_folders: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for arg in &check_exclude_args {
        let Some((check, folders)) = arg.split_once('=') else {
            eprintln!(
                "Error: --check-exclude-folders {} is not <check>=<folders>",
                arg
            );
            process::exit(1);
        };
        let check = check.trim();
        if !known_checks.contains(&check) {
            eprintln!(
                "Error: unknown check '{}' in --check-exclude-folders",
                check
            );
            process::exit(1);
        }
        check_exclude_folders
            .entry(check.to_string())
            .or_default()
            .extend(
                folders
                    .split(',')
                    .map(str::trim)
                    .filter(|folder| !folder.is_empty())
                    .map(str::to_string),
            );
    }

    let repo_root = match repo_root {
        Some(r) => r,
        None => {
            eprintln!("Error: --repo-root is required\n");
            print_usage(program_name, &all_checks);
            process::exit(1);
        }
    };

    // Normalize repo_root: strip trailing separator
    let repo_root = repo_root.trim_end_matches(['/', '\\']).to_string();

    if !Path::new(&repo_root).is_dir() {
        eprintln!("Error: --repo-root {} is not a directory", repo_root);
        process::exit(1);
    }

    // Parse exclude folders - always include deps and cmake as defaults
    let mut exclude_folders: Vec<String> = vec!["deps".to_string(), "cmake".to_string()];

    if !exclude_str.is_empty() {
        for tok in exclude_str.split(',') {
            let trimmed = tok.trim();
            if !trimmed.is_empty() && trimmed != "deps" && trimmed != "cmake" {
                exclude_folders.push(trimmed.to_string());
            }
        }
    }

    let config = ValidatorConfig {
        repo_root,
        exclude_folders,
        check_exclude_folders,
        fix_mode,
        submodule_sha,
    };

    // Select active checks
    let mut active_checks: Vec<Box<dyn checks::Check>> = Vec::new();
    for check in all_checks {
        if (enabled_check_names.is_empty()
            || enabled_check_names.iter().any(|name| name == check.name()))
            && !disabled_check_names.iter().any(|name| name == check.name())
        {
            active_checks.push(check);
        }
    }

    if active_checks.is_empty() {
        eprintln!("Error: no matching checks found");
        process::exit(1);
    }

    if report_mode {
        let report = run_report(&config, &mut active_checks);
        println!("========================================");
        println!("Repository Validator Report");
        println!("========================================");
        println!("Repository Root: {}", config.repo_root);
        println!("Excluded folders: {}", config.exclude_folders.join(", "));
        print_check_settings(&config, &disabled_check_names);
        println!();
        print!("{}", report);
        process::exit(0);
    }

    // Print header
    println!("========================================");
    println!("Repository Validator");
    println!("========================================");
    println!("Repository Root: {}", config.repo_root);
    println!("Fix Mode: {}", if config.fix_mode { "ON" } else { "OFF" });
    print!("Excluded folders: ");
    for (idx, folder) in config.exclude_folders.iter().enumerate() {
        if idx > 0 {
            print!(", ");
        }
        print!("{}", folder);
    }
    println!();
    print_check_settings(&config, &disabled_check_names);
    print!("Active checks: ");
    for (idx, check) in active_checks.iter().enumerate() {
        if idx > 0 {
            print!(", ");
        }
        print!("{}", check.name());
    }
    println!("\n");

    let mut printer = Printer {
        failed_checks: HashSet::new(),
    };

    // Initialize checks
    for check in active_checks.iter_mut() {
        for output in check.init(&config) {
            printer.print(output);
        }
    }

    // Walk repository and run checks
    println!("Scanning repository...");
    file_walker::walk_repository(&config, &mut active_checks, &mut |output| {
        printer.print(output)
    });

    // Finalize checks
    let mut any_failed = false;
    println!();
    println!("========================================");
    println!("Validation Summary");
    println!("========================================");

    for check in active_checks.iter_mut() {
        for output in check.finalize(&config) {
            printer.print(output);
        }
        let failed = printer.failed_checks.contains(check.name());
        let status = if failed { "FAILED" } else { "PASSED" };
        println!("  {:<25} [{}]", check.name(), status);
        any_failed |= failed;
    }

    println!();
    if any_failed {
        println!("[VALIDATION FAILED]");
        process::exit(1);
    } else {
        println!("[VALIDATION PASSED]");
        process::exit(0);
    }
}
