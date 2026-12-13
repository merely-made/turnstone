# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0

# Run after cargo build --bin turnstone --features authoring. Each child
# receives disposable inputs and an unreachable personal custody endpoint.
param(
    [string]$Binary = (Join-Path $env:CARGO_TARGET_DIR 'debug/turnstone.exe'),
    [string]$OutputRoot = (Join-Path $PSScriptRoot '../../../testing/turnstone')
)
$ErrorActionPreference = 'Stop'
$binaryPath = (Resolve-Path -LiteralPath $Binary).Path
$runId = [guid]::NewGuid().ToString('N')
foreach ($ext in 'djot','md') {
    $case = if ($ext -eq 'djot') { 'knot_authoring' } else { 'knot_authoring_markdown' }
    $run = (New-Item -ItemType Directory -Path (Join-Path $OutputRoot "checkpoints-$runId/$case") -Force).FullName
    $root = Join-Path $run 'files'
    $capture = Join-Path $run 'capture'
    $profile = Join-Path $run 'profile'
    New-Item -ItemType Directory -Path $root,$capture,$profile | Out-Null
    $fixtures = Join-Path $PSScriptRoot 'fixtures/knot_authoring'
    Copy-Item -Path "$fixtures/*" -Destination $root
    $start = [Diagnostics.ProcessStartInfo]::new($binaryPath)
    $start.WorkingDirectory = $run
    $start.UseShellExecute = $false
    foreach ($key in @($start.Environment.Keys)) {
        if ($key -like 'TURNSTONE_KNOT_*') {
            [void]$start.Environment.Remove($key)
        }
    }
    $start.Environment['LOCALAPPDATA'] = Join-Path $run 'appdata'
    $start.Environment['PERSONAE_PROFILE'] = $case
    $start.Environment['GRAPHSHELL_APP_ENDPOINT'] = "\\.\pipe\knot-locked-$runId"
    $start.Environment['TURNSTONE_ROOT'] = $profile
    $start.Environment['TURNSTONE_CAPTURE_DIR'] = $capture
    $start.Environment['TURNSTONE_SCENARIO'] = Join-Path $PSScriptRoot "$case.scn"
    $start.Environment['TURNSTONE_KNOT_ROOT'] = $root
    $start.Environment['TURNSTONE_KNOT_RESOLVE_MODE'] = 'ask'
    $start.Environment['TURNSTONE_KNOT_RUN_MODE'] = 'ask'
    $start.Environment['KNOT_FIXTURE_BASE'] = ([Uri]::new($root)).AbsoluteUri.TrimEnd('/')
    $child = [Diagnostics.Process]::Start($start)
    # The scenario clicks the tile internally, which does not activate
    # a background process. Pelt only routes IME to the focused window.
    # Activate this disposable window once; never synthesize editor focus.
    if ($IsWindows) {
        # Wait until the pane is painted, past startup focus changes.
        $ready = Join-Path $capture "$case.png"
        while (-not $child.HasExited) {
            $child.Refresh()
            if ($child.MainWindowHandle -ne 0 -and (Test-Path -LiteralPath $ready)) {
                $shell = New-Object -ComObject WScript.Shell
                Write-Output ("Focus on test window: " + $shell.AppActivate($child.Id))
                break
            }
            Start-Sleep -Milliseconds 100
        }
    }
    $child.WaitForExit()
    $report = Get-Content -LiteralPath (Join-Path $capture 'scenario.done')
    $report
    if ($child.ExitCode -ne 0 -or $report[0] -ne 'RESULT ok') {
        throw "$case failed in $run"
    }
    $original = [IO.File]::ReadAllText((Join-Path $fixtures "field.$ext"))
    $saved = [IO.File]::ReadAllText((Join-Path $root "field.$ext"))
    if (($saved.Length -ne $original.Length + 'EditedNote'.Length) -or
        ($saved.Replace('EditedNote', '') -cne $original)) {
        throw "Unexpected source changes in $run"
    }
}
