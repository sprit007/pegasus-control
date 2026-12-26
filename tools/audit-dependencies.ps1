[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$version = '0.36.19'
. (Join-Path $PSScriptRoot 'dependency-notices.ps1')
$metadata = @()
foreach ($manifest in @((Join-Path $root 'Cargo.toml'),(Join-Path $root 'modern\Cargo.toml'))) {
    $raw = & cargo metadata --locked --format-version 1 --filter-platform $target --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "Cargo metadata failed for $manifest." }
    $metadata += (($raw -join "`n") | ConvertFrom-Json)
}
$dist = Join-Path $root 'dist'
$null = New-Item -ItemType Directory -Path $dist -Force
$dest = Join-Path $dist ("dependency-audit-" + [guid]::NewGuid().ToString('N').Substring(0,8))
$null = New-Item -ItemType Directory -Path $dest
$notice = Join-Path $dest 'THIRD-PARTY'
$null = New-Item -ItemType Directory -Path $notice
Export-DependencyNotices -Metadata $metadata -NoticeDirectory $notice -Version $version -Target $target
Copy-Item -LiteralPath (Join-Path $root 'modern\ui\icons\LICENSE') -Destination (Join-Path $notice 'Lucide-Feather-LICENSE.txt')
# Separate enabled normal/build feature graphs from the conservative metadata inventory.
foreach ($component in @('core','modern')) {
    $manifest = if ($component -eq 'core') { Join-Path $root 'Cargo.toml' } else { Join-Path $root 'modern\Cargo.toml' }
    $tree = & cargo tree --locked --target $target --edges normal,build --prefix none --format '{p} | {l}' --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "Cargo tree failed for $component" }
    $tree | ForEach-Object { $_ -replace [regex]::Escape($root), '<project>' } | Set-Content -LiteralPath (Join-Path $dest "$component-dependency-tree.txt") -Encoding UTF8
}
$zip = "$dest.zip"
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($dest,$zip,[System.IO.Compression.CompressionLevel]::Optimal,$false)
Write-Host "Audit ZIP: $zip"
