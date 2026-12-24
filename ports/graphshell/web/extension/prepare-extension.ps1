[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("chromium", "firefox")]
    [string]$Browser,
    [Parameter(Mandatory = $true)]
    [string]$Destination
)

$ErrorActionPreference = "Stop"
$scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$webRoot = Split-Path -Parent $scriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $webRoot "pkg/friend/graphshell_friend_bg.wasm"))) {
    throw "Build the friend reader into $webRoot/pkg/friend first; see README.md"
}
if (-not (Test-Path -LiteralPath (Join-Path $webRoot "pkg/physics/graphshell_physics_bg.wasm"))) {
    throw "Build the physics Worker into $webRoot/pkg/physics first; see README.md"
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
$graph = [IO.File]::ReadAllText((Join-Path $scriptRoot "graph.html"))
if ($Browser -eq "firefox") {
    $graph = $graph.Replace('<graphshell-view ', '<graphshell-view data-render-backend="webgl2" ')
}
[IO.File]::WriteAllText((Join-Path $destinationPath "graph.html"), $graph)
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
Copy-Item -LiteralPath (Join-Path $webRoot "mount.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-profile.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-keep.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-pages.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-smolweb.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-device.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "extension-friend.js") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $scriptRoot "smolweb-services.toml") -Destination $destinationPath
Copy-Item -LiteralPath (Join-Path $webRoot "pkg") -Destination $destinationPath -Recurse -Force
Copy-Item -LiteralPath (Join-Path $webRoot "physics/worker.js") -Destination (Join-Path $destinationPath "pkg/physics")
Copy-Item `
    -LiteralPath (Join-Path $scriptRoot "manifest.$Browser.json") `
    -Destination (Join-Path $destinationPath "manifest.json")

Write-Output $destinationPath
