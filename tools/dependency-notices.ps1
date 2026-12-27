# Shared helper for private release review; does not certify redistribution rights.
function Export-DependencyNotices {
    param(
        [Parameter(Mandatory=$true)] [object[]] $Metadata,
        [Parameter(Mandatory=$true)] [string] $NoticeDirectory,
        [Parameter(Mandatory=$true)] [string] $Version,
        [Parameter(Mandatory=$true)] [string] $Target
    )
    $supplementRoot = Join-Path (Split-Path -Parent $PSScriptRoot) 'release\third-party-notices'
    $supplementManifest = Join-Path $supplementRoot 'MANIFEST.tsv'
    if (!(Test-Path -LiteralPath $supplementManifest -PathType Leaf)) { throw 'Missing checked-in upstream notice manifest.' }
    $supplement = @(Import-Csv -LiteralPath $supplementManifest -Delimiter "`t")
    $usedSupplement = @()
    $seen = @{}
    $inventory = New-Object 'System.Collections.Generic.List[string]'
    $inventory.Add("Cargo dependency inventory - Pegasus Control $Version ($Target)")
    $inventory.Add('Conservative resolved package inventory including build and optional packages; not a runtime linkage list. Review all applicable license texts.')
    $inventory.Add('')
    $missing = 0
    foreach ($meta in $Metadata) {
        $resolved = @{}
        foreach ($node in $meta.resolve.nodes) { $resolved[[string]$node.id] = $true }
        foreach ($pkg in $meta.packages) {
            if (-not $pkg.source -or -not $resolved.ContainsKey([string]$pkg.id) -or $seen.ContainsKey([string]$pkg.id)) { continue }
            $seen[[string]$pkg.id] = $true
            $label = "$($pkg.name)-$($pkg.version)"
            if ($label -notmatch '^[A-Za-z0-9_.+-]+$') { throw "Unexpected dependency name: $label" }
            $packageDir = Split-Path -Parent $pkg.manifest_path
            $packagePrefix = [System.IO.Path]::GetFullPath($packageDir).TrimEnd([char]92) + [char]92
            $licence = if ($pkg.license) { [string]$pkg.license } else { '(not specified)' }
            $inventory.Add("$label | $licence | $($pkg.source)")
            # Scan nested source directories as well as root notices. Some
            # crates bundle independently licensed C code or font assets.
            # Do not follow junctions or symlinks outside the package.
            $files = @()
            $credits = @()
            $pending = New-Object 'System.Collections.Generic.Queue[string]'
            $pending.Enqueue($packageDir)
            while ($pending.Count -gt 0) {
                $here = $pending.Dequeue()
                foreach ($child in @(Get-ChildItem -LiteralPath $here -Force -ErrorAction Stop)) {
                    if ($child.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
                    if ($child.PSIsContainer) { $pending.Enqueue($child.FullName); continue }
                    $relative = $child.FullName.Substring($packagePrefix.Length).Replace('\','/')
                    $noticeName = $child.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT|UNLICENSE|OFL|LEGAL)([._-].*)?$' -or $child.Name -match '([._-](LICENSE|LICENCE|COPYRIGHT|NOTICE)([._-].*)?)$'
                    $noticeDir = $relative -match '(^|/)(LICENSES?|LICENCES?|COPYING|NOTICES?|COPYRIGHTS?)/' -and $child.Extension -match '^(|\.txt|\.md|\.rst|\.html|\.htm|\.spdx|\.license)$'
                    if ($noticeName -or $noticeDir) {
                        $files += $child
                    } elseif ($child.Name -match '^(AUTHORS|PATENTS|THIRD[-_ ]?PARTY(?:[-_ ]NOTICES?)?|ATTRIBUTION|CREDITS)([._-].*)?$') {
                        $credits += $child
                    }
                }
            }
            if ($pkg.license_file) {
                $licenseFile = [string]$pkg.license_file
                if (-not [System.IO.Path]::IsPathRooted($licenseFile)) { $licenseFile = Join-Path $packageDir $licenseFile }
                $licenseFile = [System.IO.Path]::GetFullPath($licenseFile)
                if ($licenseFile.StartsWith($packagePrefix, [System.StringComparison]::OrdinalIgnoreCase) -and (Test-Path -LiteralPath $licenseFile -PathType Leaf)) {
                    $files += Get-Item -LiteralPath $licenseFile
                } else {
                    $inventory.Add('  Explicit license file not copied; review required.')
                }
            }
            $files = @($files | Where-Object {
                $_.FullName.StartsWith($packagePrefix,[System.StringComparison]::OrdinalIgnoreCase) -and -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
            } | Sort-Object FullName -Unique)
            $extra = @($supplement | Where-Object { $_.Package -eq $label })
            if ($files.Count -eq 0 -and $extra.Count -eq 0) {
                $inventory.Add('  No recognized upstream license/notice file found; review required before redistribution.')
                $missing++
                if ($credits.Count -eq 0) { continue }
            }
            $files = @($files + $credits | Sort-Object FullName -Unique)
            $dest = Join-Path $NoticeDirectory $label
            if (Test-Path -LiteralPath $dest) { $dest = "$dest-$([guid]::NewGuid().ToString('N').Substring(0,8))" }
            $null = New-Item -ItemType Directory -Path $dest
            foreach ($file in $files) {
                $relative = $file.FullName.Substring($packagePrefix.Length)
                $out = Join-Path $dest $relative
                $null = New-Item -ItemType Directory -Path (Split-Path -Parent $out) -Force
                Copy-Item -LiteralPath $file.FullName -Destination $out
                $inventory.Add("  $((Split-Path -Leaf $dest))/$($relative.Replace('\','/'))")
            }
            # Include exact-version, reviewed upstream notices retained alongside
            # source, even when a local cache now has other notice files.
            foreach ($row in $extra) {
                if ($row.Path -notmatch '^[A-Za-z0-9_.+-]+(/[A-Za-z0-9_.+-]+)*$' -or
                    $row.Path.Split('/') -contains '..' -or $row.Path.Split('/') -contains '.' -or
                    $row.SHA256 -notmatch '^[0-9a-fA-F]{64}$' -or
                    $row.Source -notmatch '^https://raw\.githubusercontent\.com/') {
                    throw "Invalid upstream notice manifest entry for $label"
                }
                $src = Join-Path (Join-Path $supplementRoot $label) $row.Path
                if (!(Test-Path -LiteralPath $src -PathType Leaf)) { throw "Missing upstream notice: $label/$($row.Path)" }
                if ((Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash -ne $row.SHA256) { throw "Upstream notice hash mismatch: $label/$($row.Path)" }
                $out = Join-Path (Join-Path $dest 'upstream') $row.Path
                $null = New-Item -ItemType Directory -Path (Split-Path -Parent $out) -Force
                Copy-Item -LiteralPath $src -Destination $out
                $inventory.Add("  $((Split-Path -Leaf $dest))/upstream/$($row.Path)")
                $usedSupplement += $row
            }
        }
    }
    if ($usedSupplement.Count -gt 0) {
        $usedSupplement | Export-Csv -LiteralPath (Join-Path $NoticeDirectory 'UPSTREAM-NOTICES.tsv') -Delimiter "`t" -NoTypeInformation -Encoding UTF8
    }
    $inventory | Set-Content -LiteralPath (Join-Path $NoticeDirectory 'DEPENDENCIES.txt') -Encoding UTF8
    Write-Host "Dependency inventory: $($seen.Count) packages; $missing without recognized notice files."
}
