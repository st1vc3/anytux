# Lets a Winarny from before the new name replace itself with this Anytux, from
# a small server on this PC, and looks what becomes of its folders and entries.
# For development; -Old is a winarny.exe, such as that of the release 0.1.5.
# Scripts stand in for wsl.exe and the user's folders. The entry of a Winarny
# that is installed here is put back at the end.
param([Parameter(Mandatory)][string]$Old)
$Old = (Resolve-Path $Old).Path; Set-Location (Split-Path $PSScriptRoot)
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class N{
[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string n);[DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr w,int i);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr w,StringBuilder s,int n);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr w,int m,IntPtr a,IntPtr b);}'
function Win($c) { [N]::FindWindow($c, [NullString]::Value) }
function Text($i) { $s = [Text.StringBuilder]::new(99); [void][N]::GetWindowText([N]::GetDlgItem((Win 'anytux-launcher'), $i), $s, 99); "$s" }
function Wait-For($test, $s = 12) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $s) { if (& $test) { return $true }; Start-Sleep -Milliseconds 50 }; $false }
function Press($class, $button) { [void][N]::PostMessage((Win $class), 0x111, $button, 0) }
if (@('winarny-launcher', 'winarny', 'anytux-launcher', 'anytux' | Where-Object { (Win $_) -ne 0 })) { 'It is open; close it first'; exit 1 }
$keys = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall'
if (Test-Path "Registry::$keys\Anytux") { 'Anytux is installed here, and this would remove its entry'; exit 1 }
$d = "$(New-Item -ItemType Directory "$env:TEMP\anytux rename-test $PID")"; $was = $env:LOCALAPPDATA, $env:APPDATA
$had = Test-Path "Registry::$keys\Winarny"; if ($had) { reg.exe export "$keys\Winarny" "$d\kept.reg" /y | Out-Null; if ($LASTEXITCODE) { 'no copy of the entry'; exit 1 } }
$env:LOCALAPPDATA = "$d\Local"; $env:APPDATA = "$d\Roaming"; $local = $env:LOCALAPPDATA; $menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
[void](New-Item -ItemType Directory "$local\Programs\Winarny", "$local\winarny", $menu -Force)
Copy-Item $Old "$local\Programs\Winarny\winarny.exe"; Set-Content "$menu\Winarny.lnk" x; Set-Content "$local\winarny\settings.txt" "fullscreen=false`nfirefox=true"
reg.exe add "$keys\Winarny" /v DisplayName /d Winarny /f | Out-Null
Set-Content "$d\wsl.cmd" "@echo off`r`nif `"%~1`"==`"--version`" echo WSL version: 2.7.14.0`r`nif `"%~1`"==`"--list`" echo winarny-arch`r`nif `"%~1`"==`"-d`" (echo %~2>>`"%~dp0used.txt`"& echo arch=yes& echo encoder=yes& echo missing=& echo user=a)`r`nexit /b 0"
$file = [IO.File]::ReadAllBytes("$PWD\anytux.exe"); $sum = (Get-FileHash .\anytux.exe).Hash; $url = "http://localhost:$(Get-Random -Minimum 20000 -Maximum 40000)"
$http = [Net.HttpListener]::new(); $http.Prefixes.Add("$url/"); $http.Start()
$ps = [PowerShell]::Create().AddScript({ param($http, $file, $sum)
    while ($http.IsListening) {
        try { $c = $http.GetContext() } catch { break }
        $b = if ($c.Request.Url.AbsolutePath -eq '/latest') { [Text.Encoding]::UTF8.GetBytes("{`"tag_name`": `"v7.8.9`", `"assets`": [{`"name`": `"winarny.exe`", `"size`": $($file.Length), `"digest`": `"sha256:$sum`"}]}") } else { $file }
        $c.Response.ContentLength64 = $b.Length; $c.Response.OutputStream.Write($b, 0, $b.Length); $c.Response.Close()
    } }).AddArgument($http).AddArgument($file).AddArgument($sum); [void]$ps.BeginInvoke()
function State { "old: program $(Test-Path "$local\Programs\Winarny"), Start menu $(Test-Path "$menu\Winarny.lnk"), Installed apps $(Test-Path "Registry::$keys\Winarny"), settings $(Test-Path "$local\winarny\settings.txt"); new: program $(Test-Path "$local\Programs\Anytux\anytux.exe"), Start menu $(Test-Path "$menu\Anytux.lnk"), Installed apps $(Test-Path "Registry::$keys\Anytux"), settings $(Test-Path "$local\anytux\settings.txt")" }
function Close-It { [void][N]::PostMessage((Win 'anytux-launcher'), 0x10, 0, 0); [void](Wait-For { -not (Get-Process anytux, winarny -ErrorAction Ignore | Where-Object Path -Like "$d*") }) }
try {
    [void](Start-Process "$local\Programs\Winarny\winarny.exe" -PassThru -ArgumentList '--wsl', "`"$d\wsl.cmd`"", '--releases', $url, '--own-version', '0.0.1')
    "the old one opened: $(Wait-For { (Win 'winarny-launcher') -ne 0 })"; Start-Sleep 3; Press 'winarny-launcher' 23
    "the new one opened: $(Wait-For { (Win 'anytux-launcher') -ne 0 } 20)"; Start-Sleep 1; "its settings: $(Text 10) | $(Text 11)"; State
    Press 'anytux-launcher' 1; "started: $(Wait-For { Test-Path "$menu\Anytux.lnk" })"; Start-Sleep 2; State; Close-It
    [void](Start-Process "$local\Programs\Anytux\anytux.exe" -PassThru -ArgumentList '--wsl', "`"$d\wsl.cmd`"", '--releases', $url)
    [void](Wait-For { (Win 'anytux-launcher') -ne 0 }); Start-Sleep 1; Press 'anytux-launcher' 1; Start-Sleep 2
    'opened from its new place:'; State; Close-It; "Linux used: $(Get-Content "$d\used.txt" | Sort-Object -Unique)"
} finally {
    $http.Close(); $ps.Dispose(); Close-It; $env:LOCALAPPDATA, $env:APPDATA = $was
    Remove-Item "Registry::$keys\Anytux", "Registry::$keys\Winarny" -Recurse -ErrorAction Ignore
    if ($had) { reg.exe import "$d\kept.reg" 2>&1 | Out-Null; "the entry is back: $(Test-Path "Registry::$keys\Winarny")" }
    if (-not $had -or (Test-Path "Registry::$keys\Winarny")) { Remove-Item -LiteralPath $d -Recurse } else { "Your entry is in $d\kept.reg" }
}
