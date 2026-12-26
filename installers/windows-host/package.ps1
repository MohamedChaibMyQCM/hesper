<#
.SYNOPSIS
  Collects a Hesper release in dist\: the app, the engine, the installer, and the source.
.PARAMETER EngineMsi
  The engine installer made by the engine build. Without it, only the app is packaged.
#>
[CmdletBinding()]
param([string]$EngineMsi)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $root
try {
    cargo build --release --locked -p hesper-host
    if ($LASTEXITCODE) { throw 'The app did not build.' }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $name = "Hesper-$version-windows-x64"
    $out = Join-Path $root "dist\$name"
    if (Test-Path $out) { Remove-Item $out -Recurse }
    New-Item -ItemType Directory $out | Out-Null
    Copy-Item target\release\hesper.exe, target\release\hesper-host.exe, LICENSE, NOTICE.md, installers\windows-host\install.ps1, installers\window\setup.ps1, 'installers\window\Install Hesper.cmd' $out
    # The updater reads it before it trusts a package.
    [IO.File]::WriteAllText((Join-Path $out 'VERSION'), $version)
    Copy-Item licences\host.txt (Join-Path $out 'THIRD-PARTY.txt')
    python tools\licences.py check $out
    if ($LASTEXITCODE) { throw 'A part of the app has no licence text.' }
    if ($EngineMsi) {
        # A build without a version is called 0.0.0-commit, which is not a valid version.
        $open = [Reflection.BindingFlags]::InvokeMethod
        $msi = New-Object -ComObject WindowsInstaller.Installer
        $base = $msi.GetType().InvokeMember('OpenDatabase', $open, $null, $msi, @((Resolve-Path $EngineMsi).Path, 0))
        $view = $base.OpenView("SELECT Value FROM Property WHERE Property='ProductVersion'")
        $view.Execute()
        $engineVersion = $view.Fetch().StringData(1)
        $view.Close()
        if ($engineVersion -notmatch '^\d+\.\d+\.\d+$' -or $engineVersion -eq '0.0.0') {
            throw "The engine has no proper version ($engineVersion). Build it with engine/build.sh."
        }
        Copy-Item $EngineMsi (Join-Path $out 'hesper-engine.msi')
    }
    # GPL-3.0: whoever gets the programs also gets the exact source.
    git archive --format=zip --output (Join-Path $out 'source.zip') HEAD
    if ($LASTEXITCODE) { throw 'The source could not be packed.' }
    Compress-Archive -Path $out -DestinationPath "$out.zip" -Force
    # The same package as one program to double-click.
    & (Join-Path $root 'installers\setup\build.ps1') -Package "$out.zip" -Out (Join-Path $root 'dist\Install Hesper.exe')
    $line = "$((Get-FileHash "$out.zip" -Algorithm SHA256).Hash.ToLower())  $name.zip"
    # Not Out-File: Windows PowerShell would write UTF-16, which sha256sum can't read.
    [IO.File]::WriteAllText("$out.zip.sha256", "$line`n")
    $line
}
finally { Pop-Location }
