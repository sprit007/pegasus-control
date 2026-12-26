# Embedded Stage 24 connection-only monitor. Fixed exact paired name; no interactive input.
# No pairing changes, GATT discovery/reads/writes, subscriptions, or vendor commands.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$device = $null
try {
if ($PSVersionTable.PSEdition -ne 'Desktop') { throw 'Run this in Windows PowerShell 5.1 (powershell.exe).' }
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Devices.Bluetooth.BluetoothLEDevice,Windows.Devices.Bluetooth,ContentType=WindowsRuntime]
$null = [Windows.Devices.Enumeration.DeviceInformation,Windows.Devices.Enumeration,ContentType=WindowsRuntime]
$null = [Windows.Devices.Enumeration.DeviceInformationCollection,Windows.Devices.Enumeration,ContentType=WindowsRuntime]
$asTask = @([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.IsGenericMethodDefinition -and
    $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})
if ($asTask.Count -ne 1) { throw 'Cannot resolve WinRT async adapter.' }
function Await-Result($Operation, [Type]$ResultType) {
    $task = $asTask[0].MakeGenericMethod($ResultType).Invoke($null, @($Operation))
    if (-not $task.Wait(6000)) { throw 'Windows BLE operation timed out.' }
    return ,($task.GetAwaiter().GetResult())
}

$selector = [Windows.Devices.Bluetooth.BluetoothLEDevice]::GetDeviceSelectorFromPairingState($true)
$devices = Await-Result ([Windows.Devices.Enumeration.DeviceInformation]::FindAllAsync($selector)) ([Windows.Devices.Enumeration.DeviceInformationCollection])
$matches = @($devices | Where-Object { $_.Name -ceq 'Pegasus' })
if ($matches.Count -eq 0) { 'PG24 NOT_PAIRED'; return }
if ($matches.Count -ne 1) { 'PG24 AMBIGUOUS'; return }
$device = Await-Result ([Windows.Devices.Bluetooth.BluetoothLEDevice]::FromIdAsync($matches[0].Id)) ([Windows.Devices.Bluetooth.BluetoothLEDevice])
if ($null -eq $device -or $device.Name -cne 'Pegasus') { throw 'Identity unavailable' }
if ($device.ConnectionStatus.ToString() -ne 'Connected') { 'PG24 NOT_CONNECTED'; return }
 'PG24 CONNECTED'
} catch {
    'PG24 UNAVAILABLE'
} finally {
    if ($null -ne $device) { try { $device.Dispose() } catch {} }
}
