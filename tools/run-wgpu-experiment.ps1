# Launch the alternate GPU build in its own executable directory.
# Does not change machine/user/current-shell environment or production files.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$source = Join-Path $root 'modern\target\release'
$experiment = Join-Path $root 'modern\target-wgpu-3617\release'
$exe = Join-Path $experiment 'pegasus-control-modern.exe'
$running = @(Get-Process -Name 'pegasus-control-modern','pegasus-control-tray','pegasus-tray-diagnostic','pegasus-gpu-baseline','pegasus-control-gui' -ErrorAction SilentlyContinue)
if ($running.Count -ne 0) { throw 'Exit all Pegasus applications and tray icons before starting the renderer experiment.' }
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Build the isolated WGPU executable first.' }
$tray = Join-Path $source 'pegasus-control-tray.exe'
if (-not (Test-Path -LiteralPath $tray -PathType Leaf)) { throw 'The Stage 36.17 native tray component is missing from the production release directory.' }
# Copy the verified stage-matched sidecar. Keep separate settings for the experiment.
Copy-Item -LiteralPath $tray -Destination (Join-Path $experiment 'pegasus-control-tray.exe') -Force
foreach ($name in @('PegasusControl.modern.profiles.txt','PegasusControl.modern.preferences.txt','PegasusControl.modern.draft.txt')) {
    $from = Join-Path $source $name
    $to = Join-Path $experiment $name
    if ((Test-Path -LiteralPath $from -PathType Leaf) -and (-not (Test-Path -LiteralPath $to))) {
        Copy-Item -LiteralPath $from -Destination $to
    }
}
$start = New-Object System.Diagnostics.ProcessStartInfo
$start.FileName = $exe
$start.WorkingDirectory = $experiment
$start.UseShellExecute = $false
$start.EnvironmentVariables['SLINT_BACKEND'] = 'winit-femtovg-wgpu'
$start.EnvironmentVariables['WGPU_BACKEND'] = 'dx12'
$p = [System.Diagnostics.Process]::Start($start)
if ($null -eq $p) { throw 'Could not launch the WGPU build.' }
if ($p.WaitForExit(1500)) { throw "WGPU build exited during launch (code $($p.ExitCode)). Report the output; the production GPU build is unchanged." }
Write-Host "Started isolated WGPU/DX12-requested build (PID $($p.Id))."
Write-Host "Executable: $exe"
