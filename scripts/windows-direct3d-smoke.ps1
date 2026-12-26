# Cross-build both binaries in WSL first. This run uses only throwaway profiles.
param([Parameter(Mandatory)][string]$Bin)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $Bin 'glossa.exe')).Path
$oldHome = $env:GLOSSA_HOME
$oldLog = $env:GLOSSA_LOG
$oldRenderer = $env:GLOSSA_RENDERER
$dir = Join-Path ([IO.Path]::GetTempPath()) ('glossa-direct3d-' + [guid]::NewGuid().ToString('N'))
Add-Type -AssemblyName System.Drawing
try {
    foreach ($mode in 'dx11','dx10','dx9','dx12','open_gl') {
        $env:GLOSSA_HOME = (New-Item -ItemType Directory -Force "$dir\$mode").FullName
        $env:GLOSSA_LOG = 'warn,glossa=debug,eframe=info'
        $env:GLOSSA_RENDERER = $mode
        $backdrop = if ($mode -eq 'dx10') { 'none' } else { 'mica' }
        @"
[general]
show_tray_hint=false
show_welcome=false
[appearance]
theme="Fluent Dark"
follow_system_theme=false
renderer="$mode"
backdrop="$backdrop"
[appearance.popup]
backdrop="none"
[network]
offline_only=true
[hotkeys]
enabled=false
[updates]
check_automatically=false
[server]
enabled=false
"@ | Set-Content "$env:GLOSSA_HOME\config.toml" -Encoding ascii
        $png = "$dir\$mode.png"
        $p = Start-Process $exe -ArgumentList "--screenshot options:appearance `"$png`"" -WindowStyle Hidden -PassThru
        if (!$p.WaitForExit(30000)) { $p.Kill(); throw "Timeout for $mode" }
        if ($p.ExitCode -ne 0) {throw "$mode exited with $($p.ExitCode)"}
        $log = Get-Content "$env:GLOSSA_HOME\cache\glossa.log" -Raw
        if ($log -match 'Direct3D startup failed|native painter failed|panic on thread') {throw "Renderer failure in $mode"}
        if ($mode -in 'dx11','dx10','dx9') {
            if ($log -notmatch 'Direct3D 11 ready mode=(\w+) feature_level=(0x\w+)') {throw "Missing device for $mode"}
            if ($Matches[1] -ne $mode) {throw "Unexpected renderer $($Matches[1])"}
            $level = [Convert]::ToInt32($Matches[2],16)
            $cap = @{dx11=0xb000;dx10=0xa100;dx9=0x9300}[$mode]
            if ($level -gt $cap) {throw "Wrong feature level for $mode"}
            Write-Output ("{0} device level 0x{1:X}" -f $mode,$level)
        }
        $image = [Drawing.Bitmap]::new($png)
        try {
            $colours = [Collections.Generic.HashSet[int]]::new()
            for ($y=0; $y -lt $image.Height; $y+=7) {
                for ($x=0; $x -lt $image.Width; $x+=7) {
                    $pixel=$image.GetPixel($x,$y)
                    if ($pixel.A) { $null=$colours.Add($pixel.ToArgb()) }
                }
            }
            if ($colours.Count -lt 64) { throw "Missing UI in $png" }
            Write-Output "$mode $($image.Width)x$($image.Height) colours=$($colours.Count)"
        } finally { $image.Dispose() }
    }
} finally {
    $env:GLOSSA_HOME = $oldHome
    $env:GLOSSA_LOG = $oldLog
    $env:GLOSSA_RENDERER = $oldRenderer
    Write-Output "Test profiles and captures: $dir"
}
