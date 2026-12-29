<#
.SYNOPSIS
  Makes one installer program out of a finished package.
.DESCRIPTION
  Uses the C# compiler that is part of Windows, and nothing else. Both package.ps1 scripts call it.
.PARAMETER Package
  The zip that package.ps1 made. Everything in it is carried inside the program.
.PARAMETER Test
  Also compiles this file, and starts there instead: see tests\installer.
#>
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Package, [Parameter(Mandatory)][string]$Out, [string]$Test)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$logo = Join-Path $here '..\..\logo\svg'
$Package = (Resolve-Path -LiteralPath $Package).Path
$net = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
Add-Type -AssemblyName System.IO.Compression
$file = [IO.File]::OpenRead($Package)
try {
    $zip = New-Object IO.Compression.ZipArchive $file
    $entry = $zip.Entries | Where-Object { $_.FullName -match '^[^\\/]+[\\/]VERSION$' }
    if (-not $entry) { throw "$Package is not a Hesper package." }
    $reader = New-Object IO.StreamReader $entry.Open()
    $version = $reader.ReadToEnd().Trim()
    $reader.Dispose()
    $isHost = [bool]($zip.Entries | Where-Object { $_.FullName -match '[\\/]hesper-host\.exe$' })
}
finally { $file.Dispose() }

$work = Join-Path ([IO.Path]::GetTempPath()) "hesper-setup-build-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory $work | Out-Null
try {
    # WPF looks for fonts in a resource file named after the program.
    $fonts = Join-Path $work 'HesperSetup.g.resources'
    $writer = New-Object Resources.ResourceWriter $fonts
    foreach ($font in Get-ChildItem (Join-Path $here 'fonts') -Filter *.ttf) {
        $writer.AddResource("fonts/$($font.Name.ToLower())", (New-Object IO.MemoryStream (, [IO.File]::ReadAllBytes($font.FullName))))
    }
    $writer.Close()
    $about = Join-Path $work 'About.cs'
    $name = if ($isHost) { 'Install Hesper' } else { 'Install the Hesper app' }
    [IO.File]::WriteAllText($about, @"
using System.Reflection;
[assembly: AssemblyTitle("$name")]
[assembly: AssemblyProduct("EOSIA Hesper")]
[assembly: AssemblyCompany("EOSIA")]
[assembly: AssemblyCopyright("GPL-3.0")]
[assembly: AssemblyVersion("$version.0")]
[assembly: AssemblyInformationalVersion("$version")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]
"@)
    $say = @('/nologo', '/optimize+', '/platform:x64', "/out:`"$work\HesperSetup.exe`"", "/win32icon:`"$here\hesper.ico`"", "/win32manifest:`"$here\app.manifest`"",
        "/lib:`"$net`",`"$net\WPF`"", '/codepage:65001', "/resource:`"$fonts`",HesperSetup.g.resources", "/resource:`"$Package`",package.zip", "/resource:`"$here\Window.xaml`",Window.xaml", "/resource:`"$here\fonts\OFL.txt`",OFL.txt",
        "/resource:`"$logo\hesper-wordmark-light.svg`",logo-light.svg", "/resource:`"$logo\hesper-wordmark-navy.svg`",logo-navy.svg")
    foreach ($r in 'System', 'System.Core', 'System.Xml', 'System.Xaml', 'System.IO.Compression', 'WindowsBase', 'PresentationCore', 'PresentationFramework') { $say += "/reference:$r.dll" }
    $say += if ($Test) { '/target:exe', '/main:Hesper.Tests', "`"$((Resolve-Path $Test).Path)`"" } else { '/target:winexe', '/main:Hesper.Program' }
    foreach ($f in 'Words.cs', 'Work.cs', 'Link.cs', 'Window.cs') { $say += "`"$(Join-Path $here $f)`"" }
    $say += "`"$about`""
    [IO.File]::WriteAllLines("$work\say.rsp", $say)
    & "$net\csc.exe" /noconfig "@$work\say.rsp"
    if ($LASTEXITCODE) { throw 'The installer did not compile.' }
    Move-Item "$work\HesperSetup.exe" $Out -Force
    "$Out, $([Math]::Round((Get-Item -LiteralPath $Out).Length / 1MB)) MB"
}
finally { Remove-Item $work -Recurse -Force }
