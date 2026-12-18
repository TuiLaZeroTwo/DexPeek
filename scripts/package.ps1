param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$hostTriple = (rustc -vV | Select-String '^host: ').Line.Substring(6)
$meta = cargo metadata --locked --features gui --filter-platform $hostTriple --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -or ($meta.packages | Where-Object name -eq dexpeek).version -ne $Version) { throw 'Version mismatch' }
$status = git status --porcelain
if ($LASTEXITCODE -or $status) { throw 'Commit changes before packaging' }
if (!(rustc -vV | Select-String '^host: x86_64-pc-windows-')) { throw 'Requires Windows x64' }
$base = "DexPeek-v$Version-windows-x86_64"
$stage = "target/dist/$base"
$zip = "$stage.zip"
if ((Test-Path $stage) -or (Test-Path $zip) -or (Test-Path "$zip.sha256")) { throw 'Output exists' }
rustc -Vv
cargo -V
git rev-parse HEAD
$build = cargo build --locked --release --features gui --bins --target-dir target --message-format json-render-diagnostics
if ($LASTEXITCODE) { throw 'Build failed' }
$executables = @($build | ConvertFrom-Json | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.target.name -in 'dexpeek','dexpeek-gui' } | Select-Object -ExpandProperty executable)
if ($executables.Count -ne 2) {throw 'Expected exactly two Cargo executables'}
foreach ($exe in $executables) {
    if ((Split-Path $exe) -ne (Resolve-Path target/release).Path) {throw 'Unexpected Cargo target override; use native Windows x64'}
    $bytes = [IO.File]::ReadAllBytes($exe)
    $pe = [BitConverter]::ToInt32($bytes,60)
    if ([BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664) {throw 'Expected AMD64 PE binary'}
}
$notices = [Text.StringBuilder]::new()
$apache = $meta.packages | Where-Object name -eq wgpu | Select-Object -First 1
$apacheText = Get-Content (Join-Path (Split-Path $apache.manifest_path) LICENSE.APACHE) -Raw -Encoding UTF8
foreach ($p in ($meta.packages | Sort-Object name,version)) {
    if ($p.name -eq 'dexpeek') {continue}
    $null = $notices.AppendLine("`n--- $($p.name) $($p.version) | $($p.license) | $($p.repository) ---")
    $dir = Split-Path $p.manifest_path
    $files = @(Get-ChildItem $dir -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE|UNLICENSE)')
    if (!$files.Count) {
        if ($p.license -match 'Apache-2.0') { $null = $notices.AppendLine($apacheText) }
        elseif ($p.license -in 'BSL-1.0','CC0-1.0') {
            $url = "https://raw.githubusercontent.com/spdx/license-list-data/v3.26.0/text/$($p.license).txt"
            $null = $notices.AppendLine((Invoke-RestMethod $url))
        } else { throw "Missing license for $($p.name)" }
    }
    if ($p.name -eq 'epaint_default_fonts') {
        $fonts = @(Get-ChildItem $dir -Filter '*.txt' -Recurse)
        if ($fonts.Count -lt 4) { throw 'Missing font licenses' }
        $files += $fonts
    }
    foreach ($file in $files) { $null = $notices.AppendLine((Get-Content $file.FullName -Raw -Encoding UTF8)) }
}
$null = New-Item -ItemType Directory $stage
Copy-Item $executables $stage
Copy-Item README.md,CHANGELOG.md,LICENSE $stage
$notices.ToString() | Set-Content "$stage/THIRD-PARTY-NOTICES.txt" -Encoding UTF8
Compress-Archive -Path $stage -DestinationPath $zip
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $zip))
try {
    $expected = 'dexpeek.exe','dexpeek-gui.exe','README.md','CHANGELOG.md','LICENSE','THIRD-PARTY-NOTICES.txt' | ForEach-Object {"$base/$_"}
    if (Compare-Object $expected ($archive.Entries.FullName -replace '\\','/')) { throw 'Unexpected ZIP contents' }
} finally { $archive.Dispose() }
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $base.zip" | Set-Content "$zip.sha256" -Encoding ASCII
if ((Get-FileHash $zip).Hash -ne (Get-Content "$zip.sha256").Substring(0,64)) { throw 'Checksum mismatch' }
Get-Item $zip,"$zip.sha256" | Select-Object Name,Length
