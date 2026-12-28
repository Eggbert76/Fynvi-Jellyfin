# Build a distributable executable without local source or dependency paths.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$previous = $env:CARGO_ENCODED_RUSTFLAGS
$prefixes = @($env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME, $PSScriptRoot, $env:CARGO_TARGET_DIR) | Where-Object { $_ } | Select-Object -Unique
$flags = @()
foreach ($prefix in $prefixes) {
    $absolute = [IO.Path]::GetFullPath($prefix)
    $flags += "--remap-path-prefix=$absolute=/fynvi-build"
    $slash = $absolute.Replace('\','/')
    if ($slash -ne $absolute) { $flags += "--remap-path-prefix=$slash=/fynvi-build" }
}
$flags += '-C','debuginfo=0','-C','strip=debuginfo'
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed ($LASTEXITCODE)" }
    .\audit-release.ps1
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
}
