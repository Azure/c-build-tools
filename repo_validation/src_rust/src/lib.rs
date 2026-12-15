// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! Repository validation for Azure C repositories.
//!
//! This library holds the validation checks and the parsing they share. The `repo_validator_rs`
//! binary is its command line front end; other tools (for example a Rust `xtask`) can use the
//! same code through a Cargo path dependency on this crate.
//!
//! The crate depends only on the standard library, so it builds with any cargo and needs no
//! registry access.

#![warn(missing_docs)]

pub mod checks;
pub mod config;
pub mod display_width;
pub mod file_walker;
pub mod finding;
pub mod md;
pub mod report;
pub mod srs;
pub mod text;
