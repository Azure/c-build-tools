# Copyright (c) Microsoft. All rights reserved.
# Licensed under the MIT license. See LICENSE file in the project root for full license information.

#
# Repository Validation Testing Framework
#
# This CMake file defines test targets for validating the repository validation checks.
# All checks are implemented in the Rust repo_validator_rs tool.
#

# Some tests check the files the tool fixed or the tool's output with PowerShell
set(POWERSHELL_EXECUTABLE "powershell.exe")

# Add test targets for each validation check
add_subdirectory(validate_no_tabs)
add_subdirectory(validate_file_endings)
add_subdirectory(validate_srs_consistency)
add_subdirectory(validate_srs_uniqueness)
add_subdirectory(validate_requirements_naming)
add_subdirectory(validate_no_vld_include)
add_subdirectory(validate_enable_mocks_pattern)
add_subdirectory(validate_test_spec_tags)
add_subdirectory(validate_aaa_comments)
add_subdirectory(validate_no_backticks_in_srs)
add_subdirectory(validate_c_build_tools_ref)
add_subdirectory(validate_srs_format)
add_subdirectory(validate_md_table_alignment)
add_subdirectory(validate_srs_self_contained)

# Building the solution (as the gate does) also builds the targets that other targets depend on, such as the
# detection targets, which fail on purpose. These targets run only through CTest.
get_property(VALIDATION_TEST_DIRS DIRECTORY PROPERTY SUBDIRECTORIES)
foreach(VALIDATION_TEST_DIR ${VALIDATION_TEST_DIRS})
    get_property(VALIDATION_TEST_TARGETS DIRECTORY ${VALIDATION_TEST_DIR} PROPERTY BUILDSYSTEM_TARGETS)
    set_target_properties(${VALIDATION_TEST_TARGETS} PROPERTIES EXCLUDE_FROM_DEFAULT_BUILD TRUE)
endforeach()

if(run_unittests)
    enable_testing()

    # List of all validation checks — each has a test_validate_<CHECK> master target
    # for passing tests and a test_validate_<CHECK>_failures master target for
    # expected-failure detection tests.
    set(VALIDATION_CHECKS
        no_tabs
        file_endings
        srs_consistency
        srs_uniqueness
        requirements_naming
        no_vld_include
        enable_mocks
        test_spec_tags
        aaa_comments
        no_backticks_in_srs
        c_build_tools_ref
        srs_format
        md_table_alignment
        srs_self_contained
    )

    # Register passing and failing tests for each check
    foreach(CHECK ${VALIDATION_CHECKS})
        # Passing tests (clean + fix)
        add_test(NAME validate_${CHECK}_test
            COMMAND ${CMAKE_COMMAND} --build ${CMAKE_BINARY_DIR} --target test_validate_${CHECK}
        )

        # Failure detection tests (expected to fail with exit code 1)
        add_test(NAME validate_${CHECK}_failures_test
            COMMAND ${CMAKE_COMMAND} --build ${CMAKE_BINARY_DIR} --target test_validate_${CHECK}_failures
        )
        # The aaa_comments failure detection targets run through expect_validation_failure.cmake, which
        # succeeds when the tool rejects the fixture
        if(NOT CHECK STREQUAL "aaa_comments")
            set_tests_properties(validate_${CHECK}_failures_test PROPERTIES WILL_FAIL TRUE)
        endif()
    endforeach()
endif()