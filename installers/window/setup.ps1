<#
.SYNOPSIS
  The window behind "Install Hesper.cmd": runs install.ps1 next to it and says how it went.
.DESCRIPTION
  English, French or Arabic, like Windows. Both packages use it. The Hesper app for this PC
  needs an administrator, so Windows asks first; the app to open another PC does not.
.PARAMETER Look
  For the tests: called with the window when it opens and when it is done. Windows is not asked then.
#>
[CmdletBinding()]
param([string]$Language = (Get-UICulture).TwoLetterISOLanguageName, [scriptblock]$Look)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

$texts = @{
    en = @{
        title = 'Install Hesper'; wait = 'Installing Hesper. This can take a few minutes.'; close = 'Close'
        host = 'Hesper is installed. It opens now, and it starts by itself when you sign in.'
        client = 'Hesper is installed. Open "Hesper Client" from the Start menu.'
        refused = 'Hesper was not installed, because Windows did not get your permission.'
        failed = 'Hesper could not be installed.'
        open = 'Hesper is open. Close it, then try again.'
        missing = 'Some files are missing. Unpack the whole zip first, then try again.'
        others = 'Other accounts on this PC can change these files, which is not safe. Unpack Hesper in your own Downloads folder, then try again.'
        restart = 'Restart the PC to finish.'
    }
    fr = @{
        title = 'Installer Hesper'; wait = 'Installation de Hesper. Cela peut prendre quelques minutes.'; close = 'Fermer'
        host = "Hesper est installé. Il s'ouvre maintenant, puis tout seul à chaque ouverture de session."
        client = 'Hesper est installé. Ouvrez « Hesper Client » depuis le menu Démarrer.'
        refused = "Hesper n'a pas été installé, car Windows n'a pas reçu votre autorisation."
        failed = "Hesper n'a pas pu être installé."
        open = 'Hesper est ouvert. Fermez-le, puis réessayez.'
        missing = "Il manque des fichiers. Extrayez d'abord tout le fichier zip, puis réessayez."
        others = "D'autres comptes de ce PC peuvent modifier ces fichiers, ce qui n'est pas sûr. Extrayez Hesper dans votre propre dossier Téléchargements, puis réessayez."
        restart = 'Redémarrez le PC pour terminer.'
    }
    ar = @{
        title = 'تثبيت Hesper'; wait = 'يجري تثبيت Hesper. قد يستغرق ذلك بضع دقائق.'; close = 'إغلاق'
        host = 'تم تثبيت Hesper. سيُفتح الآن، وسيعمل تلقائيًا عند تسجيل الدخول.'
        client = 'تم تثبيت Hesper. افتح «Hesper Client» من قائمة ابدأ.'
        refused = 'لم يُثبَّت Hesper لأن Windows لم يحصل على إذنك.'
        failed = 'تعذّر تثبيت Hesper.'
        open = 'Hesper مفتوح. أغلقه ثم حاول مجددًا.'
        missing = 'بعض الملفات غير موجودة. فُكّ ضغط ملف zip كاملًا أولًا، ثم حاول مجددًا.'
        others = 'يمكن لحسابات أخرى على هذا الحاسوب تغيير هذه الملفات، وهذا غير آمن. فُكّ ضغط Hesper في مجلد التنزيلات الخاص بك، ثم حاول مجددًا.'
        restart = 'أعد تشغيل الحاسوب لإكمال التثبيت.'
    }
}
if (-not $texts.ContainsKey($Language)) { $Language = 'en' }
$t = $texts[$Language]
$isHost = Test-Path -LiteralPath (Join-Path $PSScriptRoot 'hesper-host.exe')

$refused = $false
if ($isHost -and -not $Look) {
    $me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        try {
            # Hidden is for PowerShell only. As an option of Start-Process it would hide our window too.
            Start-Process powershell.exe -Verb RunAs -ArgumentList (
                "-WindowStyle Hidden -NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Language $Language")
            return
        }
        catch { $refused = $true }
    }
}

[Windows.Forms.Application]::EnableVisualStyles()
$form = New-Object Windows.Forms.Form -Property @{
    Text = $t.title; ClientSize = '460,240'; StartPosition = 'CenterScreen'; FormBorderStyle = 'FixedDialog'
    MaximizeBox = $false; MinimizeBox = $false; BackColor = 'White'; Font = (New-Object Drawing.Font 'Segoe UI', 10)
    AutoScaleMode = 'Dpi'
}
if ($Language -eq 'ar') { $form.RightToLeft = 'Yes'; $form.RightToLeftLayout = $true }
$exe = Get-ChildItem -LiteralPath $PSScriptRoot -Filter *.exe | Select-Object -First 1
if ($exe) { $form.Icon = [Drawing.Icon]::ExtractAssociatedIcon($exe.FullName) }
$label = New-Object Windows.Forms.Label -Property @{ Text = $t.wait; Location = '24,24'; Size = '412,150' }
$bar = New-Object Windows.Forms.ProgressBar -Property @{ Style = 'Marquee'; Location = '24,190'; Size = '412,8' }
$button = New-Object Windows.Forms.Button -Property @{ Text = $t.close; Location = '336,192'; Size = '100,32'; Visible = $false }
$button.Add_Click({ $form.Close() })
$form.Controls.AddRange(@($label, $bar, $button))
$form.AcceptButton = $button

function Show-Result([string]$Text) {
    $label.Text = $Text
    $bar.Visible = $false
    $button.Visible = $true
    $null = $button.Focus()
}

$script:child = $null
$script:done = $false
$timer = New-Object Windows.Forms.Timer -Property @{ Interval = 200 }
$timer.Add_Tick({
    if (-not $child.HasExited) { return }
    $timer.Stop()
    $script:done = $true
    $said = $output.Result
    $why = $problem.Result.Trim()
    if ($child.ExitCode -eq 0) {
        $good = if ($isHost) { $t.host } else { $t.client }
        if ($said -match 'needs a restart') { $good += "`n`n" + $t.restart }
        Show-Result $good
        # Through Explorer, so that Hesper does not get the administrator rights of this window.
        if ($isHost -and -not $Look) { explorer.exe (Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Hesper.lnk') }
    }
    elseif ($why -match '^Hesper is open') { Show-Result $t.open }
    elseif ($why -match 'folder is incomplete') { Show-Result $t.missing }
    elseif ($why -match '^Other accounts') { Show-Result $t.others }
    else { Show-Result ($t.failed + "`n`n" + $why) }
    if ($Look) { & $Look $form 'done' }
})
# Stopping halfway could leave half an installation.
$form.Add_FormClosing({ if ($child -and -not $done) { $_.Cancel = $true } })
$form.Add_Shown({
    $form.Activate()
    if ($Look) { & $Look $form 'open' }
    if ($refused) { Show-Result $t.refused; return }
    $start = New-Object Diagnostics.ProcessStartInfo -Property @{
        FileName = Join-Path $PSHOME 'powershell.exe'; UseShellExecute = $false; CreateNoWindow = $true
        RedirectStandardOutput = $true; RedirectStandardError = $true
        Arguments = '-NoProfile -ExecutionPolicy Bypass -Command "try { & $env:HESPER_INSTALL } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }; exit 0"'
    }
    $start.EnvironmentVariables['HESPER_INSTALL'] = Join-Path $PSScriptRoot 'install.ps1'
    $script:child = [Diagnostics.Process]::Start($start)
    $script:output = $child.StandardOutput.ReadToEndAsync()
    $script:problem = $child.StandardError.ReadToEndAsync()
    $timer.Start()
})
$null = $form.ShowDialog()
