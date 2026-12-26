# Run during recording in Windows PowerShell. No elevation required.
param([ValidateRange(5,3600)][int]$Seconds=30)
$ErrorActionPreference='Stop'
$owners = @(Get-Process -Name Frame -ErrorAction SilentlyContinue)
if ($owners.Count -ne 1) {throw 'Start exactly one Frame.exe and begin recording first.'}
$owner = $owners[0].Id
$children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $owner AND Name = 'ffmpeg.exe'")
if (!$children.Count) {throw 'No FFmpeg child found. Start recording first.'}
$ids = @($owner) + @($children | ForEach-Object { [int]$_.ProcessId })
function Get-FrameSample {
    $items = @(Get-Process -Id $ids)
    [pscustomobject]@{
        CpuSeconds = ($items | Measure-Object CPU -Sum).Sum
        WorkingMiB = ($items | Measure-Object WorkingSet64 -Sum).Sum / 1MB
        PrivateMiB = ($items | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
    }
}
$previous = Get-FrameSample
$timer = [Diagnostics.Stopwatch]::StartNew()
$last = 0.0
$rows = foreach ($i in 1..$Seconds) {
    Start-Sleep -Seconds 1
    $current = Get-FrameSample
    $now = $timer.Elapsed.TotalSeconds
    [pscustomobject]@{
        CPUpercent = 100.0 * ($current.CpuSeconds - $previous.CpuSeconds) / (($now-$last) * [Environment]::ProcessorCount)
        WorkingMiB = $current.WorkingMiB
        PrivateMiB = $current.PrivateMiB
    }
    $previous = $current
    $last = $now
}
foreach ($field in 'CPUpercent','WorkingMiB','PrivateMiB') {
    $summary = $rows | Measure-Object -Property $field -Average -Maximum
    '{0}: mean {1:N2}, peak {2:N2}' -f $field,$summary.Average,$summary.Maximum
}
