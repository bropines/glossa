# Exercise the installed-style Windows build without touching a real profile.
param([Parameter(Mandatory)][string]$Bin, [ValidateRange(1,100)][int]$Cycles = 1)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $Bin 'glossa.exe')).Path
$cli = (Resolve-Path (Join-Path $Bin 'glossa-cli.exe')).Path
$oldHome = $env:GLOSSA_HOME
$oldLog = $env:GLOSSA_LOG
$root = Join-Path ([IO.Path]::GetTempPath()) ('glossa-resident-' + [guid]::NewGuid().ToString('N'))
$log = Join-Path $root 'cache\glossa.log'
$resident = $null
$offset = 0
function Wait-GlossaEvent([string]$Pattern) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt 20) {
        if ($resident.HasExited) { throw "Tray process exited before $Pattern" }
        if (Test-Path -LiteralPath $log) {
            $lines = @(Get-Content -LiteralPath $log)
            while ($script:offset -lt $lines.Count) {
                $line = $lines[$script:offset++]
                if ($line -match $Pattern) { return $line }
            }
        }
        Start-Sleep -Milliseconds 80
    }
    throw "Timeout waiting for $Pattern"
}
function Open-GlossaProbe([string]$Text, [switch]$Api) {
    if ($Api) {
        & $cli --home $root action show_popup $Text | Out-Null
        if ($LASTEXITCODE) {throw 'API action failed'}
    } else {
        $sender = Start-Process -FilePath $exe -ArgumentList @('--popup',$Text) -WindowStyle Hidden -PassThru
        if (!$sender.WaitForExit(6000) -or $sender.ExitCode -ne 0) {throw 'Handoff failed'}
    }
    $null = Wait-GlossaEvent 'popup translation ready'
    $workers = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($resident.Id) AND Name='glossa.exe'")
    if ($workers.Count -ne 1 -or $workers[0].ExecutablePath -ne $exe) {throw 'Expected one UI child'}
    if ($workers[0].CommandLine -match $Text) {throw 'Selection leaked into child arguments'}
    return Get-Process -Id $workers[0].ProcessId
}
try {
    $env:GLOSSA_HOME = $root
    $env:GLOSSA_LOG = 'warn,glossa=debug'
    $null = New-Item -ItemType Directory -Path "$root\modules" -Force
    Copy-Item -LiteralPath "$PSScriptRoot\smoke-module" -Destination "$root\modules\smoke" -Recurse
    @'
[general]
show_welcome=false
show_tray_hint=false
start_with_system=false
[hotkeys]
enabled=false
[updates]
check_automatically=false
[services]
enabled=["smoke"]
order=["smoke"]
active="smoke"
fail_over=false
[network]
max_retries=0
[network.proxy]
mode="manual"
scheme="http"
host="127.0.0.1"
port=9
[server]
enabled=true
bind="127.0.0.1:0"
[appearance]
unload_graphics_after_secs=3
[appearance.popup]
auto_position=false
auto_hide_secs=2
activate_on_open=false
close_on_outside_click=false
[windows.popup]
x=50.0
y=50.0
width=340.0
height=180.0
'@ | Set-Content -LiteralPath "$root\config.toml" -Encoding ascii
    & $cli --home $root module approve smoke --local
    if ($LASTEXITCODE) {throw 'Cannot approve fixture'}
    $resident = Start-Process -FilePath $exe -ArgumentList '--hidden' -WindowStyle Hidden -PassThru
    $null = Wait-GlossaEvent 'graphics unloaded'
    $url = 'http://' + (Get-Content "$root\control-api.json" -Raw | ConvertFrom-Json).addr
    $before = $resident.PrivateMemorySize64
    for ($i=1; $i -le $Cycles; $i++) {
        $first = Open-GlossaProbe "first-test-$i"
        $second = Open-GlossaProbe "warm-test-$i" -Api
        if ($first.Id -ne $second.Id) {throw 'Warm worker was replaced'}
        $null = Wait-GlossaEvent 'UI worker exited.*clean=true'
        if (!$first.WaitForExit(1500)) {throw 'Window process still running'}
        $resident.Refresh()
        Write-Output ("Cycle {0} tray private MiB before/after: {1:N2}/{2:N2}, threads {3}, handles {4}" -f $i,($before/1MB),($resident.PrivateMemorySize64/1MB),$resident.Threads.Count,$resident.HandleCount)
        $history = (Get-Content "$root\history.json" -Raw | ConvertFrom-Json).entries.source
        if ($history -notcontains 'first-test-1' -or $history -notcontains "warm-test-$i") {throw 'History lost'}
    }
    $next = Open-GlossaProbe 'reloaded-test' -Api
    $next.Kill()
    $null = Wait-GlossaEvent 'UI worker exited.*clean=false'
    $last = Open-GlossaProbe 'recovered-test'
    if ((Invoke-RestMethod "$url/health" -TimeoutSec 3).name -ne 'glossa') {throw 'API not available'}
    & $cli --home $root action quit
    if ($LASTEXITCODE -or !$resident.WaitForExit(10000) -or !$last.WaitForExit(2000)) {throw 'Quit failed'}
    $history = (Get-Content "$root\history.json" -Raw | ConvertFrom-Json).entries.source
    if ($history -notcontains 'recovered-test' -or $history -notcontains 'first-test-1') {throw 'History lost after recovery'}
    Write-Output 'Passed warm reuse, unload, crash recovery, API and quit.'
} finally {
    if ($resident -and !$resident.HasExited) { $resident.Kill() }
    $env:GLOSSA_HOME = $oldHome
    $env:GLOSSA_LOG = $oldLog
    Write-Output "Test profile: $root"
}
