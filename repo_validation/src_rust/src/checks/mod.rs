// Copyright (c) Microsoft. All rights reserved.
// Licensed under the MIT license. See LICENSE file in the project root for full license information.

//! The validation checks and the [`Check`] trait they implement.

mod aaa_comments;
mod c_build_tools_ref;
mod enable_mocks;
mod file_endings;
mod md_table_alignment;
mod no_backticks_in_srs;
mod no_tabs;
mod no_vld_include;
mod requirements_naming;
mod srs_consistency;
mod srs_format;
mod srs_self_contained;
mod srs_uniqueness;
mod test_spec_tags;

use crate::config::{FileInfo, ValidatorConfig};
use crate::finding::Output;

/// A repository validation check.
///
/// The driver calls [`Check::init`] once, then [`Check::check_file`] for every file that
/// matches [`Check::file_types`] (and lies directly in a `devdoc` directory when
/// [`Check::requires_devdoc`] is true), then [`Check::finalize`] once. Each call returns the
/// check's [`Output`]s in the order they are printed; the check passes when none of its outputs
/// is a finding with [`Severity::Error`](crate::finding::Severity::Error). Checks do not print.
pub trait Check {
    /// The check's name, used by `--check` to select it and in its findings.
    fn name(&self) -> &'static str;
    /// A one-line description, shown by `--list-checks` and `--help`.
    fn description(&self) -> &str;
    /// The `FILE_TYPE_*` bits (see [`crate::config`]) of the files this check reads.
    fn file_types(&self) -> u32;
    /// Whether the check reads only files that lie directly in a `devdoc` directory.
    fn requires_devdoc(&self) -> bool;
    /// Resets the check's state before a run. A check that does not read files through the
    /// driver does its work here.
    fn init(&mut self, config: &ValidatorConfig) -> Vec<Output>;
    /// Checks one file (or collects data from it for [`Check::finalize`]).
    fn check_file(&mut self, file: &FileInfo, config: &ValidatorConfig) -> Vec<Output>;
    /// Finishes the run.
    fn finalize(&mut self, config: &ValidatorConfig) -> Vec<Output>;
}

/// Returns every check, in the order the validator runs them.
pub fn all_checks() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(no_tabs::NoTabs::new()),
        Box::new(file_endings::FileEndings::new()),
        Box::new(md_table_alignment::MdTableAlignment::new()),
        Box::new(requirements_naming::RequirementsNaming::new()),
        Box::new(srs_uniqueness::SrsUniqueness::new()),
        Box::new(enable_mocks::EnableMocks::new()),
        Box::new(no_vld_include::NoVldInclude::new()),
        Box::new(no_backticks_in_srs::NoBackticksInSrs::new()),
        Box::new(test_spec_tags::TestSpecTags::new()),
        Box::new(aaa_comments::AaaComments::new()),
        Box::new(srs_consistency::SrsConsistency::new()),
        Box::new(srs_format::SrsFormat::new()),
        Box::new(srs_self_contained::SrsSelfContained::new()),
        Box::new(c_build_tools_ref::CBuildToolsRef::new()),
    ]
}
