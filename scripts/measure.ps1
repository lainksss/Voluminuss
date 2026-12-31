# Run in a separate PowerShell terminal. This observer never launches the mixer.
[CmdletBinding()]
param(
    [ValidateSet('Closed', 'Open', 'Playback')]
    [string]$State = 'Closed',
    [ValidateRange(1,3600)]
    [int]$WarmupSeconds = 60,
    [ValidateRange(1,3600)]
    [int]$DurationSeconds = 300
)
$ErrorActionPreference = 'Stop'
$instances = @(Get-Process -Name voluminuss -ErrorAction SilentlyContinue)
if ($instances.Count -ne 1) { throw 'Start exactly one Voluminuss instance first.' }
$process = $instances[0]
$executable = Get-Item -LiteralPath $process.Path
Write-Host "Keep the mixer in the requested state ($State) during warmup and measurement."
Start-Sleep -Seconds $WarmupSeconds
$process.Refresh()
$startCpu = $process.TotalProcessorTime
$clock = [Diagnostics.Stopwatch]::StartNew()
$privateBytes = do {
    if ($process.HasExited) { throw 'Voluminuss exited during measurement.' }
    $sample = Get-CimInstance -ClassName Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
    if ($null -eq $sample.WorkingSetPrivate -or $process.HasExited) {
        throw 'Private working set unavailable. Verify Windows performance counters and the process ID.'
    }
    $sample.WorkingSetPrivate
    $remaining = $DurationSeconds * 1000 - $clock.ElapsedMilliseconds
    if ($remaining -le 0) { break }
    Start-Sleep -Milliseconds ([int][Math]::Min(30000L, $remaining))
} while ($true)
$process.Refresh()
$cpu = $process.TotalProcessorTime - $startCpu
$elapsed = $clock.Elapsed.TotalSeconds
$summary = $privateBytes | Measure-Object -Minimum -Maximum -Average
[pscustomobject]@{
    State = $State
    ExecutableBytes = $executable.Length
    ElapsedSeconds = [Math]::Round($elapsed, 2)
    ProcessCpuMs = $cpu.TotalMilliseconds
    OneCorePercent = [Math]::Round(100 * $cpu.TotalSeconds / $elapsed, 5)
    Samples = $summary.Count
    MeanPrivateMiB = [Math]::Round($summary.Average / 1MB, 3)
    MinPrivateMiB = [Math]::Round($summary.Minimum / 1MB, 3)
    MaxPrivateMiB = [Math]::Round($summary.Maximum / 1MB, 3)
}
