[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Tag,
    [switch]$PublicReleases = $true,
    [switch]$ValidateOnly
)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    if ($Tag -cnotmatch '\Av(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z') {
        throw 'Expected a stable tag such as v1.2.0.'
    }
    $version = $Tag.Substring(1)
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
    $actual = ($metadata.packages | Where-Object name -eq 'voluminuss').version
    if ($actual -cne $version) { throw "Tag $Tag does not match Cargo version $actual." }
    if ($ValidateOnly) { return }

    & ./scripts/package.ps1 -PublicReleases:$PublicReleases
    $setup = Get-Item "target/dist/Voluminuss-$version-x64-Setup.exe"
    if ($setup.VersionInfo.FileVersionRaw.ToString() -ne "$version.0") { throw 'Installer version mismatch.' }
    $dest = New-Item -ItemType Directory -Force target/publication
    $files = @($setup.Name, 'Voluminuss-Setup.exe', "Voluminuss-$version-x64-Portable.exe")
    foreach ($name in $files) {
        $source = if ($name.EndsWith('-Portable.exe')) { 'target/release/voluminuss.exe' } else { $setup.FullName }
        Copy-Item -LiteralPath $source -Destination (Join-Path $dest.FullName $name)
    }
    $lines = foreach ($name in $files) {
        $file = Get-Item -LiteralPath (Join-Path $dest.FullName $name)
        if (!$file.Length) { throw "Empty file $name" }
        $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $name"
    }
    $lines | Set-Content -Encoding ascii -LiteralPath (Join-Path $dest.FullName SHA256SUMS.txt)
} finally {
    Pop-Location
}
