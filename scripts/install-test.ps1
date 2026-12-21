# Test the portable branch without touching an existing Glossa installation.
param([Parameter(Mandatory)] [string] $Archive)
$ErrorActionPreference = 'Stop'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $name = Split-Path $Archive -Leaf
    Copy-Item -LiteralPath $Archive -Destination $tmp
    $hash = (Get-FileHash -LiteralPath $Archive).Hash
    "$hash  $name" | Set-Content -Encoding ascii -Path "$tmp\SHA256SUMS"
    & "$PSScriptRoot\install.ps1" -SourceDir $tmp -PortableDir "$tmp\Glossa portable"
    & "$tmp\Glossa portable\glossa-cli.exe" --home "$tmp\profile" --version
    if ($LASTEXITCODE) { throw 'Installed CLI failed' }
    Add-Content -LiteralPath "$tmp\$name" -Value invalid
    try {
        & "$PSScriptRoot\install.ps1" -SourceDir $tmp -PortableDir "$tmp\bad"
        throw 'Damaged archive accepted'
    } catch {
        if ($_.Exception.Message -notlike 'Checksum mismatch*') { throw }
    }
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force
}
