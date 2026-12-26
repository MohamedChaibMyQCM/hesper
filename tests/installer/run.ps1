<#
.SYNOPSIS
  Runs the install window against a pretend install.ps1, off the screen, and saves pictures of it.
  Nothing is installed.
#>
param([string]$Pictures, [string[]]$Languages = @('en', 'fr', 'ar'))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$setup = Join-Path $PSScriptRoot '..\..\installers\window\setup.ps1'
$cases = @(
    ,@('host', "Write-Host 'fine'; Start-Sleep 1", 'host')
    ,@('client', "Write-Host ('x' * 200000)", 'client')
    ,@('host', "Write-Host 'Windows needs a restart to finish the engine.'", 'restart')
    ,@('client', "throw 'Hesper is open. Close it, then try again.'", 'open')
    ,@('client', "throw 'This Hesper folder is incomplete: LICENSE is missing.'", 'missing')
    ,@('host', "throw 'Other accounts on this PC can change the files in here.'", 'others')
    ,@('host', "throw 'The engine is installed but does not start. Close the Windows Services window if it is open, restart the PC, then run this again. Your settings and paired devices are kept. Details: C:\Users\someone\AppData\Local\Temp\hesper-engine-install.log'", 'failed')
)
$bad = 0
foreach ($language in $Languages) {
    foreach ($case in $cases) {
        $folder = Join-Path ([IO.Path]::GetTempPath()) "Hesper it's a test $(Get-Random)"
        New-Item -ItemType Directory $folder | Out-Null
        try {
            Copy-Item $setup $folder
            [IO.File]::WriteAllText("$folder\install.ps1", $case[1])
            if ($case[0] -eq 'host') { [IO.File]::WriteAllBytes("$folder\hesper-host.exe", @()) }
            $seen = @{}
            $look = {
                param($form, $when)
                $form.Location = '-4000,-4000'
                $form.Refresh()
                $text = ($form.Controls | Where-Object { $_ -is [Windows.Forms.Label] }).Text
                $seen[$when] = $text
                if ($Pictures) {
                    $picture = New-Object Drawing.Bitmap $form.Width, $form.Height
                    $form.DrawToBitmap($picture, (New-Object Drawing.Rectangle 0, 0, $form.Width, $form.Height))
                    $picture.Save((Join-Path $Pictures "$language-$($case[2])-$when.png"))
                }
                if ($when -eq 'done') { $form.Close() }
            }.GetNewClosure()
            . "$folder\setup.ps1" -Language $language -Look $look -Theme $(if ($case[0] -eq 'host') { 'dark' } else { 'light' })
            $right = $texts[$language][$case[2]] -and $seen['open'] -eq $texts[$language].wait -and $seen['done'].Contains($texts[$language][$case[2]])
            if (-not $right) { $bad++ }
            "$(if ($right) { 'ok ' } else { 'BAD' }) $language $($case[2])"
        }
        finally { Remove-Item -LiteralPath $folder -Recurse -Force }
    }
}
if ($bad) { throw "$bad cases are wrong." }
