# Copyright (c) Microsoft. All rights reserved.
# Licensed under the MIT license. See LICENSE file in the project root for full license information.

#
# Markdown Table Alignment Tests
#
# Tests the repo_validator md_table_alignment check: it reports tables whose columns don't line up in
# plain text, passes aligned ones, and aligns them with --fix.
#

# Test 1: Verify the tool reports the misaligned tables
add_custom_target(test_validate_md_table_alignment_detection
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_SOURCE_DIR}/misaligned" --check md_table_alignment
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing table alignment detection on misaligned tables"
    DEPENDS repo_validator_rs
)

# Test 2: Verify the tool passes aligned tables
add_custom_target(test_validate_md_table_alignment_clean
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_SOURCE_DIR}/aligned" --check md_table_alignment
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing table alignment validation on aligned tables"
    DEPENDS repo_validator_rs
)

# Test 2b: Verify the tool reports rows with more cells than the header, which --fix can't align
add_custom_target(test_validate_md_table_alignment_extra_cells_detection
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_SOURCE_DIR}/extra_cells" --check md_table_alignment
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing detection of table rows with more cells than the header"
    DEPENDS repo_validator_rs
)

# Test 3: Verify --fix aligns the tables (on a copy of the misaligned files)
add_custom_target(test_validate_md_table_alignment_fix
    COMMAND ${CMAKE_COMMAND} -E remove_directory "${CMAKE_CURRENT_BINARY_DIR}/temp_fix_test"
    COMMAND ${CMAKE_COMMAND} -E make_directory "${CMAKE_CURRENT_BINARY_DIR}/temp_fix_test"
    COMMAND ${CMAKE_COMMAND} -E copy_directory
        "${CMAKE_CURRENT_SOURCE_DIR}/misaligned"
        "${CMAKE_CURRENT_BINARY_DIR}/temp_fix_test"
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_BINARY_DIR}/temp_fix_test" --check md_table_alignment --fix
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_BINARY_DIR}/temp_fix_test" --check md_table_alignment
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing table alignment fix functionality"
    DEPENDS repo_validator_rs
)

# Test 4: Verify --report counts the misaligned tables without failing
add_custom_target(test_validate_md_table_alignment_report
    COMMAND ${POWERSHELL_EXECUTABLE} -Command "$report = & '${REPO_VALIDATOR_RS_EXE}' --repo-root '${CMAKE_CURRENT_SOURCE_DIR}/misaligned' --check md_table_alignment --report; if ($LASTEXITCODE -ne 0) { Write-Error 'repo_validator_rs --report failed'; exit 1 }; if (-not ($report -match 'md_table_alignment +3 +0 +2')) { Write-Error 'repo_validator_rs --report did not count 3 errors in 2 files'; exit 1 }"
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing table alignment counting with --report"
    DEPENDS repo_validator_rs
    VERBATIM
)

# Master target for all table alignment tests
add_custom_target(test_validate_md_table_alignment
    COMMENT "Running all table alignment validation tests"
)
add_dependencies(test_validate_md_table_alignment
    test_validate_md_table_alignment_clean
    test_validate_md_table_alignment_fix
    test_validate_md_table_alignment_report
)

# Master target for all expected-failure tests
add_custom_target(test_validate_md_table_alignment_failures
    COMMENT "Running all md_table_alignment failure detection tests"
)
add_dependencies(test_validate_md_table_alignment_failures
    test_validate_md_table_alignment_detection
    test_validate_md_table_alignment_extra_cells_detection
)
