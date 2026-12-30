# Streams the test picture from WSL to a window here and prints the timings.
#   .\run-test.ps1 -Fps 120 -Seconds 8 -Fullscreen
param([int]$Width = 3840, [int]$Height = 2160, [int]$Fps = 120, [int]$Bitrate = 100, [int]$Seconds = 8, [switch]$Fullscreen, [switch]$Noise, [switch]$H264, [string[]]$HostOptions = @(), [string]$AgentOptions = '')
$ErrorActionPreference = 'Stop'
$distro = & "$PSScriptRoot\bin\distro.ps1"
$wslHome = (wsl.exe -d $distro --exec /bin/sh -c 'echo $HOME').Trim()
$ip = (wsl.exe -d $distro --exec /bin/sh -lc "ip -4 -o addr show eth0 | awk '{print `$4}' | cut -d/ -f1" | Select-Object -First 1) -replace '[^0-9.]', ''
$bin = Join-Path $PSScriptRoot 'bin'
New-Item -ItemType Directory -Force $bin | Out-Null
# The agent runs in the project's own Arch distro.
wsl.exe -d $distro --cd $bin --exec /bin/sh -lc 'cp ~/.local/share/anytux/target-win/x86_64-pc-windows-gnu/release/anytux-host.exe .' | Out-Null
# A key for this start only, which reaches both sides without being on a
# command line.
$key = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32)).ToLower()
$keyFile = "/dev/shm/anytux-test-$PID"
$key | wsl.exe -d $distro --exec /bin/sh -c "umask 077; tr -dc 0-9a-f > $keyFile"
$log = Join-Path $bin 'agent.log'
$agent = Start-Process wsl.exe -PassThru -NoNewWindow -RedirectStandardOutput $log -RedirectStandardError "$log.err" -ArgumentList @(
    '-d', $distro, '--exec', '/bin/sh', '-lc', "`"LD_LIBRARY_PATH=/usr/lib/wsl/lib exec timeout $($Seconds + 30) $wslHome/.local/share/anytux/target/release/anytux-agent --listen ${ip}:47800 --width $Width --height $Height --fps $Fps --bitrate $Bitrate $($Noise ? '--noise' : '') $($H264 ? '--h264' : '') $AgentOptions --key-file $keyFile --once`"")
for ($i = 0; $i -lt 50 -and -not (Select-String -Quiet 'listening' $log -ErrorAction Ignore); $i++) { Start-Sleep -Milliseconds 100 }
$options = @('--connect', "${ip}:47800", '--seconds', $Seconds)
if ($Fullscreen) { $options += '--fullscreen' }
$options += $HostOptions
$key | & "$bin\anytux-host.exe" @options
if (-not $agent.WaitForExit(8000)) { $agent.Kill() }
wsl.exe -d $distro --exec rm -f $keyFile
'--- agent'
Get-Content $log, "$log.err"
