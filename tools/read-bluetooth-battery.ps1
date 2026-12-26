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
    $battery = @($services | Where-Object { $_.Uuid -eq $bas })
    if ($battery.Count -ne 1) { throw "Expected exactly one Battery Service; got $($battery.Count). No value inferred." }
    $chars = Await-Result ($battery[0].GetCharacteristicsForUuidAsync($level,$uncached)) ([Windows.Devices.Bluetooth.GenericAttributeProfile.GattCharacteristicsResult])
    if ($chars.Status.ToString() -ne 'Success') { throw "Battery discovery failed: $($chars.Status)" }
    if ($chars.Characteristics.Count -ne 1) { throw 'Battery Level characteristic absent/ambiguous.' }
    $characteristic = $chars.Characteristics[0]
    if (($characteristic.CharacteristicProperties.value__ -band 2) -eq 0) { throw 'Battery Level not readable.' }
    for ($n=1; $n -le 3; $n++) {
        $reading = Await-Result ($characteristic.ReadValueAsync($uncached)) ([Windows.Devices.Bluetooth.GenericAttributeProfile.GattReadResult])
        if ($reading.Status.ToString() -ne 'Success') { throw "Uncached read failed: $($reading.Status)" }
        if ($device.ConnectionStatus.ToString() -ne 'Connected') { throw 'Not connected; refusing to interpret value.' }
        if ($reading.Value.Length -ne 1) { throw 'Invalid Battery Level length.' }
        $bufferType = [Windows.Storage.Streams.IBuffer,Windows.Storage.Streams,ContentType=WindowsRuntime]; $bytes = [System.Runtime.InteropServices.WindowsRuntime.WindowsRuntimeBufferExtensions].GetMethod("ToArray", [type[]]@($bufferType)).Invoke($null, @($reading.Value))
        if ($bytes.Length -ne 1) { throw "Invalid Battery Level length." }; $percent = $bytes[0]
        if ($percent -gt 100) { throw 'Invalid Battery Level percentage.' }
        Write-Output "UTC=$([DateTime]::UtcNow.ToString('o')) Uncached Bluetooth battery=$percent% Connected"
        if ($n -lt 3) { Start-Sleep -Seconds 3 }
    }
} finally {
    foreach ($service in $services) { $service.Dispose() }
    if ($null -ne $device) { $device.Dispose() }
}
