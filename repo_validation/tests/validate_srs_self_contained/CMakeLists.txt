# Copyright (c) Microsoft. All rights reserved.
# Licensed under the MIT license. See LICENSE file in the project root for full license information.

#
# SRS Self-Contained Validation Tests
#
# Tests the repo_validator srs_self_contained check: it reports requirements whose text cites other
# SRS IDs, and passes requirements that state their behavior in full. The check has no --fix.
#

# Test 1: Verify the tool reports the requirements that cite SRS IDs
add_custom_target(test_validate_srs_self_contained_detection
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_SOURCE_DIR}/cites_ids" --check srs_self_contained
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing srs_self_contained detection of cited SRS IDs"
    DEPENDS repo_validator_rs
)

# Test 2: Verify the tool passes requirements that cite no SRS IDs
add_custom_target(test_validate_srs_self_contained_clean
    COMMAND "${REPO_VALIDATOR_RS_EXE}" --repo-root "${CMAKE_CURRENT_SOURCE_DIR}/self_contained" --check srs_self_contained
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing srs_self_contained validation on self-contained requirements (should pass)"
    DEPENDS repo_validator_rs
)

# Test 3: Verify --report counts one error per requirement that cites IDs
add_custom_target(test_validate_srs_self_contained_report
    COMMAND ${POWERSHELL_EXECUTABLE} -Command "$report = & '${REPO_VALIDATOR_RS_EXE}' --repo-root '${CMAKE_CURRENT_SOURCE_DIR}/cites_ids' --check srs_self_contained --report; if ($LASTEXITCODE -ne 0) { Write-Error 'repo_validator_rs --report failed'; exit 1 }; if (-not ($report -match 'srs_self_contained +3 +0 +1')) { Write-Error 'repo_validator_rs --report did not count 3 errors in 1 file'; exit 1 }"
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    COMMENT "Testing srs_self_contained counting with --report"
    DEPENDS repo_validator_rs
    VERBATIM
)

# Master target for all srs_self_contained passing tests
add_custom_target(test_validate_srs_self_contained
    COMMENT "Running all srs_self_contained validation tests"
)
add_dependencies(test_validate_srs_self_contained
    test_validate_srs_self_contained_clean
    test_validate_srs_self_contained_report
)

# Master target for all expected-failure tests
add_custom_target(test_validate_srs_self_contained_failures
    COMMENT "Running all srs_self_contained failure detection tests"
)
add_dependencies(test_validate_srs_self_contained_failures
    test_validate_srs_self_contained_detection
)
