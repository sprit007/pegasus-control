# Windows PowerShell 5.1 only. Standard BLE discovery and uncached read only.
# No pairing changes, characteristic writes, subscriptions, or vendor commands.
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSEdition -ne 'Desktop') { throw 'Run this in Windows PowerShell 5.1 (powershell.exe).' }
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Devices.Bluetooth.BluetoothLEDevice,Windows.Devices.Bluetooth,ContentType=WindowsRuntime]
$null = [Windows.Devices.Bluetooth.BluetoothCacheMode,Windows.Devices.Bluetooth,ContentType=WindowsRuntime]
$null = [Windows.Devices.Enumeration.DeviceInformation,Windows.Devices.Enumeration,ContentType=WindowsRuntime]
$null = [Windows.Devices.Enumeration.DeviceInformationCollection,Windows.Devices.Enumeration,ContentType=WindowsRuntime]
$null = [Windows.Devices.Bluetooth.GenericAttributeProfile.GattDeviceServicesResult,Windows.Devices.Bluetooth,ContentType=WindowsRuntime]
$null = [Windows.Devices.Bluetooth.GenericAttributeProfile.GattCharacteristicsResult,Windows.Devices.Bluetooth,ContentType=WindowsRuntime]
$null = [Windows.Devices.Bluetooth.GenericAttributeProfile.GattReadResult,Windows.Devices.Bluetooth,ContentType=WindowsRuntime]
$null = [Windows.Storage.Streams.DataReader,Windows.Storage.Streams,ContentType=WindowsRuntime]
$asTask = @([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.IsGenericMethodDefinition -and
    $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})
if ($asTask.Count -ne 1) { throw 'Cannot resolve WinRT async adapter.' }
function Await-Result($Operation, [Type]$ResultType) {
    $task = $asTask[0].MakeGenericMethod($ResultType).Invoke($null, @($Operation))
    if (-not $task.Wait(45000)) { throw 'Windows BLE operation timed out; no cached fallback.' }
    return ,($task.GetAwaiter().GetResult())
}
$uncached = [Windows.Devices.Bluetooth.BluetoothCacheMode]::Uncached
$bas = [Guid]'0000180f-0000-1000-8000-00805f9b34fb'
$level = [Guid]'00002a19-0000-1000-8000-00805f9b34fb'
Write-Host 'Turn Pegasus to Bluetooth and connect it normally in Windows before running.'
$selector = [Windows.Devices.Bluetooth.BluetoothLEDevice]::GetDeviceSelectorFromPairingState($true)
$devices = Await-Result ([Windows.Devices.Enumeration.DeviceInformation]::FindAllAsync($selector)) ([Windows.Devices.Enumeration.DeviceInformationCollection])
if ($devices.Count -eq 0) { throw 'No paired BLE devices found.' }
for ($i=0; $i -lt $devices.Count; $i++) { Write-Host "[$i] $($devices[$i].Name)" }
$choice = Read-Host 'Enter the number of your Pegasus mouse only (Enter to cancel)'
if ($choice -notmatch '^\d+$') { Write-Host 'Cancelled.'; return }
$index = 0
if (-not [int]::TryParse($choice,[ref]$index) -or $index -ge $devices.Count) { throw 'Invalid number.' }
if ((Read-Host "Confirm $($devices[$index].Name) is the Pegasus mouse (type YES)") -cne 'YES') { return }
$device = $null
$services = @()
try {
    $device = Await-Result ([Windows.Devices.Bluetooth.BluetoothLEDevice]::FromIdAsync($devices[$index].Id)) ([Windows.Devices.Bluetooth.BluetoothLEDevice])
    if ($null -eq $device) { throw 'Cannot open selected BLE device.' }
    $result = Await-Result ($device.GetGattServicesAsync($uncached)) ([Windows.Devices.Bluetooth.GenericAttributeProfile.GattDeviceServicesResult])
    if ($result.Status.ToString() -ne 'Success') { throw "Uncached discovery failed: $($result.Status)" }
    foreach ($service in $result.Services) { $services += $service }
    Write-Output "Device: $($device.Name) | status=$($device.ConnectionStatus)"
    foreach ($service in $services) { Write-Output "Service UUID: $($service.Uuid)" }
    # Metadata-only discovery; do not read private values or write anything.
    foreach ($service in $services) {
        Write-Output "SERVICE: $($service.Uuid)"
        $metadata = Await-Result ($service.GetCharacteristicsAsync($uncached)) ([Windows.Devices.Bluetooth.GenericAttributeProfile.GattCharacteristicsResult])
        Write-Output "Discovery status: $($metadata.Status)"
        if ($metadata.Status.ToString() -eq "Success") {
            foreach ($c in $metadata.Characteristics) {
                Write-Output "  UUID=$($c.Uuid) | Handle=$($c.AttributeHandle) | Properties=$($c.CharacteristicProperties)"
            }
        }
    }
} finally {
    foreach ($service in $services) { $service.Dispose() }
    if ($null -ne $device) { $device.Dispose() }
}
