[CmdletBinding()]
param()
# Private audit helper: fetch license/notice text only from exact GitHub revisions
# recorded in the crate cache. Never run downloaded code, use credentials, or
# change a lockfile. A failed lookup must remain unresolved.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$wanted = @(
    'accesskit-0.22.0','accesskit_consumer-0.32.0','accesskit_windows-0.30.0','accesskit_winit-0.30.0',
    'clipboard-win-5.5.1','harfrust-0.5.2','integer-sqrt-0.1.5',
    'lyon_algorithms-1.0.22','lyon_extra-1.1.0','lyon_geom-1.0.20','lyon_path-1.0.19',
    'profiling-1.0.18','profiling-procmacros-1.0.18','rspolib-0.1.2','taffy-0.9.2'
)
$raw = & cargo metadata --locked --format-version 1 --filter-platform $target --manifest-path (Join-Path $root 'modern\Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
$meta = ($raw -join "`n") | ConvertFrom-Json
$dist = Join-Path $root 'dist'
$null = New-Item -ItemType Directory -Path $dist -Force
$dest = Join-Path $dist ("upstream-notice-review-" + [guid]::NewGuid().ToString('N').Substring(0,8))
$null = New-Item -ItemType Directory -Path $dest
$report = New-Object 'System.Collections.Generic.List[string]'
$report.Add('Exact-revision upstream notice recovery; candidate texts require review.')
$headers = @{'User-Agent'='Pegasus-Control-License-Audit';'Accept'='application/vnd.github+json'}
$cache = @{}
$success = 0
foreach ($label in $wanted) {
    $pkg = @($meta.packages | Where-Object { "$($_.name)-$($_.version)" -eq $label })
    if ($pkg.Count -ne 1) { $report.Add("$label | UNRESOLVED | package not uniquely resolved"); continue }
    try {
        $pkg = $pkg[0]
        $packageDir = Split-Path -Parent $pkg.manifest_path
        $vcsPath = Join-Path $packageDir '.cargo_vcs_info.json'
        if (!(Test-Path -LiteralPath $vcsPath -PathType Leaf)) { throw 'No packaged VCS revision' }
        $vcs = Get-Content -LiteralPath $vcsPath -Raw | ConvertFrom-Json
        $sha = [string]$vcs.git.sha1
        if ($sha -notmatch '^[0-9a-fA-F]{40}$') { throw 'No exact Git commit SHA' }
        if ($vcs.git.dirty) { throw 'Published VCS metadata marks source tree dirty; manual review needed' }
        $repo = [string]$pkg.repository
        if ($repo -notmatch '^https://github\.com/([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+?)(?:\.git)?/?$') { throw 'Not a simple HTTPS GitHub repository' }
        $slug = "$($Matches[1])/$($Matches[2])"
        $vcsSub = ([string]$vcs.path_in_vcs).Trim('/')
        if ($vcsSub -and ($vcsSub -notmatch '^[A-Za-z0-9_.+-]+(/[A-Za-z0-9_.+-]+)*$' -or $vcsSub.Split('/') -contains '..' -or $vcsSub.Split('/') -contains '.')) { throw 'Unexpected VCS subdirectory' }
        $id = "$slug/$sha"
        if (!$cache.ContainsKey($id)) {
            $tree = Invoke-RestMethod -Uri "https://api.github.com/repos/$slug/git/trees/${sha}?recursive=1" -Headers $headers -TimeoutSec 30
            if ($tree.truncated) { throw 'Upstream tree was truncated; manual review needed' }
            $cache[$id] = $tree.tree
        }
        $ancestors = @('')
        if ($vcsSub) {
            $parts = $vcsSub.Split('/')
            for ($i=1; $i -le $parts.Count; $i++) { $ancestors += (($parts[0..($i-1)] -join '/') + '/') }
        }
        $found = @()
        foreach ($item in $cache[$id]) {
            if ($item.type -ne 'blob' -or $item.mode -ne '100644' -and $item.mode -ne '100755') { continue }
            $path = [string]$item.path
            if ($path -notmatch '^[A-Za-z0-9_.+-]+(/[A-Za-z0-9_.+-]+)*$' -or $path.Split('/') -contains '..' -or $path.Split('/') -contains '.') { continue }
            if ($item.size -gt 1048576) { continue }
            foreach ($prefix in $ancestors) {
                if (!$path.StartsWith($prefix,[StringComparison]::Ordinal)) { continue }
                $relative = $path.Substring($prefix.Length)
                if ($relative -match '^(LICENSES?|LICENCES?|COPYING|NOTICE|COPYRIGHT|UNLICENSE|OFL|LEGAL)([._-][A-Za-z0-9_.+-]*)?$' -or
                    $relative -match '^(LICENSES?|LICENCES?|NOTICES?)/([A-Za-z0-9_.+-]+/)*[A-Za-z0-9_.+-]+(\.txt|\.md|\.rst|\.spdx|\.license)$') {
                    $found += $path
                    break
                }
            }
        }
        $found = @($found | Sort-Object -Unique)
        if ($found.Count -eq 0) { throw 'No recognized upstream notice at exact revision' }
        $pkgDest = Join-Path $dest $label
        foreach ($path in $found) {
            $encodedPath = ($path.Split('/') | ForEach-Object { [Uri]::EscapeDataString($_) }) -join '/'
            $url = "https://raw.githubusercontent.com/$slug/$sha/$encodedPath"
            $out = Join-Path $pkgDest ($path.Replace('/','\'))
            $null = New-Item -ItemType Directory -Path (Split-Path -Parent $out) -Force
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $out -TimeoutSec 30
            $hash = (Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash
            $report.Add("$label | $url | SHA256 $hash")
        }
        $report.Add("$label | FOUND CANDIDATE NOTICES | $($found.Count)")
        $success++
    } catch {
        $report.Add("$label | UNRESOLVED | $($_.Exception.Message -replace '[\r\n]+',' ')")
    }
}
$report.Add("Candidate notices found for $success/$($wanted.Count) packages. Review remaining and actual text before publication.")
$report | Set-Content -LiteralPath (Join-Path $dest 'PROVENANCE.txt') -Encoding UTF8
$zip = "$dest.zip"
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($dest,$zip,[System.IO.Compression.CompressionLevel]::Optimal,$false)
Write-Host "Candidate notices found for $success/$($wanted.Count) packages."
Write-Host "Review ZIP: $zip"
