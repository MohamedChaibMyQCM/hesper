<#
.SYNOPSIS
  Installs Hesper on this PC: the engine and the Hesper app.
.DESCRIPTION
  Run it from the unpacked Hesper folder, in PowerShell as administrator.
  It keeps the paired devices and the settings of an existing Sunshine.
.PARAMETER Remove
  Removes the Hesper app. The engine stays; remove "Sunshine" in Windows Settings.
.PARAMETER Quiet
  For Hesper's own updater, which keeps the packages and starts Hesper itself.
#>
[CmdletBinding()]
param([switch]$Remove, [switch]$Quiet)
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:ProgramFiles 'EOSIA\Hesper'
$updates = Join-Path $env:ProgramFiles 'EOSIA\Hesper Updates'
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

# Shared files (off until you switch them on): only for devices in the Tailscale network.
$rule = 'EOSIA-Hesper-Files'
Get-NetFirewallRule -Name $rule -ErrorAction SilentlyContinue | Remove-NetFirewallRule

if ($Remove) {
    foreach ($link in $links.Keys) { if (Test-Path $link) { Remove-Item $link } }
    foreach ($f in $folder, $updates) { if (Test-Path $f) { Remove-Item $f -Recurse -Force } }
    Write-Host 'The Hesper app is removed. Your history is still in %LOCALAPPDATA%\EOSIA\Hesper, and shared files in Downloads\Hesper.'
    return
}

foreach ($file in 'hesper.exe', 'hesper-host.exe', 'LICENSE', 'NOTICE.md', 'THIRD-PARTY.txt', 'VERSION') {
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
New-NetFirewallRule -Name $rule -DisplayName 'Hesper shared files' -Direction Inbound -Action Allow -Profile Any `
    -Program (Join-Path $folder 'hesper-host.exe') -Protocol TCP -LocalPort 47801 `
    -RemoteAddress '100.64.0.0/10', 'fd7a:115c:a1e0::/48' | Out-Null

$shell = New-Object -ComObject WScript.Shell
foreach ($link in $links.GetEnumerator()) {
    $new = $shell.CreateShortcut($link.Key)
    $new.TargetPath = Join-Path $folder 'hesper.exe'
    $new.Arguments = $link.Value
    $new.WorkingDirectory = $folder
    $new.Description = 'Your own computer, from wherever you are.'
    $new.Save()
}

if ($Quiet) { return }

# Keep this package, so that an update that goes wrong can be undone. What the
# updater kept from before belongs to another chain of versions.
# Not when this runs from there: it would remove itself.
if (-not $PSScriptRoot.StartsWith("$updates\", [StringComparison]::OrdinalIgnoreCase)) {
    if (Test-Path $updates) { Remove-Item $updates -Recurse -Force }
    $current = New-Item -ItemType Directory -Force (Join-Path $updates 'current')
    Get-ChildItem $PSScriptRoot | Copy-Item -Destination $current -Recurse
}

& (Join-Path $folder 'hesper-host.exe') doctor
Write-Host "`nHesper is installed. Open it from the Start menu. It also starts when you sign in."
