<#
.SYNOPSIS
  Installs Hesper on this PC: the engine and the Hesper app.
.DESCRIPTION
  Run it from the unpacked Hesper folder, in PowerShell as administrator.
  It keeps the paired devices and the settings of an engine that is already installed.
.PARAMETER Remove
  Removes the Hesper app. The engine stays; Windows Settings lists it as "Sunshine".
.PARAMETER Quiet
  For Hesper's own updater, which keeps the packages and starts Hesper itself.
.PARAMETER VirtualScreen
  Only adds a virtual screen, so that you can stream with the lid closed. It
  downloads Virtual Display Driver (MIT licence) from GitHub, and Windows asks
  whether you trust its publisher.
.PARAMETER RemoveVirtualScreen
  Only removes the virtual screen.
#>
[CmdletBinding()]
param([switch]$Remove, [switch]$Quiet, [switch]$VirtualScreen, [switch]$RemoveVirtualScreen)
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

# What runs here gets administrator rights, so other accounts must not be able to
# change it. A new folder directly on a disk can be changed by everyone.
function Test-OthersCanChange([string]$Path, [int64]$Rights) {
    $everyone = 'S-1-1-0', 'S-1-5-4', 'S-1-5-7', 'S-1-5-11', 'S-1-5-32-545', 'S-1-5-32-546'
    foreach ($rule in (Get-Acl -LiteralPath $Path).GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier])) {
        $here = -not ($rule.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly)
        if ($here -and $rule.AccessControlType -eq 'Allow' -and $everyone -contains $rule.IdentityReference.Value -and
            ([int64]$rule.FileSystemRights -band $Rights)) { return $true }
    }
    $false
}
if (-not $Remove) {
    # Take away or take over; and for the package itself also write.
    $take = 0x100D0040L
    $open = Test-OthersCanChange $PSScriptRoot ($take -bor 0x40000006L)
    foreach ($item in Get-ChildItem -LiteralPath $PSScriptRoot -Recurse -Force) {
        $open = $open -or (Test-OthersCanChange $item.FullName ($take -bor 0x40000006L))
    }
    for ($above = Split-Path $PSScriptRoot; $above -and (Split-Path $above); $above = Split-Path $above) {
        $open = $open -or (Test-OthersCanChange $above $take)
    }
    if ($open) {
        throw "Other accounts on this PC can change the files in $PSScriptRoot. Unpack Hesper again in your own Downloads folder, and run it from there."
    }
}

# Windows Installer reports success even when the engine's service could not be made,
# for example while the Services window still holds the old one.
function Repair-Engine([string]$Setup) {
    foreach ($try in 1..3) {
        $service = Get-Service SunshineService -ErrorAction SilentlyContinue
        if ($service -and $service.Status -eq 'Running') { return $true }
        if ($service) { Start-Service SunshineService -ErrorAction SilentlyContinue }
        elseif (Test-Path $Setup) {
            & $Setup | Out-Null
            Set-Service SunshineService -StartupType Automatic -ErrorAction SilentlyContinue
        }
        Start-Sleep 3
    }
    (Get-Service SunshineService -ErrorAction SilentlyContinue).Status -eq 'Running'
}

# The virtual screen. We read the source of this version. Only this exact file is accepted.
$driverUrl = 'https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/26.12.3/VirtualDisplayDriver-x64.Driver.Only.zip'
$driverHash = '9238068c6288e05445381e7bfb111d71e1a554d44f5f9293d5156d181c83c066'
$screenSettings = Join-Path $env:ProgramFiles 'EOSIA\Virtual Screen'

if ($VirtualScreen) {
    $app = Join-Path $PSScriptRoot 'hesper-host.exe'
    if (-not (Test-Path $app)) { throw 'This Hesper folder is incomplete: hesper-host.exe is missing.' }
    # Only administrators can write here, so the file can't change after the check.
    $setup = Join-Path $env:ProgramFiles 'EOSIA\Hesper Screen Setup'
    if (Test-Path $setup) { Remove-Item $setup -Recurse -Force }
    New-Item -ItemType Directory -Force $setup | Out-Null
    try {
        $zip = Join-Path $setup 'driver.zip'
        Write-Host 'Downloading the virtual screen.'
        [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest $driverUrl -OutFile $zip -UseBasicParsing
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $driverHash) {
            throw 'The downloaded driver is not the file that Hesper expects. Nothing was installed.'
        }
        Expand-Archive $zip (Join-Path $setup 'driver')
        $inf = @(Get-ChildItem (Join-Path $setup 'driver') -Recurse -Filter MttVDD.inf)
        if ($inf.Count -ne 1) { throw 'The driver was not found in the download. Nothing was installed.' }
        Write-Host 'Windows may now ask whether you trust the publisher of the driver.'
        & $app install-screen $inf[0].FullName
        if ($LASTEXITCODE) { throw 'The virtual screen was not installed.' }
    }
    finally { Remove-Item $setup -Recurse -Force }
    Write-Host 'With the lid closed, Hesper now streams this screen. In Windows, set "closing the lid" to Do nothing while plugged in.'
    return
}
if ($RemoveVirtualScreen) {
    & (Join-Path $PSScriptRoot 'hesper-host.exe') remove-screen
    if ($LASTEXITCODE) { throw 'The virtual screen was not removed.' }
    return
}

Get-Process hesper, hesper-host -ErrorAction SilentlyContinue | Stop-Process -Force

# Shared files (off until you switch them on): only for devices in the Tailscale network.
$rule = 'EOSIA-Hesper-Files'
Get-NetFirewallRule -Name $rule -ErrorAction SilentlyContinue | Remove-NetFirewallRule

if ($Remove) {
    # The virtual screen goes too, if it came from Hesper.
    $app = Join-Path $folder 'hesper-host.exe'
    if ((Test-Path $app) -and ((Get-ItemProperty 'HKLM:\SOFTWARE\MikeTheTech\VirtualDisplayDriver' -ErrorAction SilentlyContinue).VDDPATH -eq $screenSettings)) {
        & $app remove-screen
    }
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
    elseif (-not (Repair-Engine (Join-Path $env:ProgramFiles 'Sunshine\scripts\install-service.bat'))) {
        throw "The engine is installed but does not start. Close the Windows Services window if it is open, restart the PC, then run this again. Your settings and paired devices are kept. Details: $log"
    }
}

Write-Host 'Adding the Hesper app.'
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
