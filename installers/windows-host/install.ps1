<#
.SYNOPSIS
  Installs Hesper on this PC: the engine and the Hesper app.
.DESCRIPTION
  Run it from the unpacked Hesper folder, in PowerShell as administrator.
  It keeps the paired devices and the settings of an existing Sunshine.
.PARAMETER Remove
  Removes the Hesper app. The engine stays; remove "Sunshine" in Windows Settings.
#>
[CmdletBinding()]
param([switch]$Remove)
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:ProgramFiles 'EOSIA\Hesper'
$menu = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs'
$links = @{
    (Join-Path $menu 'Hesper.lnk')         = ''
    (Join-Path $menu 'Startup\Hesper.lnk') = '--no-open'
}

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Open PowerShell as administrator, then run this again.'
}

Get-Process hesper, hesper-host -ErrorAction SilentlyContinue | Stop-Process -Force

if ($Remove) {
    foreach ($link in $links.Keys) { if (Test-Path $link) { Remove-Item $link } }
    if (Test-Path $folder) { Remove-Item $folder -Recurse }
    Write-Host 'The Hesper app is removed. Your history is still in %LOCALAPPDATA%\EOSIA\Hesper.'
    return
}

foreach ($file in 'hesper.exe', 'hesper-host.exe', 'LICENSE', 'NOTICE.md', 'THIRD-PARTY.txt') {
    if (-not (Test-Path (Join-Path $PSScriptRoot $file))) { throw "This Hesper folder is incomplete: $file is missing." }
}

# The engine. Windows Installer replaces plain Sunshine and keeps its settings.
$engine = Join-Path $PSScriptRoot 'hesper-engine.msi'
if (Test-Path $engine) {
    Write-Host 'Installing the engine. A running stream will stop.'
    $log = Join-Path $env:TEMP 'hesper-engine-install.log'
    $done = Start-Process msiexec -ArgumentList "/i `"$engine`" /qn /norestart /l*v `"$log`"" -Wait -PassThru
    if ($done.ExitCode -notin 0, 3010) { throw "The engine could not be installed (code $($done.ExitCode)). Details: $log" }
    if ($done.ExitCode -eq 3010) { Write-Host 'Windows needs a restart to finish the engine.' }
}

New-Item -ItemType Directory -Force $folder | Out-Null
foreach ($file in 'hesper.exe', 'hesper-host.exe', 'LICENSE', 'NOTICE.md', 'THIRD-PARTY.txt') {
    Copy-Item (Join-Path $PSScriptRoot $file) $folder -Force
}
$shell = New-Object -ComObject WScript.Shell
foreach ($link in $links.GetEnumerator()) {
    $new = $shell.CreateShortcut($link.Key)
    $new.TargetPath = Join-Path $folder 'hesper.exe'
    $new.Arguments = $link.Value
    $new.WorkingDirectory = $folder
    $new.Description = 'Your own computer, from wherever you are.'
    $new.Save()
}

& (Join-Path $folder 'hesper-host.exe') doctor
Write-Host "`nHesper is installed. Open it from the Start menu. It also starts when you sign in."
