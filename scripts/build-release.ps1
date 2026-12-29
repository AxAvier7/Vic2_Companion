$ErrorActionPreference = "Stop"

$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path.TrimEnd('\')
$homeDir = $env:USERPROFILE.TrimEnd('\')
$cargoHome = if ($env:CARGO_HOME) {
    $env:CARGO_HOME.TrimEnd('\')
} else {
    (Join-Path $homeDir ".cargo").TrimEnd('\')
}

# Never embed the local checkout, Cargo registry/cache or user profile paths
# (which contain the Windows user name) in panic locations or other strings of
# the distributed executable.
# Remap the most general prefix first: rustc applies the last matching prefix,
# so the checkout and Cargo paths must come after the user profile.
$remaps = @(
    "--remap-path-prefix=$homeDir=/home/user",
    "--remap-path-prefix=$cargoHome=/cargo",
    "--remap-path-prefix=$repo=/src"
)
$env:CARGO_ENCODED_RUSTFLAGS = $remaps -join [char]31

Push-Location (Join-Path $repo "ui")
try {
    & npm.cmd run tauri build -- --no-bundle
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
} finally {
    Pop-Location
}

# The GNU toolchain links WebView2Loader.dll dynamically, so the portable
# distribution must ship it next to the executable. Build a ZIP with both and
# keep a versioned copy of the exe for GitHub release uploads.
$releaseDir = Join-Path $repo "src-tauri\target\release"
$exe = Join-Path $releaseDir "vic2-companion.exe"
$loader = Join-Path $releaseDir "WebView2Loader.dll"
if (-not (Test-Path $exe)) {
    throw "Release executable not found: $exe"
}
if (-not (Test-Path $loader)) {
    throw "WebView2Loader.dll not found next to the release executable: $loader"
}

$tauriConfig = Get-Content (Join-Path $repo "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = $tauriConfig.version
$artifact = "vic2-companion-v$version-windows-x64"
$versionedExe = Join-Path $releaseDir "$artifact.exe"
$zipPath = Join-Path $releaseDir "$artifact.zip"
Copy-Item $exe $versionedExe -Force

$staging = Join-Path ([System.IO.Path]::GetTempPath()) "vic2-companion-zip-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $staging | Out-Null
try {
    Copy-Item $exe (Join-Path $staging "vic2-companion.exe")
    Copy-Item $loader (Join-Path $staging "WebView2Loader.dll")
    Compress-Archive -Path (Join-Path $staging "*") -DestinationPath $zipPath -Force
} finally {
    Remove-Item $staging -Recurse -Force
}

Write-Host ""
Write-Host "Release artifacts:"
foreach ($path in @($versionedExe, $zipPath)) {
    $hash = (Get-FileHash -Algorithm SHA256 $path).Hash.ToLowerInvariant()
    $size = (Get-Item $path).Length
    Write-Host "  $path ($size bytes)"
    Write-Host "  sha256: $hash"
}
