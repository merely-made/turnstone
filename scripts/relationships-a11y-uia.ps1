# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0

param(
    [Parameter(Mandatory)][int]$OwnerPid,
    [Parameter(Mandatory)][string]$First,
    [Parameter(Mandatory)][string]$Second,
    [Parameter(Mandatory)][string]$Receipt,
    [Parameter(Mandatory)][string]$ContinueFile,
    [Parameter(Mandatory)][string]$ReadyFile
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$deadline = [DateTime]::UtcNow.AddSeconds(90)
$window = $null
while ([DateTime]::UtcNow -lt $deadline) {
    $owner = Get-Process -Id $OwnerPid -ErrorAction Stop
    if ($owner.MainWindowHandle -ne [IntPtr]::Zero) {
        $window = [Windows.Automation.AutomationElement]::FromHandle($owner.MainWindowHandle)
        if ($window -and $window.Current.ProcessId -eq $OwnerPid) { break }
    }
    Start-Sleep -Milliseconds 125
}
if (!$window) { throw 'Owned native window did not appear' }
while ([DateTime]::UtcNow -lt $deadline -and !(Test-Path -LiteralPath $ReadyFile)) { Start-Sleep -Milliseconds 125 }
if (!(Test-Path -LiteralPath $ReadyFile)) { throw 'Scenario did not become ready' }
function Find-One([string]$Name) {
    $until = [DateTime]::UtcNow.AddSeconds(30)
    $condition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Name)
    while ([DateTime]::UtcNow -lt $until) {
        $owner.Refresh()
        $script:window = [Windows.Automation.AutomationElement]::FromHandle($owner.MainWindowHandle)
        if (!$window) { Start-Sleep -Milliseconds 125; continue }
        $items = $window.FindAll([Windows.Automation.TreeScope]::Descendants, $condition)
        if ($items.Count -gt 1) { throw "Ambiguous UIA label: $Name" }
        if ($items.Count -eq 1) { return $items.Item(0) }
        Start-Sleep -Milliseconds 125
    }
    $items = $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($item in $items) { Write-Output ("UIA: {0} | {1}" -f $item.Current.ControlType.ProgrammaticName, $item.Current.Name) }
    throw "Missing UIA label: $Name"
}
$observed = [System.Collections.Generic.List[object]]::new()
function Invoke-Button([string]$Name) {
    $element = Find-One $Name
    if ($element.Current.ControlType -ne [Windows.Automation.ControlType]::Button) { throw "Not a button: $Name" }
    $runtime = @($element.GetRuntimeId())
    $element.SetFocus()
    $focusUntil = [DateTime]::UtcNow.AddSeconds(5)
    do {
        Start-Sleep -Milliseconds 125
        $element = Find-One $Name
        $focused = $element.Current.HasKeyboardFocus
    } while (!$focused -and [DateTime]::UtcNow -lt $focusUntil)
    if (!$focused) { throw "UIA focus did not land: $Name" }
    $pattern = $null
    if ($element.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        ([Windows.Automation.InvokePattern]$pattern).Invoke()
        $kind = 'Invoke'
    } elseif ($element.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) {
        ([Windows.Automation.ExpandCollapsePattern]$pattern).Expand()
        $kind = 'Expand'
    } else { throw "No supported activation pattern: $Name" }
    $observed.Add([ordered]@{ label=$Name; runtime_id=$runtime; focused=$true; action=$kind })
    Start-Sleep -Milliseconds 500
    return $element
}
$null = Invoke-Button 'Panes'
$null = Invoke-Button 'Browse document connections'
$null = Invoke-Button 'Add relation'
$null = Invoke-Button 'Frame member'
$old = Invoke-Button "Relate to $First"
$staleFocus = 'requested'
try { $old.SetFocus() } catch { $staleFocus = 'retired' }
$stale = 'requested'
try {
    $pattern = $old.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    ([Windows.Automation.InvokePattern]$pattern).Invoke()
} catch { $stale = 'retired' }
$null = Invoke-Button 'Add relation'
$null = Invoke-Button 'Frame member'
$null = Invoke-Button "Relate to $Second"
$null = Invoke-Button 'Edit assertions'
$until = [DateTime]::UtcNow.AddSeconds(30)
$editLabel = $null
while ([DateTime]::UtcNow -lt $until -and !$editLabel) {
    $items = $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    foreach ($item in $items) {
        if ($item.Current.Name -like "Edit assertion * for $First") { $editLabel = $item.Current.Name; break }
    }
    if (!$editLabel) { Start-Sleep -Milliseconds 125 }
}
if (!$editLabel) { throw 'Existing assertion picker is absent' }
$null = Invoke-Button $editLabel
$null = Invoke-Button 'Remove assertion'
$null = Invoke-Button 'Add relation'
$null = Invoke-Button 'Frame member'
$null = Invoke-Button "Relate to $First"
if (Test-Path -LiteralPath $Receipt) { throw 'Receipt already exists' }
[IO.File]::WriteAllText($Receipt, (ConvertTo-Json -Depth 8 ([ordered]@{
    owner_pid=$OwnerPid; hwnd=$owner.MainWindowHandle.ToInt64(); controls=$observed;
    stale_attempt=$stale; stale_focus=$staleFocus; first=$First; second=$Second
})))
[IO.File]::WriteAllText($ContinueFile, 'done')
