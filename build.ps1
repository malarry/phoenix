param(
    [string]$Profile = "release-fast"
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$manifest = Join-Path $PSScriptRoot "Cargo.toml"
$targetDir = Join-Path $PSScriptRoot "build"
$releaseDir = Join-Path $PSScriptRoot "release"

cargo build --manifest-path $manifest --workspace --profile $Profile --target-dir $targetDir

$art = Join-Path $targetDir $Profile
if (-not (Test-Path $art)) {
    throw "missing artifacts dir: $art"
}

if (Test-Path $releaseDir) {
    Remove-Item -Recurse -Force $releaseDir
}
New-Item -ItemType Directory -Force -Path $releaseDir | Out-Null

$names = @(
    "phoenix_watcher.exe",
    "phoenix_gate_launcher.exe",
    "phoenix_gate.dll",
    "access_gate_manifest.json",
    "access_gate_manifest.fallback.json"
)

foreach ($name in $names) {
    $src = Join-Path $art $name
    if (-not (Test-Path $src)) {
        $alt = Join-Path $PSScriptRoot "access_gate\$name"
        if (Test-Path $alt) { $src = $alt }
    }
    if (-not (Test-Path $src)) {
        throw "missing file: $name"
    }
    Copy-Item -Force $src (Join-Path $releaseDir $name)
}

$readme = Join-Path $PSScriptRoot "README.txt"
if (Test-Path $readme) {
    Copy-Item -Force $readme (Join-Path $releaseDir "README.txt")
}

foreach ($name in $names) {
    $stale = Join-Path $targetDir $name
    if (Test-Path $stale) { Remove-Item -Force $stale }
}

Write-Host "OK: release\"
Write-Host "    cargo cache: build\$Profile\"