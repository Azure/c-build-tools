# Copyright (c) Microsoft. All rights reserved.
# Licensed under the MIT license. See LICENSE file in the project root for full license information.

<#
.SYNOPSIS
    Points the CMake and CTest files of downloaded test inputs to this agent's folders.

.DESCRIPTION
    The test inputs published by publish_test_inputs.ps1 carry the build agent's source and binaries folders in
    their CMake and CTest files. They differ from this agent's when the agents' work folders differ (e.g. _work\1
    vs _work\3 on reused agents). Every .cmake file and DartConfiguration.tcl under $BinariesDirectory is
    rewritten, then checked for leftovers: a path of the build agent left in them would run tests from another
    folder of this agent. Sets TEST_INPUTS_ORIGIN_SOURCES_DIRECTORY for rewrite_coverage_paths.ps1 when the
    source folders differ. Used by download_test_inputs.yml.

.PARAMETER BinariesDirectory
    The folder the test inputs were downloaded into ($(Build.BinariesDirectory)).

.PARAMETER SourcesDirectory
    The sources folder of this agent ($(Build.SourcesDirectory)).
#>
param(
    [Parameter(Mandatory = $true)][string]$BinariesDirectory,
    [Parameter(Mandatory = $true)][string]$SourcesDirectory
)

$ErrorActionPreference = 'Stop'

$origin = Get-Content -Raw -Path (Join-Path $BinariesDirectory 'test_inputs_origin.json') | ConvertFrom-Json
$moves = @(@(
    @{ From = $origin.binaries_directory; To = $BinariesDirectory }
    @{ From = $origin.sources_directory; To = $SourcesDirectory }
) | Where-Object { $_.From -ne $_.To })
if ($moves.Count -eq 0) {
    Write-Host "The build agent used the same folders, nothing to rewrite"
    exit 0
}

if ($origin.sources_directory -ne $SourcesDirectory) {
    Write-Host "##vso[task.setvariable variable=TEST_INPUTS_ORIGIN_SOURCES_DIRECTORY]$($origin.sources_directory)"
}

# CMake writes forward slashes; native and escaped backslashes are covered as well.
$replacements = foreach ($move in $moves) {
    Write-Host "Rewriting '$($move.From)' to '$($move.To)'"
    @{ From = $move.From.Replace('\', '\\'); To = $move.To.Replace('\', '\\') }
    @{ From = $move.From; To = $move.To }
    @{ From = $move.From.Replace('\', '/'); To = $move.To.Replace('\', '/') }
}

# CTestTestfile.cmake files can include other generated .cmake files (e.g. discovered test lists, named with
# variables), so every .cmake file of the downloaded tree is rewritten.
$rewritten = @(Get-ChildItem -Path $BinariesDirectory -Recurse -File -Include '*.cmake', 'DartConfiguration.tcl' | ForEach-Object { $_.FullName })
foreach ($path in $rewritten) {
    $content = [System.IO.File]::ReadAllText($path)
    foreach ($replacement in $replacements) {
        $content = $content -ireplace [regex]::Escape($replacement.From), $replacement.To.Replace('$', '$$')
    }
    [System.IO.File]::WriteAllText($path, $content, [System.Text.UTF8Encoding]::new($false))
}
Write-Host "Rewrote $($rewritten.Count) CMake and CTest files"

$leftovers = foreach ($path in $rewritten) {
    $content = [System.IO.File]::ReadAllText($path)
    if ([string]::IsNullOrEmpty($content)) { continue }
    foreach ($move in $moves) {
        foreach ($from in @($move.From, $move.From.Replace('\', '/'), $move.From.Replace('\', '\\'))) {
            if ($content.IndexOf($from, [StringComparison]::OrdinalIgnoreCase) -ge 0) { "$path still references $from" }
        }
    }
}
if ($leftovers) {
    $leftovers | ForEach-Object { Write-Host "##vso[task.logissue type=error]$_" }
    exit 1
}
