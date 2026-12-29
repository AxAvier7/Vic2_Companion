$ErrorActionPreference = "Stop"

$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path.TrimEnd('\')
$tauriConfig = Get-Content (Join-Path $repo "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = $tauriConfig.version
$artifact = "vic2-companion-v$version-windows-x64"
$releaseDir = Join-Path $repo "src-tauri\target\release"

# Keep only the current published artifacts and the WebView2 loader needed by
# the ZIP; every intermediate build directory and old version artifact is
# temporary after a release has been published.
$keepNames = @(
    "$artifact.exe",
    "$artifact.zip",
    "WebView2Loader.dll"
)

$staging = Join-Path ([System.IO.Path]::GetTempPath()) "vic2-companion-clean-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $staging | Out-Null
try {
    foreach ($name in $keepNames) {
        $source = Join-Path $releaseDir $name
        if (Test-Path $source) {
            Copy-Item $source (Join-Path $staging $name) -Force
        }
    }

    foreach ($target in @(
        (Join-Path $repo "target"),
        (Join-Path $repo "src-tauri\target"),
        (Join-Path $repo "ui\dist")
    )) {
        if (Test-Path $target) {
            Remove-Item $target -Recurse -Force
        }
    }

    New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
    foreach ($name in $keepNames) {
        $source = Join-Path $staging $name
        if (Test-Path $source) {
            Move-Item $source (Join-Path $releaseDir $name) -Force
        }
    }
} finally {
    if (Test-Path $staging) {
        Remove-Item $staging -Recurse -Force
    }
}

Get-ChildItem ([System.IO.Path]::GetTempPath()) -Directory -Filter "vic2-companion-zip-*" -ErrorAction SilentlyContinue |
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

Write-Host "Temporary build files removed. Kept release artifacts:"
foreach ($name in $keepNames) {
    $path = Join-Path $releaseDir $name
    if (Test-Path $path) {
        Write-Host "  $path"
    }
}
