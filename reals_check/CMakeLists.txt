#Copyright (c) Microsoft. All rights reserved.
#Licensed under the MIT license. See LICENSE file in the project root for full license information.

add_custom_target(reals_check SOURCES reals_check.ps1)

# The reals check tests exercise c-build-tools itself, so only its own build runs them.
if(${run_unittests} AND ${run_reals_check} AND c_build_tools_IS_TOP_LEVEL)
    add_subdirectory(test)
endif()
