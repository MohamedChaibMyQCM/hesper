<#
.SYNOPSIS
  Collects the Hesper app for Windows in dist\: the app, its licences, the source, and the installer.
.PARAMETER App
  The folder that build.bat made, for example build\pc\out\app.
#>
[CmdletBinding()]
param([Parameter(Mandatory)][string]$App)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$App = Resolve-Path $App
Push-Location $root
try {
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $name = "HesperClient-$version-windows-x64"
    $out = Join-Path $root "dist\$name"
    if (Test-Path $out) { Remove-Item $out -Recurse }
    New-Item -ItemType Directory $out | Out-Null
    Copy-Item (Join-Path $App '*') $out -Recurse
    Copy-Item LICENSE, NOTICE.md, client\windows\install.ps1, installers\window\setup.ps1, 'installers\window\Install Hesper.cmd' $out
    [IO.File]::WriteAllText((Join-Path $out 'VERSION'), $version)
    Copy-Item licences\windows-client.txt (Join-Path $out 'THIRD-PARTY.txt')
    python tools\licences.py check $out
    if ($LASTEXITCODE) { throw 'A part of the app has no licence text.' }
    # GPL-3.0: whoever gets the programs also gets the exact source.
    git archive --format=zip --output (Join-Path $out 'source.zip') HEAD
    if ($LASTEXITCODE) { throw 'The source could not be packed.' }
    Compress-Archive -Path $out -DestinationPath "$out.zip" -Force
    # The same package as one program to double-click.
    & (Join-Path $root 'installers\setup\build.ps1') -Package "$out.zip" -Out (Join-Path $root 'dist\Install Hesper app.exe')
    $line = "$((Get-FileHash "$out.zip" -Algorithm SHA256).Hash.ToLower())  $name.zip"
    [IO.File]::WriteAllText("$out.zip.sha256", "$line`n")
    $line
}
finally { Pop-Location }
