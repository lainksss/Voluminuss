[CmdletBinding()]
param([string]$Compiler, [switch]$SmokeTest, [switch]$PublicReleases = $true)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    if (!$Compiler) {
        $Compiler = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
        foreach ($base in "$env:LOCALAPPDATA\Programs", "${env:ProgramFiles(x86)}") {
            $candidate = Join-Path $base 'Inno Setup 6\ISCC.exe'
            if (!$Compiler -and (Test-Path -LiteralPath $candidate)) { $Compiler = $candidate }
        }
    }
    if (!$Compiler) { throw 'Install Inno Setup 6 or pass -Compiler with the ISCC.exe path.' }
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
    $version = ($metadata.packages | Where-Object name -eq 'voluminuss').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a stable version.' }
    $features = @()
    if (!$PublicReleases) { $features += '--no-default-features' }
    cargo build --locked --release --target-dir target @features
    if ($LASTEXITCODE) { throw 'Release build failed.' }
    $flags = @('/Q', "/DVersion=$version")
    $product = 'Voluminuss'
    if ($SmokeTest) {
        $flags += '/DSmokeTest'
        $product += 'SetupTest'
    }
    & $Compiler @flags installer/setup.iss
    if ($LASTEXITCODE) { throw 'Installer compilation failed.' }
    $setup = Get-Item "target/dist/$product-$version-x64-Setup.exe"
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $setup.FullName).Hash.ToLowerInvariant()
    "$hash  $($setup.Name)" | Set-Content -Encoding ascii -LiteralPath "$($setup.FullName).sha256"
    $setup.FullName
} finally {
    Pop-Location
}
