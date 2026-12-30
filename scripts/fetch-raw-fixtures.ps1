<#
.SYNOPSIS
    Downloads the public-domain camera RAW files PhotoForge's optional
    real-file decoder tests use.

.DESCRIPTION
    These files are tens of megabytes each, so they are not committed to the
    repository. Nothing in the normal test run touches the network: the tests
    in src-tauri/tests/raw_real_files.rs skip themselves unless
    PHOTOFORGE_RAW_FIXTURES names a directory containing these files.

    Run this once, by hand, when you want to exercise the decoder against real
    camera output.

    Source: https://raw.pixls.us, the sample repository darktable and
    RawTherapee use. Photographer, as recorded in the files: Simon Harhues.
    The site publishes its samples under CC0, except some older ones under
    CC BY-NC-SA 4.0; these three are recorded here as CC0.

    When that site does not answer, the same three files are taken from the
    raw-test-files release of this repository. A file from either place is
    accepted only if its size and SHA-256 match.

.PARAMETER Destination
    Where to put the files. Defaults to raw-fixtures in the repository root,
    which is git-ignored.

.EXAMPLE
    ./scripts/fetch-raw-fixtures.ps1
    $env:PHOTOFORGE_RAW_FIXTURES = "$PWD/raw-fixtures"
    cargo test --manifest-path src-tauri/Cargo.toml --test raw_real_files
#>
[CmdletBinding()]
param(
    [string]$Destination = ""
)

$ErrorActionPreference = "Stop"

# Not a parameter default: Windows PowerShell 5.1 leaves $PSScriptRoot empty there.
if (-not $Destination) {
    $Destination = Join-Path (Join-Path $PSScriptRoot "..") "raw-fixtures"
}

# Canon EOS 5D Mark III, written by Adobe DNG Converter in three encodings of
# the same photograph. The uncompressed and lossless pair is what proves the
# entropy decoder exact; the lossy one is what proves it is refused.
$files = @(
    @{ Name = "5G4A9394-compressed-lossless.DNG"; Bytes = 23206642; Sha256 = "3118116735d4f6dd01fd9d6a80ee9aac52a2c2debdc6dcd112bd5e3059044a55" }
    @{ Name = "5G4A9394-uncompressed.DNG"; Bytes = 48382640; Sha256 = "95dc76a2f255e623acaa5149b320389f7da7c995da890c3e0d511c0ff681b2e1" }
    @{ Name = "5G4A9394-compressed-lossy.DNG"; Bytes = 6193902; Sha256 = "159326856c29073e845c3c5a9ecf98c6474f43ca15798a88ad5e2baecd0664b7" }
)

# Tried in order. The second is a copy for when the first does not answer.
$sources = @(
    "https://raw.pixls.us/data/Adobe%20DNG%20Converter/Canon%20EOS%205D%20Mark%20III"
    "https://github.com/Arshyi/PhotoForge/releases/download/raw-test-files"
)

function Test-Fixture([string]$Path, [hashtable]$Expected) {
    (Test-Path -LiteralPath $Path) -and ((Get-Item -LiteralPath $Path).Length -eq $Expected.Bytes) -and
        ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -eq $Expected.Sha256)
}

$Destination = [System.IO.Path]::GetFullPath($Destination)
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
Write-Host "Fetching CC0 RAW fixtures into $Destination"
Write-Host "Total download: about 75 MB."

foreach ($file in $files) {
    $target = Join-Path $Destination $file.Name
    if (Test-Fixture $target $file) {
        Write-Host "  already present: $($file.Name)"
        continue
    }
    $verified = $false
    foreach ($source in $sources) {
        $from = ([uri]$source).Host
        Write-Host "  downloading $($file.Name) from $from ..."
        try {
            Invoke-WebRequest -Uri "$source/$($file.Name)" -OutFile $target -UseBasicParsing -TimeoutSec 60
        }
        catch {
            Write-Warning "$($file.Name) from ${from}: $($_.Exception.Message)"
            continue
        }
        if (Test-Fixture $target $file) {
            $verified = $true
            break
        }
        Write-Warning "$($file.Name) from ${from} failed the expected size/SHA-256 check."
    }
    if (-not $verified) {
        throw "$($file.Name) could not be downloaded with the expected size/SHA-256 from any source; this is not a verified fixture."
    }
}

Write-Host ""
Write-Host "Done. To run the optional real-file tests:"
Write-Host "  `$env:PHOTOFORGE_RAW_FIXTURES = `"$Destination`""
Write-Host "  cargo test --manifest-path src-tauri/Cargo.toml --test raw_real_files"
