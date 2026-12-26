[CmdletBinding()]
param([string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$version = '0.36.19'
if (!$OutputDirectory) { $OutputDirectory = Join-Path $root 'dist' }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
if (!(Test-Path -LiteralPath (Join-Path $root 'LICENSE') -PathType Leaf)) { throw 'Missing project license.' }

# Only package the exact clean, committed source revision. Build binaries from
# that same revision before generating the source archive.
$commit = (& git -C $root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $commit -notmatch '^[0-9a-f]{40}$') { throw 'A committed Git repository is required.' }
$dirty = @(& git -C $root status --porcelain --untracked-files=normal)
if ($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0) { throw 'Commit and review all source changes before creating release source.' }
$tracked = @(& git -C $root ls-files)
if ($LASTEXITCODE -ne 0) { throw 'Cannot list tracked files.' }
$required = @('Cargo.toml','Cargo.lock','modern/Cargo.toml','modern/Cargo.lock','rust-toolchain.toml','LICENSE','COPYRIGHT.md','tools/package-portable.ps1')
foreach ($f in $required) { if ($tracked -notcontains $f) { throw "Missing tracked file: $f" } }
$prohibited = @($tracked | Where-Object {
    $_ -match '(^|/)(target[^/]*|dist|logs|profiles|macros|\.git)(/|$)' -or
    $_ -match '\.(exe|dll|pdb|zip|pcap|pcapng|etl|log)$' -or
    $_ -match '(^|/)PegasusControl\..*\.(txt|bin)$'
})
if ($prohibited.Count) { throw "Review unexpected tracked files: $($prohibited -join ', ')" }

# Resolve the exact enabled normal/build packages of both production manifests.
# Source crates are archived separately from the app and never copied into
# the lightweight portable executable ZIP. Lockfile SHA256 is verified.
$locked = @{}
$active = @{}
$packages = @{}
foreach ($manifest in @((Join-Path $root 'Cargo.toml'),(Join-Path $root 'modern\Cargo.toml'))) {
    $lock = Join-Path (Split-Path -Parent $manifest) 'Cargo.lock'
    $text = Get-Content -LiteralPath $lock -Raw
    foreach ($block in ($text -split '(?m)^\[\[package\]\]\s*$')) {
        $n = [regex]::Match($block,'(?m)^name = "([^"]+)"\s*$')
        $v = [regex]::Match($block,'(?m)^version = "([^"]+)"\s*$')
        $s = [regex]::Match($block,'(?m)^source = "([^"]+)"\s*$')
        $h = [regex]::Match($block,'(?m)^checksum = "([a-f0-9]{64})"\s*$')
        if (!$s.Success) { continue }
        if (!$n.Success -or !$v.Success -or !$h.Success -or $s.Groups[1].Value -ne 'registry+https://github.com/rust-lang/crates.io-index') { throw 'Unsupported or ambiguous dependency source in lockfile.' }
        $key = "$($n.Groups[1].Value)-$($v.Groups[1].Value)"
        if ($locked.ContainsKey($key) -and $locked[$key] -ne $h.Groups[1].Value) { throw "Conflicting lock checksums: $key" }
        $locked[$key] = $h.Groups[1].Value
    }
    $tree = @(& cargo tree --locked --target $target --edges normal,build --prefix none --format '{p}' --manifest-path $manifest)
    if ($LASTEXITCODE -ne 0) { throw "Cargo tree failed: $manifest" }
    foreach ($line in $tree) {
        if ($line -match '^([A-Za-z0-9_-]+) v([0-9][A-Za-z0-9.+-]*)') {
            $active["$($Matches[1])-$($Matches[2])"] = $true
        }
    }
    $raw = & cargo metadata --locked --format-version 1 --filter-platform $target --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "Cargo metadata failed: $manifest" }
    $meta = ($raw -join "`n") | ConvertFrom-Json
    foreach ($p in $meta.packages) {
        if (!$p.source) { continue }
        $key = "$($p.name)-$($p.version)"
        $packages[$key] = $p
    }
}

$null = New-Item -ItemType Directory -Path $OutputDirectory -Force
$name = "PegasusControl-$version-source-$($commit.Substring(0,12))"
$stage = Join-Path $OutputDirectory $name
$zip = "$stage.zip"
if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $zip)) { throw "Source archive path already exists: $stage. Use a fresh output directory." }
$null = New-Item -ItemType Directory -Path $stage
$project = Join-Path $stage 'project'
$temp = Join-Path $stage 'project.zip'
& git -C $root archive --format=zip --output=$temp $commit
if ($LASTEXITCODE -ne 0) { throw 'Git archive failed.' }
Expand-Archive -LiteralPath $temp -DestinationPath $project
Remove-Item -LiteralPath $temp
$crateDir = Join-Path $stage 'crate-sources'
$null = New-Item -ItemType Directory -Path $crateDir
$rows = @()
foreach ($key in @($active.Keys | Sort-Object)) {
    if (!$locked.ContainsKey($key)) {
        if ($key -in @('pegasus-control-0.26.0',"pegasus-control-modern-$version")) { continue }
        throw "Enabled package not accounted for in lockfile: $key"
    }
    if (!$packages.ContainsKey($key)) { throw "Enabled package missing from Cargo metadata: $key" }
    if ($key -notmatch '^[A-Za-z0-9_.+-]+$') { throw "Invalid package name: $key" }
    $p = $packages[$key]
    $packageDir = Split-Path -Parent $p.manifest_path
    $indexDir = Split-Path -Parent $packageDir
    $srcDir = Split-Path -Parent $indexDir
    $registryDir = Split-Path -Parent $srcDir
    if ((Split-Path -Leaf $srcDir) -ne 'src' -or (Split-Path -Leaf $registryDir) -ne 'registry') { throw "Unexpected Cargo cache layout for $key" }
    $cacheDir = Join-Path (Join-Path $registryDir 'cache') (Split-Path -Leaf $indexDir)
    $crate = Join-Path $cacheDir "$key.crate"
    if (!(Test-Path -LiteralPath $crate -PathType Leaf)) { throw "Original Cargo source archive missing for $key; run cargo fetch --locked for both manifests and retry in a fresh output directory." }
    $hash = (Get-FileHash -LiteralPath $crate -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($hash -ne $locked[$key]) { throw "Cargo source archive hash mismatch: $key" }
    Copy-Item -LiteralPath $crate -Destination (Join-Path $crateDir "$key.crate")
    $rows += [pscustomobject]@{
        Package = $p.name; Version = $p.version; SHA256 = $hash
        Upstream = "https://static.crates.io/crates/$($p.name)/$key.crate"
        Archive = "crate-sources/$key.crate"
    }
}
if ($rows.Count -lt 1) { throw 'No dependency source archives selected.' }
$rows | Export-Csv -LiteralPath (Join-Path $stage 'CRATE-SOURCES.tsv') -Delimiter "`t" -NoTypeInformation -Encoding UTF8
@(
    "Pegasus Control $version - default Windows x64 build source candidate",
    "Git commit: $commit",
    "Enabled normal/build registry package archives: $($rows.Count)",
    'project/ contains the exact committed project, two lockfiles, license, build scripts and upstream notice supplements.',
    'crate-sources/ contains original Cargo source archives checked against Cargo.lock. The .crate format is gzip-compressed tar.',
    'CRATE-SOURCES.tsv maps package versions, checksums and upstream source URLs.',
    'Build instructions: project/README.md. Cargo may fetch optional/platform dependencies not required by this Windows graph during resolution.',
    'This source candidate is paired with the default software-renderer build only. Review actual release contents and source completeness before publishing.'
) | Set-Content -LiteralPath (Join-Path $stage 'SOURCE-README.txt') -Encoding UTF8
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage,$zip,[IO.Compression.CompressionLevel]::Optimal,$false)
Write-Host "Source ZIP: $zip"
Write-Host "SHA256: $((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash)"
Write-Host "Verified source crate archives: $($rows.Count)"
