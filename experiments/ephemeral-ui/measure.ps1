# Windows-only measurement prototype. Never targets a process by name.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [ValidateRange(1, 25)][int]$Rounds = 1,
    [ValidateRange(5, 120)][int]$TimeoutSeconds = 35
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows is required.' }
$binary = (Get-Item -LiteralPath $Exe).FullName
if ([IO.Path]::GetExtension($binary) -ne '.exe') { throw 'Specify a built glossa.exe.' }

function Start-GlossaProbe {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $binary
    $info.WorkingDirectory = $dataDir
    $info.Arguments = '--hidden --popup ephemeral-sample'
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.EnvironmentVariables['GLOSSA_HOME'] = $dataDir
    $info.EnvironmentVariables['GLOSSA_LOG'] = 'warn,glossa=debug'
    [System.Diagnostics.Process]::Start($info)
}

function Stop-GlossaProbe([Diagnostics.Process]$Child) {
    if (!$Child.HasExited) {
        # The current desktop app returns to the tray on unload. Only the
        # isolated test child can be discarded without a shutdown handshake.
        $Child.Kill()
        if (!$Child.WaitForExit(5000)) { throw "Probe $($Child.Id) did not exit" }
    }
    $Child.Dispose()
}

function Read-GlossaLog {
    # ReadAllText denies existing writers on Windows.
    $stream = [IO.File]::Open($logPath, 'Open', 'Read', 'ReadWrite')
    try {
        $reader = [IO.StreamReader]::new($stream)
        try { $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $stream.Dispose() }
}

function Wait-GlossaMarker([string]$Marker, [int]$After) {
    $deadline = $clock.ElapsedMilliseconds + 1000 * $TimeoutSeconds
    while ($clock.ElapsedMilliseconds -lt $deadline) {
        if ($worker.HasExited) { throw "Worker exited early ($($worker.ExitCode))" }
        if ([IO.File]::Exists($logPath)) {
            $log = Read-GlossaLog
            $offset = $log.IndexOf($Marker, $After, [StringComparison]::Ordinal)
            if ($offset -ge 0) { return $offset + $Marker.Length }
        }
        [Threading.Thread]::Sleep(5)
    }
    throw "Timeout waiting for '$Marker'. Use a current build and keep the pointer off the popup."
}

function Measure-GlossaStage([string]$Stage, [long]$Started = -1) {
    $ms = if ($Started -ge 0) { $clock.ElapsedMilliseconds - $Started }
    $worker.Refresh()
    [pscustomobject]@{
        Round = $round
        Stage = $Stage
        WorkerPid = $worker.Id
        OpenMs = $ms
        WorkingSetMiB = [math]::Round($worker.WorkingSet64 / 1MB, 2)
        PrivateMiB = [math]::Round($worker.PrivateMemorySize64 / 1MB, 2)
    }
}

$clock = [Diagnostics.Stopwatch]::StartNew()
$tempRoot = (Resolve-Path -LiteralPath ([IO.Path]::GetTempPath())).ProviderPath
for ($round = 1; $round -le $Rounds; $round++) {
    $leaf = 'glossa-ephemeral-' + [guid]::NewGuid().ToString('N')
    $dataDir = Join-Path $tempRoot $leaf
    New-Item -ItemType Directory -Path $dataDir | Out-Null
    $logPath = Join-Path $dataDir 'cache\glossa.log'
    $worker = $null
    try {
        # No API listener, updates, downloads, hotkeys or network translation.
        # The offline error popup still exercises a genuine first render pass.
        @"
[general]
show_welcome = false
show_tray_hint = false
start_with_system = false
[hotkeys]
enabled = false
[network]
offline_only = true
[server]
enabled = false
[updates]
check_automatically = false
[modules]
auto_download_assets = false
[appearance]
unload_graphics_after_secs = 3
[appearance.popup]
activate_on_open = false
auto_hide_secs = 1
close_on_outside_click = false
"@ | Set-Content -LiteralPath (Join-Path $dataDir 'config.toml') -Encoding Ascii

        $offset = 0
        foreach ($stage in 'fresh', 'warm', 'reloaded') {
            $started = $clock.ElapsedMilliseconds
            $sender = $null
            try {
                if ($stage -eq 'fresh') { $worker = Start-GlossaProbe }
                else { $sender = Start-GlossaProbe }
                $offset = Wait-GlossaMarker 'popup first UI pass' $offset
                $sample = Measure-GlossaStage $stage $started
                if ($null -ne $sender -and (!$sender.WaitForExit(4000) -or $sender.ExitCode -ne 0)) {
                    throw 'The handoff process did not exit successfully.'
                }
            } finally {
                if ($null -ne $sender) { Stop-GlossaProbe $sender }
            }
            $offset = Wait-GlossaMarker 'popup closed by auto-hide' $offset
            if ($stage -eq 'warm') {
                $log = Read-GlossaLog
                if ($log.Substring(0, $offset).Contains('graphics unloaded; waiting in the tray')) {
                    throw 'Warm trial was interrupted by a graphics unload.'
                }
            }
            $sample
            if ($stage -ne 'fresh') {
                $offset = Wait-GlossaMarker 'graphics unloaded; waiting in the tray' $offset
                Measure-GlossaStage "idle-after-$stage"
            }
        }
    } finally {
        if ($null -ne $worker) { Stop-GlossaProbe $worker }
        $resolved = (Resolve-Path -LiteralPath $dataDir).ProviderPath
        $folder = Get-Item -LiteralPath $resolved -Force
        if (!$folder.PSIsContainer -or ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $resolved -cne (Join-Path $tempRoot $leaf) -or $folder.Name -cne $leaf -or
            $leaf -cnotmatch '^glossa-ephemeral-[0-9a-f]{32}$') {
            throw "Refusing to remove unexpected probe directory $resolved"
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
