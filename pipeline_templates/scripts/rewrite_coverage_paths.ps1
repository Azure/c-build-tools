# Copyright (c) Microsoft. All rights reserved.
# Licensed under the MIT license. See LICENSE file in the project root for full license information.

<#
.SYNOPSIS
    Points the source paths of code coverage results to this agent's sources.

.DESCRIPTION
    When the tests run from test inputs built on another agent (download_test_inputs.ps1), the PDBs name the
    source files where the build agent had them. Rewrites $From to $To in every .xml file under $ResultsDirectory.
    Used by run_tests_steps.yml before the code coverage results are published.

.PARAMETER ResultsDirectory
    The folder holding the code coverage results.

.PARAMETER From
    The build agent's sources folder.

.PARAMETER To
    This agent's sources folder.
#>
param(
    [Parameter(Mandatory = $true)][string]$ResultsDirectory,
    [Parameter(Mandatory = $true)][string]$From,
    [Parameter(Mandatory = $true)][string]$To
)

$ErrorActionPreference = 'Stop'

$files = @(Get-ChildItem -Path $ResultsDirectory -Recurse -File -Filter '*.xml' -ErrorAction SilentlyContinue)
foreach ($file in $files) {
    $content = [System.IO.File]::ReadAllText($file.FullName)
    foreach ($pair in @(@($From, $To), @($From.Replace('\', '/'), $To.Replace('\', '/')))) {
        $content = $content -ireplace [regex]::Escape($pair[0]), $pair[1].Replace('$', '$$')
    }
    [System.IO.File]::WriteAllText($file.FullName, $content)
}
Write-Host "Rewrote $($files.Count) code coverage files"
