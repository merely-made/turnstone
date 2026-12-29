[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("chromium", "firefox")]
    [string]$Browser,
    [Parameter(Mandatory = $true)]
    [string]$Destination,
    [string]$PackageRoot
)

$ErrorActionPreference = "Stop"
$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$webRoot = Split-Path -Parent $scriptRoot
if (-not $PackageRoot) {
    $PackageRoot = Join-Path $webRoot "pkg"
}
foreach ($module in @("graphshell_web", "friend/graphshell_friend", "physics/graphshell_physics")) {
    foreach ($suffix in @(".js", "_bg.wasm")) {
        if (-not (Test-Path -LiteralPath (Join-Path $PackageRoot "$module$suffix") -PathType Leaf)) {
            throw "Missing $module$suffix under $PackageRoot; see README.md"
        }
    }
}
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
New-Item -ItemType Directory -Path $destinationPath -Force | Out-Null

Copy-Item -LiteralPath (Join-Path $scriptRoot "background.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "capture-model.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "page-capture.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "page-worker.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "follower-queue.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "action-form.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "resource-chunk.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "bridge.html") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "bridge.css") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "bridge.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "graph.html") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "graph.css") -Destination (Join-Path $destinationPath "graph.css")
Copy-Item -LiteralPath (Join-Path $webRoot "styles.css") -Destination $destinationPath
foreach ($font in @("IBMPlexSans-Regular.ttf", "IBMPlexMono-Regular.ttf", "Newsreader-Regular.ttf", "NotoSansMath-Regular.ttf", "OFL-IBMPlex.txt", "OFL-Newsreader.txt", "OFL-NotoSansMath.txt")) {
  Copy-Item -LiteralPath (Join-Path $webRoot $font) -Destination $destinationPath
}
$dictionaries = Join-Path $destinationPath "dictionaries"
New-Item -ItemType Directory -Force -Path $dictionaries | Out-Null
foreach ($file in @("segmenter-southeast-asian.dict", "segmenter-chinese-japanese.dict", "LICENSE-Unicode.txt")) {
  Copy-Item -LiteralPath (Join-Path (Join-Path $webRoot "dictionaries") $file) -Destination $dictionaries
}
Copy-Item -LiteralPath (Join-Path $webRoot "loader.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "finished-frames.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "mount.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-profile.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-keep.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-pages.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-smolweb.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-device.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-friend.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "smolweb-services.toml") -Destination $destinationPath
$pkg = Join-Path $destinationPath "pkg"
New-Item -ItemType Directory -Path $pkg -Force | Out-Null
Get-ChildItem -LiteralPath $PackageRoot -Force | Copy-Item -Destination $pkg -Recurse -Force
Copy-Item -LiteralPath (Join-Path $webRoot "physics/worker.js") -Destination (Join-Path $destinationPath "pkg/physics")
Copy-Item `
    -LiteralPath (Join-Path $scriptRoot "manifest.$Browser.json") `
    -Destination (Join-Path $destinationPath "manifest.json")

Write-Output $destinationPath
