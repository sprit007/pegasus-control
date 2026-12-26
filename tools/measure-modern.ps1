param([switch]$Background)
# Read-only process measurement; does not modify applications or mouse settings.
$ErrorActionPreference = 'Stop'
$names = if ($Background) { @('pegasus-control-modern','pegasus-control-tray') } else { @('pegasus-control-modern') }
$processes = @(Get-Process -Name $names -ErrorAction SilentlyContinue)
if ($processes.Count -ne 1) { throw 'Expected exactly one Pegasus process. Wait for a tray transition to finish or launch the app first.' }
$p = $processes[0]
$id = $p.Id
if ($Background) {
    Write-Host 'Keep Pegasus hidden in the notification area for 15 seconds.'
    if ($p.ProcessName -eq 'pegasus-control-modern') { Write-Host 'Measuring retained GUI (unsaved edits or native tray unavailable).' }
    else { Write-Host 'Measuring lightweight native tray process.' }
} else { Write-Host 'Keep the Performance page open, do not interact for 15 seconds.' }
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
    ProcessName = $p.ProcessName
    ProcessId = $id
    WorkingSetMiB = [math]::Round(($working | Measure-Object -Average).Average, 2)
    PrivateCommitMiB = [math]::Round(($private | Measure-Object -Average).Average, 2)
    CPUPercentAllLogicalCores = [math]::Round(100 * ($p.CPU - $cpuStart) / ($elapsed * [Environment]::ProcessorCount), 3)
    Samples = $working.Count
} | Format-List
