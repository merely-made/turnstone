param(
    [string]$Exe = "C:/t/turnstone-leave-target/debug/turnstone.exe",
    [string]$Out = "C:/t/turnstone-place-two-windows-$(Get-Date -Format 'yyyyMMdd-HHmmss')",
    [int]$TimeoutSeconds = 600,
    [int]$PagePort = 43121
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot

if (-not (Test-Path $Exe)) {
    Write-Error "turnstone.exe not found at '$Exe' (build it first, or pass -Exe)"
    exit 1
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$exchange = Join-Path $Out "exchange"
New-Item -ItemType Directory -Force -Path $exchange | Out-Null

$roles = "founder", "joiner", "reader"
foreach ($role in $roles) {
    $roleDir = Join-Path $Out $role
    New-Item -ItemType Directory -Force -Path (Join-Path $roleDir "appdata") | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $roleDir "root") | Out-Null
}
New-Item -ItemType Directory -Force -Path (Join-Path $Out "joiner-return") | Out-Null

$founderDir = Join-Path $Out "founder"

$founderVaultDir = Join-Path $founderDir "vault"
New-Item -ItemType Directory -Force -Path $founderVaultDir | Out-Null
$founderVaultDocPath = Join-Path $founderVaultDir "field.djot"
Set-Content -Path $founderVaultDocPath -NoNewline -Value @"
# Shared field notes

Nothing written yet.
"@
$founderVaultUrl = "file:///" + ($founderVaultDir -replace '\\', '/')

$sharedHtmlPath = Join-Path $exchange "shared.html"
$readerHtmlPath = Join-Path $exchange "reader.html"
Set-Content -Path $sharedHtmlPath -NoNewline -Value @"
<!doctype html>
<html>
<head><title>Shared page</title></head>
<body>
<h1>Shared page</h1>
<p>This node is shared by the founder into the place's shared graph.</p>
</body>
</html>
"@
Set-Content -Path $readerHtmlPath -NoNewline -Value @"
<!doctype html>
<html>
<head><title>Reader page</title></head>
<body>
<h1>Reader page</h1>
<p>The reader opens this node and attempts to share it; the write is refused.</p>
</body>
</html>
"@

$exchangeUrl = "http://127.0.0.1:$PagePort"
$exchangeServerLog = Join-Path $Out "exchange-server.log"
$exchangeServer = Start-Process -FilePath "python" -ArgumentList @(
    "-m", "http.server", "$PagePort", "--bind", "127.0.0.1", "--directory", $exchange
) -PassThru -WindowStyle Hidden -RedirectStandardError $exchangeServerLog
$exchangeReady = $false
for ($attempt = 0; $attempt -lt 100 -and -not $exchangeReady; $attempt++) {
    try {
        Invoke-WebRequest -UseBasicParsing "$exchangeUrl/shared.html" -TimeoutSec 2 | Out-Null
        $exchangeReady = $true
    } catch {
        if ($exchangeServer.HasExited) { break }
        Start-Sleep -Milliseconds 100
    }
}
function Stop-ExchangeServer {
    if ($exchangeServer -and -not $exchangeServer.HasExited) {
        Stop-Process -Id $exchangeServer.Id -Force -ErrorAction SilentlyContinue
    }
}
if (-not $exchangeReady) {
    Stop-ExchangeServer
    Write-Error "exchange page server did not become ready on $exchangeUrl (see $exchangeServerLog)"
    exit 1
}

function Start-TurnstoneRole {
    param(
        [string]$Role,
        [string]$Scenario = $null,
        [string]$CaptureDir = $null
    )

    $roleDir = Join-Path $Out $Role
    if (-not $Scenario) { $Scenario = Join-Path $repoRoot "scenarios/place_$Role.scn" }
    if (-not $CaptureDir) { $CaptureDir = $roleDir }
    New-Item -ItemType Directory -Force -Path $CaptureDir | Out-Null

    $roleEnv = @{
        LOCALAPPDATA          = (Join-Path $roleDir "appdata")
        TURNSTONE_ROOT        = (Join-Path $roleDir "root")
        PERSONAE_PROFILE      = $Role
        TURNSTONE_SCENARIO    = $Scenario
        TURNSTONE_CAPTURE_DIR = $CaptureDir
        EXCHANGE              = $exchange
        EXCHANGE_URL          = $exchangeUrl
        FOUNDER_DIR           = $founderDir
        FOUNDER_VAULT_URL     = $founderVaultUrl
    }
    if ($Role -eq "founder") {
        $roleEnv["TURNSTONE_KNOT_ROOT"] = $founderVaultDir
    } else {
        Remove-Item Env:TURNSTONE_KNOT_ROOT -ErrorAction SilentlyContinue
    }
    $saved = @{}
    foreach ($key in $roleEnv.Keys) {
        $saved[$key] = [Environment]::GetEnvironmentVariable($key, "Process")
        [Environment]::SetEnvironmentVariable($key, $roleEnv[$key], "Process")
    }
    Get-ChildItem Env: | Where-Object Name -like "TURNSTONE_*" |
        ForEach-Object { "$($_.Name)=$($_.Value)" } |
        Set-Content -Path (Join-Path $CaptureDir "launch-env.txt")
    try {
        Start-Process -FilePath $Exe -PassThru `
            -RedirectStandardOutput (Join-Path $CaptureDir "turnstone.log") `
            -RedirectStandardError (Join-Path $CaptureDir "turnstone.err")
    } finally {
        foreach ($key in $roleEnv.Keys) {
            [Environment]::SetEnvironmentVariable($key, $saved[$key], "Process")
        }
    }
}

function Wait-ForFiles {
    param([string[]]$Paths, [int]$TimeoutSeconds, [scriptblock]$OnPoll = $null)

    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ($true) {
        $allExist = $true
        foreach ($p in $Paths) {
            if (-not (Test-Path $p)) { $allExist = $false; break }
        }
        if ($allExist) { return $true }
        if ((Get-Date) -gt $deadline) { return $false }
        if ($OnPoll) { & $OnPoll }
        Start-Sleep -Milliseconds 500
    }
}

function Report-Done {
    param([string]$Role, [string]$Path)

    Write-Host ""
    Write-Host "=== $Role scenario.done ($Path) ==="
    if (-not (Test-Path $Path)) {
        Write-Host "(missing)"
        return $false
    }
    $lines = Get-Content $Path
    $first = $lines | Select-Object -First 1
    Write-Host "first line: $first"
    Write-Host "tail:"
    $lines | Select-Object -Last 15 | ForEach-Object { Write-Host "  $_" }
    return $first -eq "RESULT ok"
}

Write-Host "Launching founder (out: $Out\founder)"
$founderProc = Start-TurnstoneRole -Role "founder"
Write-Host "Launching joiner (out: $Out\joiner)"
$joinerProc = Start-TurnstoneRole -Role "joiner"

$joinerDone = Join-Path $Out "joiner/scenario.done"
$founderPhase1 = Join-Path $Out "founder/founder_phase1.json"

$phase1Ok = Wait-ForFiles -Paths @($joinerDone, $founderPhase1) -TimeoutSeconds $TimeoutSeconds -OnPoll {
    if ($founderProc.HasExited -and -not (Test-Path $founderPhase1)) {
        Write-Warning "founder process exited before phase 1 completed (code $($founderProc.ExitCode))"
    }
    if ($joinerProc.HasExited -and -not (Test-Path $joinerDone)) {
        Write-Warning "joiner process exited without writing scenario.done (code $($joinerProc.ExitCode))"
    }
}

if (-not $phase1Ok) {
    Write-Warning "timed out after $TimeoutSeconds s waiting for phase 1 (joiner scenario.done + founder_phase1.json)"
}

$joinerOk = Report-Done -Role "joiner" -Path $joinerDone
if (-not (Test-Path $founderPhase1)) {
    Write-Host ""
    Write-Host "=== founder founder_phase1.json ($founderPhase1) ==="
    Write-Host "(missing)"
}

if (-not $phase1Ok) {
    foreach ($proc in @($founderProc, $joinerProc)) {
        if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    }
    Stop-ExchangeServer
    Write-Error "two-window proof failed: phase 1 did not complete"
    exit 1
}

Write-Host ""
Write-Host "Phase 2: stopping joiner, authoring while absent, restarting, admitting reader..."
if (-not $joinerProc.HasExited) {
    Stop-Process -Id $joinerProc.Id -Force -ErrorAction SilentlyContinue
}
Set-Content -Path (Join-Path $exchange "joiner.stopped") -Value "stopped"

$joinerReturnDir = Join-Path $Out "joiner-return"
Write-Host "Relaunching joiner as joiner-return (out: $joinerReturnDir)"
$joinerReturnProc = Start-TurnstoneRole -Role "joiner" `
    -Scenario (Join-Path $repoRoot "scenarios/place_joiner_return.scn") `
    -CaptureDir $joinerReturnDir

Write-Host "Launching reader (out: $Out\reader)"
$readerProc = Start-TurnstoneRole -Role "reader"

$founderDone = Join-Path $Out "founder/scenario.done"
$joinerReturnDone = Join-Path $joinerReturnDir "scenario.done"
$readerDone = Join-Path $Out "reader/scenario.done"

$remaining = [math]::Max(30, $TimeoutSeconds)

Write-Host "Waiting for the founder to finish (its own exit is the Knot holder going away)..."
$founderStageOk = Wait-ForFiles -Paths @($founderDone) -TimeoutSeconds $remaining -OnPoll {
    if ($founderProc.HasExited -and -not (Test-Path $founderDone)) {
        Write-Warning "founder process exited without writing scenario.done (code $($founderProc.ExitCode))"
    }
}
if (-not $founderStageOk) {
    Write-Warning "timed out after $remaining s waiting for founder scenario.done"
}

Write-Host "Waiting for joiner-return and reader to finish..."
$restStageOk = Wait-ForFiles -Paths @($joinerReturnDone, $readerDone) -TimeoutSeconds $remaining -OnPoll {
    if ($joinerReturnProc.HasExited -and -not (Test-Path $joinerReturnDone)) {
        Write-Warning "joiner-return process exited without writing scenario.done (code $($joinerReturnProc.ExitCode))"
    }
    if ($readerProc.HasExited -and -not (Test-Path $readerDone)) {
        Write-Warning "reader process exited without writing scenario.done (code $($readerProc.ExitCode))"
    }
}
if (-not $restStageOk) {
    Write-Warning "timed out after $remaining s waiting for joiner-return and reader scenario.done"
}

$phase2Ok = $founderStageOk -and $restStageOk

foreach ($proc in @($founderProc, $joinerReturnProc, $readerProc)) {
    if (-not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
}

$founderOk = Report-Done -Role "founder" -Path $founderDone
$joinerReturnOk = Report-Done -Role "joiner-return" -Path $joinerReturnDone
$readerOk = Report-Done -Role "reader" -Path $readerDone

foreach ($pair in @(@{Role = "founder"; Dir = $founderDir}, @{Role = "joiner"; Dir = (Join-Path $Out "joiner")}, @{Role = "joiner-return"; Dir = $joinerReturnDir}, @{Role = "reader"; Dir = (Join-Path $Out "reader")})) {
    $roleDir = $pair.Dir
    Write-Host ""
    Write-Host "=== $($pair.Role) captures ==="
    Get-ChildItem -Path $roleDir -Filter "*.png" -ErrorAction SilentlyContinue |
        ForEach-Object { Write-Host "  $($_.Name)" }
    Write-Host "=== $($pair.Role) record-place files ==="
    Get-ChildItem -Path $roleDir -Filter "*.json" -ErrorAction SilentlyContinue |
        ForEach-Object { Write-Host "  $($_.Name)" }
}

$ok = $phase1Ok -and $phase2Ok -and $founderOk -and $joinerOk -and $joinerReturnOk -and $readerOk
Stop-ExchangeServer

if (-not $ok) {
    Write-Host ""
    Write-Error "two-window proof failed: not all of founder, joiner, joiner-return and reader read RESULT ok"
    exit 1
}

Write-Host ""
Write-Host "two-window proof: founder, joiner, joiner-return and reader all reported RESULT ok"
exit 0
