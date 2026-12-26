<#
.SYNOPSIS
  The window behind "Install Hesper.cmd": runs install.ps1 next to it and says how it went.
.DESCRIPTION
  English, French or Arabic, like Windows. Both packages use it. The Hesper app for this PC
  needs an administrator, so Windows asks first; the app to open another PC does not.
.PARAMETER Theme
  dark or light. Left out, it follows Windows.
.PARAMETER Look
  For the tests: called with the window when it opens and when it is done. Windows is not asked then.
#>
[CmdletBinding()]
param([string]$Language = (Get-UICulture).TwoLetterISOLanguageName, [scriptblock]$Look, [ValidateSet('', 'dark', 'light')][string]$Theme = '')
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
$dark = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -ErrorAction SilentlyContinue).AppsUseLightTheme -eq 0
if ($Theme) { $dark = $Theme -eq 'dark' }
function Get-Color([string]$Dark, [string]$Light) { [Drawing.ColorTranslator]::FromHtml($(if ($script:dark) { $Dark } else { $Light })) }
$night = Get-Color '#07080E' '#F4F3F8'; $stem = Get-Color '#ECEEF6' '#131736'; $text = Get-Color '#F1F2F6' '#131736'
$dim = Get-Color '#4A4E63' '#B9BACB'; $onStem = Get-Color '#07080E' '#FFFFFF'

$form = New-Object Windows.Forms.Form -Property @{
    Text = $t.title; ClientSize = '520,330'; StartPosition = 'CenterScreen'; FormBorderStyle = 'FixedDialog'
    MaximizeBox = $false; MinimizeBox = $false; BackColor = $night; ForeColor = $text
    Font = (New-Object Drawing.Font 'Segoe UI', 11); AutoScaleMode = 'Dpi'
}
if ($Language -eq 'ar') { $form.RightToLeft = 'Yes'; $form.RightToLeftLayout = $true }
$exe = Get-ChildItem -LiteralPath $PSScriptRoot -Filter *.exe | Select-Object -First 1
if ($exe) { $form.Icon = [Drawing.Icon]::ExtractAssociatedIcon($exe.FullName) }
if ($dark) {
    # A dark title bar. Windows versions without it keep a light one.
    Add-Type -Namespace Hesper -Name Title -MemberDefinition '[DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr w, int a, ref int v, int s);'
    $form.Add_HandleCreated({ $on = 1; $null = [Hesper.Title]::DwmSetWindowAttribute($form.Handle, 20, [ref]$on, 4) })
}

# The H of the logo, wide enough to join two computers. Its arms reach out while Hesper installs,
# and it lights up when both sides are there.
$script:state = 'reach'; $script:step = 0
$link = New-Object Windows.Forms.PictureBox -Property @{ Location = '32,32'; Size = '456,72'; BackColor = $night }
$link.Add_Paint({
    $g = $_.Graphics; $g.SmoothingMode = 'AntiAlias'
    $w = $link.Width; $h = $link.Height; $side = $h * 0.13; $thin = [Math]::Max(2, $h * 0.05); $r = $h * 0.11
    $brush = New-Object Drawing.SolidBrush $stem; $off = New-Object Drawing.SolidBrush $dim
    # The PC is the first side: the right one in Arabic
    $first = if ($Language -eq 'ar') { $w - $side } else { 0 }
    $g.FillRectangle($(if ($state -eq 'off') { $off } else { $brush }), [single]$first, [single]0, [single]$side, [single]$h)
    $g.FillRectangle($brush, [single]($w - $side - $first), [single]0, [single]$side, [single]$h)
    if ($state -eq 'reach') {
        $arm = ($w - 2 * $side) * (0.25 - 0.15 * [Math]::Cos($step / 22 * [Math]::PI))
        $g.FillRectangle($brush, [single]$side, [single](($h - $thin) / 2), [single]$arm, [single]$thin)
        $g.FillRectangle($brush, [single]($w - $side - $arm), [single](($h - $thin) / 2), [single]$arm, [single]$thin)
    }
    if ($state -ne 'off') {
        $spot = New-Object Drawing.RectangleF ($w / 2 - $r), ($h / 2 - $r), (2 * $r), (2 * $r)
        $star = New-Object Drawing.Drawing2D.LinearGradientBrush $spot, ([Drawing.ColorTranslator]::FromHtml('#F472B6')), ([Drawing.ColorTranslator]::FromHtml('#FB923C')), 45
        $g.FillEllipse($star, $spot); $star.Dispose()
    }
    $brush.Dispose(); $off.Dispose()
})
$label = New-Object Windows.Forms.Label -Property @{ Text = $t.wait; Location = '30,128'; Size = '460,130'; UseMnemonic = $false }
$button = New-Object Windows.Forms.Button -Property @{ Text = $t.close; Location = '368,268'; Size = '120,40'; Visible = $false; FlatStyle = 'Flat' }
$button.FlatAppearance.BorderSize = 0
$button.Add_Paint({
    $g = $_.Graphics; $g.Clear($night); $g.SmoothingMode = 'AntiAlias'
    $d = $button.Height * 0.45; $x = $button.Width - $d - 1; $y = $button.Height - $d - 1
    $path = New-Object Drawing.Drawing2D.GraphicsPath
    $path.AddArc(0, 0, $d, $d, 180, 90); $path.AddArc($x, 0, $d, $d, 270, 90)
    $path.AddArc($x, $y, $d, $d, 0, 90); $path.AddArc(0, $y, $d, $d, 90, 90); $path.CloseFigure()
    $brush = New-Object Drawing.SolidBrush $stem
    $g.FillPath($brush, $path); $brush.Dispose(); $path.Dispose()
    [Windows.Forms.TextRenderer]::DrawText($g, $button.Text, $button.Font, $button.ClientRectangle, $onStem, 'HorizontalCenter, VerticalCenter, SingleLine')
})
$button.Add_Click({ $form.Close() })
$form.Controls.AddRange(@($link, $label, $button))
$form.AcceptButton = $button
$motion = New-Object Windows.Forms.Timer -Property @{ Interval = 60 }
$motion.Add_Tick({ $script:step++; $link.Invalidate() })
# Stands still when animations are off in Windows
if ([Windows.Forms.SystemInformation]::UIEffectsEnabled) { $motion.Start() }

function Show-Result([string]$Text, [bool]$Good) {
    $motion.Stop()
    $script:state = if ($Good) { 'ready' } else { 'off' }
    $link.Invalidate()
    $label.Text = $Text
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
        Show-Result $good $true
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
$motion.Dispose()
