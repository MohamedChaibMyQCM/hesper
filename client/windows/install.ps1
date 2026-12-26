<#
.SYNOPSIS
  Installs the Hesper app for the current user. No administrator rights needed.
.DESCRIPTION
  Double-click "Install Hesper.cmd" in the unpacked folder. Run it again with a
  newer version to update; your PCs and settings stay.
.PARAMETER Remove
  Removes the app. Windows Settings, Apps does the same. Your PCs and settings stay.
#>
[CmdletBinding()]
param([switch]$Remove, [string]$Key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\EOSIA Hesper Client')
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'Programs\EOSIA\Hesper Client'
$link = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Hesper Client.lnk'
$new = "$folder.new"
$old = "$folder.old"

function Assert-Closed {
    $mine = Join-Path $folder 'HesperClient.exe'
    if (Get-Process HesperClient -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $mine }) {
        throw 'Hesper is open. Close it, then try again.'
    }
}

if ($Remove) {
    Assert-Closed
    Set-Location $env:TEMP
    foreach ($item in $link, $folder, $new, $old) {
        if (Test-Path -LiteralPath $item) { Remove-Item -LiteralPath $item -Recurse -Force }
    }
    if (Test-Path $Key) { Remove-Item $Key -Recurse }
    Write-Host 'The Hesper app is removed. Your PCs and settings are kept, in case you install it again.'
    return
}

foreach ($file in 'HesperClient.exe', 'LICENSE', 'NOTICE.md', 'THIRD-PARTY.txt', 'VERSION') {
    if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot $file))) {
        throw "This Hesper folder is incomplete: $file is missing. Unpack the whole zip first."
    }
}
if ($PSScriptRoot -eq $folder) { throw 'Hesper is already installed here. To update, run this from the new version.' }
Assert-Closed

# Copy first, then swap, so a full disk or a power cut never leaves half an app.
if ((Test-Path -LiteralPath $old) -and -not (Test-Path -LiteralPath $folder)) { Move-Item -LiteralPath $old $folder }
foreach ($item in $new, $old) {
    if (Test-Path -LiteralPath $item) { Remove-Item -LiteralPath $item -Recurse -Force }
}
New-Item -ItemType Directory -Force $new | Out-Null
Get-ChildItem -LiteralPath $PSScriptRoot | Where-Object Name -notin 'source.zip', 'Install Hesper.cmd', 'setup.ps1' |
    Copy-Item -Destination $new -Recurse
if (Test-Path -LiteralPath $folder) { Move-Item -LiteralPath $folder $old }
try { Move-Item -LiteralPath $new $folder }
catch {
    if (Test-Path -LiteralPath $old) { Move-Item -LiteralPath $old $folder }
    throw
}
if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue }

$app = Join-Path $folder 'HesperClient.exe'
New-Item -ItemType Directory -Force (Split-Path $link) | Out-Null
# WScript.Shell, the usual way, fails when the account name is in Arabic.
[IO.File]::WriteAllBytes($link, @())
$menu = (New-Object -ComObject Shell.Application).NameSpace((Split-Path $link))
$shortcut = $menu.ParseName((Split-Path $link -Leaf)).GetLink
$shortcut.Path = $app
$shortcut.WorkingDirectory = $folder
$shortcut.Description = 'Open your own PC from here.'
$shortcut.Save()

$size = (Get-ChildItem -LiteralPath $folder -Recurse -File | Measure-Object Length -Sum).Sum
$entry = @{
    DisplayName     = 'Hesper Client'
    DisplayVersion  = (Get-Content -LiteralPath (Join-Path $folder 'VERSION') -Raw).Trim()
    Publisher       = 'EOSIA'
    DisplayIcon     = $app
    InstallLocation = $folder
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$folder\install.ps1`" -Remove"
}
New-Item $Key -Force | Out-Null
foreach ($name in $entry.Keys) { Set-ItemProperty $Key $name $entry[$name] }
foreach ($name in 'NoModify', 'NoRepair') { Set-ItemProperty $Key $name 1 -Type DWord }
Set-ItemProperty $Key 'EstimatedSize' ([int]($size / 1KB)) -Type DWord
Write-Host 'Hesper is installed. Open "Hesper Client" from the Start menu. You can delete this folder now.'
