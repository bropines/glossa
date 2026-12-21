# Test upgrade comparisons and portable extraction without installing Setup.
param([Parameter(Mandatory)] [string] $Archive)
$ErrorActionPreference = 'Stop'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $name = Split-Path $Archive -Leaf
    Copy-Item -LiteralPath $Archive -Destination $tmp
    $hash = (Get-FileHash -LiteralPath $Archive).Hash
    "$hash  $name" | Set-Content -Encoding ascii -Path "$tmp\SHA256SUMS"
    # Dot-source the verified portable branch to exercise the exact helper
    # used for DisplayVersion, without writing fake registry entries.
    . "$PSScriptRoot\install.ps1" -SourceDir $tmp -PortableDir "$tmp\Glossa portable"
    foreach ($oldVersion in '0.1.4-preview.1', '0.1.5-rc.2+local', '0.1.5+build.1', '0.1.5', '0.1.4') {
        Assert-GlossaUpgrade $oldVersion '0.1.5'
    }
    foreach ($oldVersion in '0.1.6', '0.1.10-preview.1', '1.0.0-beta.2') {
        try {
            Assert-GlossaUpgrade $oldVersion '0.1.5'
            throw "Downgrade accepted from $oldVersion"
        } catch {
            if ($_.Exception.Message -ne "Glossa $oldVersion is newer than 0.1.5") { throw }
        }
    }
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
