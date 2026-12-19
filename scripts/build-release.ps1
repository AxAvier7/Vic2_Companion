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
$remaps = @(
    "--remap-path-prefix=$repo=/src",
    "--remap-path-prefix=$cargoHome=/cargo",
    "--remap-path-prefix=$homeDir=/home/user"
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
