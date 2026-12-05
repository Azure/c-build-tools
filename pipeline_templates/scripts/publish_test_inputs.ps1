# Copyright (c) Microsoft. All rights reserved.
# Licensed under the MIT license. See LICENSE file in the project root for full license information.

<#
.SYNOPSIS
    Prepares $BinariesDirectory to be published as the input of a test job on another agent.

.DESCRIPTION
    Writes test_inputs_origin.json, which records where the sources and the binaries were on this agent, and an
    .artifactignore that leaves the CMake intermediates and project files out of the artifact. Used by
    publish_test_inputs.yml; download_test_inputs.ps1 consumes the origin file on the test agent.

.PARAMETER BinariesDirectory
    The folder that is published ($(Build.BinariesDirectory)).

.PARAMETER SourcesDirectory
    The sources folder of this agent ($(Build.SourcesDirectory)).
#>
param(
    [Parameter(Mandatory = $true)][string]$BinariesDirectory,
    [Parameter(Mandatory = $true)][string]$SourcesDirectory
)

$ErrorActionPreference = 'Stop'

[ordered]@{
    sources_directory = $SourcesDirectory
    binaries_directory = $BinariesDirectory
} | ConvertTo-Json | Set-Content -Path (Join-Path $BinariesDirectory 'test_inputs_origin.json')

@(
    '**/*.dir/'
    '**/CMakeFiles/'
    '**/*.obj'
    '**/*.lib'
    '**/*.exp'
    '**/*.res'
    '**/*.pch'
    '**/*.ilk'
    '**/*.iobj'
    '**/*.ipdb'
    '**/*.idb'
    '**/*.tlog/'
    '**/*.sln'
    '**/*.slnx'
    '**/*.vcxproj'
    '**/*.vcxproj.filters'
    '**/*.vcxproj.user'
) | Set-Content -Path (Join-Path $BinariesDirectory '.artifactignore')
