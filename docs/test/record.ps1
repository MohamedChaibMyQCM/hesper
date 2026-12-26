<#  Records a streaming test. Read-only: it changes no setting and sends nothing.
    .\record.ps1 -Name home-1080p -Seconds 300
    Saves results\<name>.csv and prints a short summary. Names and addresses of devices are not saved. #>
param([string]$Name = 'check', [int]$Seconds = 300)
$ErrorActionPreference = 'Stop'
if ($Name -notmatch '^[\w-]+$') { throw 'Use only letters, numbers and - in the name.' }
$dir = Join-Path $PSScriptRoot 'results'; New-Item -ItemType Directory -Force $dir | Out-Null
$file = Join-Path $dir "$Name.csv"
if (Test-Path $file) { throw "results\$Name.csv already exists. Choose another name." }
$ts = @((Get-Command tailscale -ErrorAction SilentlyContinue).Source, "$env:ProgramFiles\Tailscale\tailscale.exe") | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
function Get-StreamPath {
  if (-not $ts) { return 'no-tailscale' }
  try { $s = & $ts status --json | Out-String | ConvertFrom-Json } catch { return 'unknown' }
  if ($s.BackendState -ne 'Running') { return 'not-connected' }
  $p = @($s.Peer.PSObject.Properties | ForEach-Object { $_.Value } | Where-Object { $_.Active })
  if (-not $p) { return 'idle' }
  if ($p | Where-Object { $_.CurAddr }) { 'direct' } else { 'relay' }
}
function ConvertTo-Number($v) { $n = 0.0; if ([double]::TryParse("$v".Trim(), [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$n)) { $n } else { $null } }
$q = 'utilization.gpu,utilization.encoder,encoder.stats.sessionCount,encoder.stats.averageFps,encoder.stats.averageLatency,temperature.gpu,clocks_event_reasons.sw_thermal_slowdown'
$rows = New-Object Collections.ArrayList; $end = (Get-Date).AddSeconds($Seconds)
Write-Host "Recording for $Seconds seconds. Press Ctrl+C to stop without saving."
while ((Get-Date) -lt $end) {
  $v = (& nvidia-smi "--query-gpu=$q" --format=csv,noheader,nounits | Select-Object -First 1) -split ','
  $cpu = (Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime
  [void]$rows.Add([pscustomobject]@{ time = (Get-Date).ToString('HH:mm:ss'); cpu = $cpu; gpu = ConvertTo-Number $v[0]; nvenc = ConvertTo-Number $v[1]; nvenc_sessions = ConvertTo-Number $v[2]; nvenc_fps = ConvertTo-Number $v[3]; nvenc_us = ConvertTo-Number $v[4]; gpu_temp = ConvertTo-Number $v[5]; gpu_hot = "$($v[6])".Trim(); path = Get-StreamPath })
  Start-Sleep -Milliseconds 800
}
$rows | Export-Csv $file -NoTypeInformation -Encoding UTF8
$enc = @($rows | Where-Object { $_.nvenc_sessions -gt 0 })
"Samples: $($rows.Count)   RTX encoding in: $($enc.Count)"
$read = @($enc | Where-Object { $_.nvenc_fps -gt 0 })  # nvidia-smi sometimes returns 0 between two readings
if ($read) { "RTX encoder: {0:N0} fps average, {1:N1} ms average, from {2} readings" -f ($read | Measure-Object nvenc_fps -Average).Average, (($read | Measure-Object nvenc_us -Average).Average / 1000), $read.Count } elseif ($enc) { 'The RTX encoded, but gave no speed readings.' } else { 'The RTX did not encode. If a stream was running, the Intel chip or the CPU did the work.' }
"CPU: {0:N0}% average   GPU: {1:N0}% average   GPU temperature: {2:N0} C highest" -f ($rows | Measure-Object cpu -Average).Average, ($rows | Measure-Object gpu -Average).Average, ($rows | Measure-Object gpu_temp -Maximum).Maximum
"Slowed by heat: $(@($rows | Where-Object { $_.gpu_hot -eq 'Active' }).Count) samples"
"Connection path: " + (($rows | Group-Object path | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ', ')
"Saved: results\$Name.csv"
