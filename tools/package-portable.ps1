[CmdletBinding()]
param([string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $root 'dist'
}
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
$running = @(Get-Process -Name 'pegasus-control-modern','pegasus-control-tray','pegasus-control-gui','pegasus-tray-diagnostic','pegasus-gpu-baseline' -ErrorAction SilentlyContinue)
if ($running.Count -ne 0) { throw 'Exit Pegasus Control completely, including its tray icon, before packaging.' }
$rustVersion = @(& rustc -vV)
if ($LASTEXITCODE -ne 0) { throw 'Rust is unavailable.' }
$hostLine = @($rustVersion | Where-Object { $_ -like 'host:*' })
if ($hostLine.Count -ne 1) { throw 'Cannot determine Rust host target.' }
$target = ($hostLine[0] -replace '^host:\s*','').Trim()
if ($target -notmatch '^x86_64-pc-windows-(msvc|gnu|gnullvm)$') { throw "Expected a Windows x64 Rust host; found $target." }

function Get-CargoMetadata([string]$Manifest) {
    $raw = & cargo metadata --locked --format-version 1 --filter-platform $target --manifest-path $Manifest
    if ($LASTEXITCODE -ne 0) { throw "Cargo metadata failed for $Manifest. Resolve Cargo errors before packaging." }
    return (($raw -join "`n") | ConvertFrom-Json)
}
function Build-Binary([string]$Manifest,[string]$Name) {
    Write-Host "Building $Name..."
    $lines = @(& cargo build --release --locked --manifest-path $Manifest --bin $Name --message-format=json-render-diagnostics)
    $status = $LASTEXITCODE
    $executables = @()
    foreach ($line in $lines) {
        try { $item = $line | ConvertFrom-Json -ErrorAction Stop }
        catch { Write-Host $line; continue }
        if ($item.reason -eq 'compiler-message') {
            if ($item.message.rendered) { Write-Host $item.message.rendered }
        }
        if ($item.reason -eq 'compiler-artifact' -and $item.target.name -eq $Name -and ($item.target.kind -contains 'bin')) {
            if ($item.executable) { $executables += [string]$item.executable }
        }
    }
    if ($status -ne 0) { throw "Build failed for $Name; no portable package created." }
    $executables = @($executables | Select-Object -Unique)
    if ($executables.Count -ne 1 -or -not (Test-Path -LiteralPath $executables[0] -PathType Leaf)) {
        throw "Could not locate the newly built $Name executable."
    }
    return $executables[0]
}
function Assert-X64Pe([string]$Path) {
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $r = [System.IO.BinaryReader]::new($stream)
        if ($stream.Length -lt 64 -or $r.ReadUInt16() -ne 0x5a4d) { throw "Invalid executable: $Path" }
        $stream.Position = 60
        $offset = $r.ReadUInt32()
        if ($offset -gt ($stream.Length - 6)) { throw "Invalid PE header: $Path" }
        $stream.Position = $offset
        if ($r.ReadUInt32() -ne 0x4550 -or $r.ReadUInt16() -ne 0x8664) { throw "Not a Windows x64 PE executable: $Path" }
    } finally { $stream.Dispose() }
}
$rootManifest = Join-Path $root 'Cargo.toml'
$modernManifest = Join-Path $root 'modern\Cargo.toml'
$rootMeta = Get-CargoMetadata $rootManifest
$modernMeta = Get-CargoMetadata $modernManifest
$modernPkg = @($modernMeta.packages | Where-Object { $_.name -eq 'pegasus-control-modern' -and $_.id -eq $modernMeta.resolve.root })
if ($modernPkg.Count -ne 1) { throw 'Unable to identify release version.' }
$version = [string]$modernPkg[0].version
if ($version -ne '1.0.0') { throw "This packaging script is prepared for Pegasus Control 1.0.0, not $version." }
$corePkg = @($rootMeta.packages | Where-Object { $_.name -eq 'pegasus-control' -and $_.id -eq $rootMeta.resolve.root })
if ($corePkg.Count -ne 1 -or [string]$corePkg[0].version -ne $version) { throw 'Core and GUI release versions differ.' }

# Check that the verified late tray-DPI hotfix is present before building.
$nativeSource = Get-Content -LiteralPath (Join-Path $root 'src\bin\pegasus-control-tray.rs') -Raw
if (-not $nativeSource.Contains('SetProcessDpiAwarenessContext(per_monitor_v2)')) {
    throw 'The tray DPI hotfix is missing. Apply it before packaging.'
}
$trayExe = Build-Binary $rootManifest 'pegasus-control-tray'
$guiExe = Build-Binary $modernManifest 'pegasus-control-modern'
Assert-X64Pe $trayExe
Assert-X64Pe $guiExe

# Always use a fresh folder; never remove an old portable installation/profile.
$null = New-Item -ItemType Directory -Path $OutputDirectory -Force
$name = "PegasusControl-$version-Windows-x64-portable"
$stage = Join-Path $OutputDirectory $name
$zip = "$stage.zip"
if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $zip)) {
    $suffix = [Guid]::NewGuid().ToString('N').Substring(0,8)
    $stage = Join-Path $OutputDirectory "$name-$suffix"
    $zip = "$stage.zip"
}
$null = New-Item -ItemType Directory -Path $stage
$noticeDir = Join-Path $stage 'THIRD-PARTY'
$null = New-Item -ItemType Directory -Path $noticeDir
# Explicit allowlist. Never copy the build directory or user-owned data.
Copy-Item -LiteralPath $guiExe -Destination (Join-Path $stage 'pegasus-control-modern.exe')
Copy-Item -LiteralPath $trayExe -Destination (Join-Path $stage 'pegasus-control-tray.exe')
Copy-Item -LiteralPath (Join-Path $root 'release\PORTABLE-README.txt') -Destination (Join-Path $stage 'README.txt')
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt')
Copy-Item -LiteralPath (Join-Path $root 'COPYRIGHT.md') -Destination (Join-Path $stage 'COPYRIGHT.txt')
Copy-Item -LiteralPath (Join-Path $root 'release\SOURCE.txt') -Destination (Join-Path $stage 'SOURCE.txt')
Copy-Item -LiteralPath (Join-Path $root 'modern\ui\icons\LICENSE') -Destination (Join-Path $noticeDir 'Lucide-Feather-LICENSE.txt')

. (Join-Path $PSScriptRoot "dependency-notices.ps1")
Export-DependencyNotices -Metadata @($rootMeta,$modernMeta) -NoticeDirectory $noticeDir -Version $version -Target $target
$hashes = foreach ($exe in @('pegasus-control-modern.exe','pegasus-control-tray.exe')) {
    $hash = Get-FileHash -LiteralPath (Join-Path $stage $exe) -Algorithm SHA256
    "$($hash.Hash.ToLowerInvariant())  $exe"
}
$hashes | Set-Content -LiteralPath (Join-Path $stage 'SHA256SUMS.txt') -Encoding ASCII

# Package exactly this fresh stage directory, not the development tree.
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage,$zip,[System.IO.Compression.CompressionLevel]::Optimal,$false)
$archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
try {
    $entries = @($archive.Entries | ForEach-Object { $_.FullName.Replace('\','/') })
    foreach ($required in @('pegasus-control-modern.exe','pegasus-control-tray.exe','README.txt','LICENSE.txt','COPYRIGHT.txt','SOURCE.txt','SHA256SUMS.txt','THIRD-PARTY/DEPENDENCIES.txt','THIRD-PARTY/Lucide-Feather-LICENSE.txt','THIRD-PARTY/hidapi-2.6.7/etc/hidapi/LICENSE.txt','THIRD-PARTY/hidapi-2.6.7/etc/hidapi/LICENSE-bsd.txt','THIRD-PARTY/hidapi-2.6.7/etc/hidapi/LICENSE-gpl3.txt','THIRD-PARTY/hidapi-2.6.7/etc/hidapi/LICENSE-orig.txt','THIRD-PARTY/tracing-core-0.1.37/src/spin/LICENSE','THIRD-PARTY/i-slint-common-1.16.1/sharedfontique/Inter-VariableFont.ttf.license','THIRD-PARTY/i-slint-common-1.16.1/upstream/Inter-OFL-1.1.txt')) {
        if ($entries -notcontains $required) { throw "Missing required portable ZIP entry: $required" }
    }
    $unexpected = @($entries | Where-Object { $_ -notin @('pegasus-control-modern.exe','pegasus-control-tray.exe','README.txt','LICENSE.txt','COPYRIGHT.txt','SOURCE.txt','SHA256SUMS.txt') -and -not $_.StartsWith('THIRD-PARTY/') })
    if ($unexpected.Count -gt 0) { throw 'Unexpected entry in portable ZIP.' }
} finally { $archive.Dispose() }
Write-Host ''
Write-Host 'Portable package created. No installer or personal settings included.'
Write-Host "Ready-to-run folder: $stage"
Write-Host "ZIP: $zip"
Write-Host "SHA256: $((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash)"
