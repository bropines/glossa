# Install the current public Windows release. SourceDir also supports an
# offline release containing SHA256SUMS and the corresponding asset.
[CmdletBinding()]
param([string] $SourceDir, [string] $PortableDir, [switch] $VerifyOnly)
$ErrorActionPreference = 'Stop'
function Assert-GlossaUpgrade([string] $InstalledVersion, [version] $ReleaseVersion) {
    # SHA256SUMS selects stable releases only. A preview of the same
    # numeric version can always upgrade to that release.
    $current = $null
    $numeric = ($InstalledVersion -split '[-+]', 2)[0]
    if (![version]::TryParse($numeric, [ref]$current)) {
        throw "Cannot compare installed Glossa version '$InstalledVersion'. Check the installation before upgrading."
    }
    if ($current -gt $ReleaseVersion) { throw "Glossa $InstalledVersion is newer than $ReleaseVersion" }
}
$arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$target = switch ($arch) {
    'ARM64' { 'arm64' }
    'AMD64' { 'x86_64' }
    default { throw "Unsupported Windows processor: $arch" }
}
$asset = if ($PortableDir) { 'portable.zip' } else { 'setup.exe' }
$temporary = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $temporary | Out-Null
function Get-GlossaFile([string] $Name, [string] $Route) {
    $out = Join-Path $temporary $Name
    if ($SourceDir) {
        Copy-Item -LiteralPath (Join-Path $SourceDir $Name) -Destination $out
    } else {
        $url = "https://github.com/bropines/glossa/releases/$Route/$Name"
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $out
    }
}
try {
    Get-GlossaFile SHA256SUMS latest/download
    $pattern = '^([0-9a-fA-F]{64})  (glossa-([0-9]+\.[0-9]+\.[0-9]+)-' + $target + '-windows-' + [regex]::Escape($asset) + ')$'
    $lines = @(Get-Content -LiteralPath (Join-Path $temporary SHA256SUMS) | Where-Object { $_ -match $pattern })
    if ($lines.Count -ne 1 -or $lines[0] -notmatch $pattern) { throw "Expected one Windows $target $asset in SHA256SUMS" }
    $hash, $name, $version = $Matches[1], $Matches[2], $Matches[3]
    Get-GlossaFile $name "download/v$version"
    $file = Join-Path $temporary $name
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $hash) { throw "Checksum mismatch for $name" }
    if ($PortableDir) {
        if ($VerifyOnly) { Write-Output "Verified $name for extraction to $PortableDir"; return }
        if (Test-Path -LiteralPath $PortableDir) { throw "Choose a new portable folder: $PortableDir already exists" }
        Expand-Archive -LiteralPath $file -DestinationPath $temporary
        $app = Join-Path $temporary "glossa-$version-$target-windows"
        foreach ($item in 'glossa.exe', 'glossa-cli.exe', 'portable.txt') {
            if (!(Test-Path -LiteralPath (Join-Path $app $item) -PathType Leaf)) { throw "Missing $item in $name" }
        }
        Copy-Item -LiteralPath $app -Destination $PortableDir -Recurse
        Write-Output "Glossa $version extracted to $PortableDir"
    } else {
        # Match Inno's 64-bit uninstall key even in a 32-bit PowerShell.
        $key = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6101466B-422B-46CE-9B38-3DE5D1C61D58}_is1'
        $scope = '/CURRENTUSER'
        foreach ($hive in 'CurrentUser', 'LocalMachine') {
            $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($hive, 'Registry64')
            $installed = $base.OpenSubKey($key)
            if ($installed) {
                $old = $installed.GetValue('DisplayVersion')
                if (!$VerifyOnly -and $old) { Assert-GlossaUpgrade $old $version }
                if ($hive -eq 'LocalMachine') { $scope = '/ALLUSERS' }
                break
            }
        }
        if ($VerifyOnly) { Write-Output "Verified $name for $scope"; return }
        $process = Start-Process -FilePath $file -ArgumentList "$scope /SILENT /SUPPRESSMSGBOXES /NORESTART /SP-" -Wait -PassThru
        if ($process.ExitCode -ne 0) { throw "Glossa Setup exited with code $($process.ExitCode)" }
        Write-Output "Installed Glossa $version"
    }
} finally {
    Remove-Item -LiteralPath $temporary -Recurse -Force
}
