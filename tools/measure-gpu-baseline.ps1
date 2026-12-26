# Read-only process measurement; does not modify applications or mouse settings.
$ErrorActionPreference = 'Stop'
$processes = @(Get-Process -Name 'pegasus-gpu-baseline' -ErrorAction SilentlyContinue)
if ($processes.Count -ne 1) { throw 'Launch exactly one Pegasus GPU baseline window first.' }
$p = $processes[0]
$id = $p.Id
Write-Host 'Keep the GPU baseline window visible and idle for 15 seconds.'
$start = Get-Date
$cpuStart = $p.CPU
$working = @()
$private = @()
for ($i=0; $i -lt 15; $i++) {
    Start-Sleep -Seconds 1
    $p = Get-Process -Id $id
    $working += $p.WorkingSet64 / 1MB
    $private += $p.PrivateMemorySize64 / 1MB
}
$elapsed = ((Get-Date) - $start).TotalSeconds
[PSCustomObject]@{
    ProcessId = $id
    WorkingSetMiB = [math]::Round(($working | Measure-Object -Average).Average, 2)
    PrivateCommitMiB = [math]::Round(($private | Measure-Object -Average).Average, 2)
    CPUPercentAllLogicalCores = [math]::Round(100 * ($p.CPU - $cpuStart) / ($elapsed * [Environment]::ProcessorCount), 3)
    Samples = $working.Count
} | Format-List
