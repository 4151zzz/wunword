# Build a portable Windows x64 bundle for ThesisLayout (launcher + KhianKrub + wordcraft-cli)
$ErrorActionPreference = "Stop"

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ((Test-Path $CargoBin) -and ($env:PATH -notlike "*$CargoBin*")) {
    $env:PATH = "$CargoBin;$env:PATH"
}

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$DistDir = Join-Path $Root "dist\ThesisLayout-windows-x64"
$ZipPath = Join-Path $Root "dist\ThesisLayout-windows-x64.zip"

Write-Host "Building thesis-layout launcher (release)..."
Push-Location $Root
cargo build --release
Pop-Location

Write-Host "Building KhianKrub & wordcraft-cli (release)..."
Push-Location (Join-Path $Root "sources\khiankrub")
cargo build --release -p wordcraft -p wordcraft-cli
Pop-Location

if (Test-Path $DistDir) { Remove-Item -Recurse -Force $DistDir }
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

Copy-Item (Join-Path $Root "target\release\thesis-layout.exe") $DistDir
Copy-Item (Join-Path $Root "sources\khiankrub\target\release\wordcraft.exe") (Join-Path $DistDir "khiankrub.exe")
Copy-Item (Join-Path $Root "sources\khiankrub\target\release\wordcraft-cli.exe") $DistDir
Copy-Item (Join-Path $Root "THESIS-USER-GUIDE.md") $DistDir
Copy-Item (Join-Path $Root "THESIS-PLAN.md") $DistDir
Copy-Item (Join-Path $Root "LICENSE-MIT") $DistDir
Copy-Item (Join-Path $Root "LICENSE-APACHE") $DistDir
Copy-Item (Join-Path $Root "ATTRIBUTION.md") $DistDir
Copy-Item -Recurse (Join-Path $Root "examples") (Join-Path $DistDir "examples")

# Enable portable settings mode beside thesis-layout.exe
New-Item -ItemType File -Force -Path (Join-Path $DistDir "portable") | Out-Null

if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$DistDir\*" -DestinationPath $ZipPath
Write-Host "Created portable bundle: $ZipPath"
