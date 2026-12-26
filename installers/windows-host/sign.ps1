<#
.SYNOPSIS
  Signs a Hesper package, so that installed copies accept it as an update.
.DESCRIPTION
  Needs rsign: cargo install rsign2 --locked
  See docs\RELEASING.md.
.PARAMETER NewKey
  Makes the release key. Do this once. rsign asks for a password.
.PARAMETER Key
  The secret key. Keep it out of the repository, with a copy in a safe place.
.PARAMETER PublicKey
  The public half, which is built into Hesper.
.PARAMETER NoPassword
  Only for throwaway keys in tests.
#>
[CmdletBinding()]
param(
    [switch]$NewKey,
    [string]$Key = (Join-Path $env:USERPROFILE 'hesper-release.key'),
    [string]$PublicKey,
    [string]$Rsign = 'rsign',
    [switch]$NoPassword
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
if (-not $PublicKey) { $PublicKey = Join-Path $root 'crates\hesper-update\hesper.pub' }
$quiet = @(if ($NoPassword) { '-W' })

if ($NewKey) {
    if (Test-Path $Key) { throw "There is a key already: $Key. Installed copies trust only that one." }
    if ((Test-Path $PublicKey) -and (Get-Item $PublicKey).Length) { throw "Hesper has a public key already: $PublicKey" }
    # rsign does not write over the empty file. -E: the kind that Hesper can check.
    & $Rsign generate -E -f @quiet -p $PublicKey -s $Key
    if ($LASTEXITCODE) { throw 'The key could not be made.' }
    Write-Host "Keep $Key and its password safe. Without them there are no more updates."
    Write-Host "Commit $PublicKey, then build the package again."
    return
}

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$package = Join-Path $root "dist\Hesper-$version-windows-x64.zip"
if (-not (Test-Path $package)) { throw "Build the package first: $package" }
$to = Join-Path $root 'dist\release'
New-Item -ItemType Directory -Force $to | Out-Null
# The name stays the same for all versions, so that Hesper finds the newest.
$file = Join-Path $to 'hesper-windows-x64.zip'
Copy-Item $package $file -Force
if (Test-Path "$file.minisig") { Remove-Item "$file.minisig" }
& $Rsign sign @quiet -s $Key -t "hesper-windows-x64 $version" $file
if ($LASTEXITCODE) { throw 'The package was not signed.' }
& $Rsign verify -p $PublicKey $file
if ($LASTEXITCODE) { throw 'The key in Hesper does not fit this signature. Do not publish it.' }
Write-Host "Ready: $file and $file.minisig"
