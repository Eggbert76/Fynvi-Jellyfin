# Fail packaging if a local user/build path occurs in the release binary.
param([string]$Executable = (Join-Path $PSScriptRoot 'target\release\Fynvi.exe'))
$ErrorActionPreference = 'Stop'
$bytes = [IO.File]::ReadAllBytes($Executable)
$views = @([Text.Encoding]::ASCII.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes,1,$bytes.Length-1))
$patterns = @('(?i)[A-Z]:[\\/]Users[\\/][A-Za-z0-9._ @-]{1,80}[\\/]', '(?i)[A-Z]:[\\/]home[\\/][A-Za-z0-9._ @-]{1,80}[\\/]')
foreach ($prefix in @($env:USERPROFILE,$env:CARGO_HOME,$env:RUSTUP_HOME,$PSScriptRoot,$env:CARGO_TARGET_DIR)) {
    if ($prefix) {
        $patterns += '(?i)' + [regex]::Escape([IO.Path]::GetFullPath($prefix))
        $patterns += '(?i)' + [regex]::Escape([IO.Path]::GetFullPath($prefix).Replace('\','/'))
    }
}
foreach ($v in $views) { foreach($pattern in $patterns) { if ($v -match $pattern) { throw 'Privacy audit failed: an embedded local build path was detected. Rebuild with build-release.ps1 before packaging.' } } }
Write-Host 'Privacy audit passed: no matching local user/build paths.'
