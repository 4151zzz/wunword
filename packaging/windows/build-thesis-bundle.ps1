# Build a portable Windows x64 bundle for WunWord (all-in-one GUI wunword.exe + wunword-cli.exe)
$ErrorActionPreference = "Stop"

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ((Test-Path $CargoBin) -and ($env:PATH -notlike "*$CargoBin*")) {
    $env:PATH = "$CargoBin;$env:PATH"
}

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$DistDir = Join-Path $Root "dist\WunWord-windows-x64"
$ZipPath = Join-Path $Root "dist\WunWord-windows-x64.zip"

Write-Host "Building WunWord (unified editor + thesis wizard) and wunword-cli (release)..."
Push-Location (Join-Path $Root "sources\khiankrub")
cargo build --release -p wordcraft -p wordcraft-cli
Pop-Location

if (Test-Path $DistDir) { Remove-Item -Recurse -Force $DistDir }
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

# Unified all-in-one GUI executable: wunword.exe
Copy-Item (Join-Path $Root "sources\khiankrub\target\release\wordcraft.exe") (Join-Path $DistDir "wunword.exe")
Copy-Item (Join-Path $Root "sources\khiankrub\target\release\wordcraft-cli.exe") (Join-Path $DistDir "wunword-cli.exe")
Copy-Item (Join-Path $Root "README.md") $DistDir
Copy-Item (Join-Path $Root "THESIS-USER-GUIDE.md") $DistDir
Copy-Item (Join-Path $Root "THESIS-PLAN.md") $DistDir
Copy-Item (Join-Path $Root "LICENSE-MIT") $DistDir
Copy-Item (Join-Path $Root "LICENSE-APACHE") $DistDir
Copy-Item (Join-Path $Root "ATTRIBUTION.md") $DistDir
Copy-Item -Recurse (Join-Path $Root "examples") (Join-Path $DistDir "examples")

if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$DistDir\*" -DestinationPath $ZipPath
Write-Host "Created portable WunWord bundle: $ZipPath"
