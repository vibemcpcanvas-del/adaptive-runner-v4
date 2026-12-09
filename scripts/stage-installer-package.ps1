<#
.SYNOPSIS
  Stages the signed KMDF driver payload + UpperFilters helper so the NSIS
  bundler can embed it in the one-click setup executable (GPU-driver style).

.DESCRIPTION
  `src-tauri/tauri.conf.json` maps `driver-package/*` into the installer
  resources (`$INSTDIR\driver\`), so `cargo tauri build --bundles nsis` fails
  when this staging step was skipped — an incomplete installer can never ship.

  Copies, from the first source directory that holds them:
    ar_hid_filter.sys / ar_hid_filter.inf / ar_hid_filter.cat  (driver payload)
    ar-filter-installer.exe                                     (UpperFilters helper)

.PARAMETER RequireSigned
  Fail unless the staged .sys/.cat carry a valid Authenticode signature
  (Microsoft attestation-signed in the release flow). Use this in release
  builds so an unsigned kernel driver can never be bundled.

.EXAMPLE
  ./scripts/stage-installer-package.ps1 -RequireSigned
#>
[CmdletBinding()]
param(
    [string[]]$DriverSourceDirs = @(
        "release-artifacts",
        "ar_drv_pkg",
        "driver/x64/Release/ar_hid_filter"
    ),
    [string]$InstallerExe = "src-tauri/target/release/ar-filter-installer.exe",
    [string]$Destination = "src-tauri/driver-package",
    [string]$HuntDataSource = "targets/maple-hunter",
    [string]$HuntDestination = "src-tauri/hunt-data/targets/maple-hunter",
    [switch]$RequireSigned
)

$ErrorActionPreference = "Stop"

function Resolve-SourceFile {
    param([string[]]$Dirs, [string]$Name)
    foreach ($dir in $Dirs) {
        $candidate = Join-Path $dir $Name
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    return $null
}

New-Item -ItemType Directory -Force -Path $Destination | Out-Null

foreach ($name in @("ar_hid_filter.sys", "ar_hid_filter.inf", "ar_hid_filter.cat")) {
    $source = Resolve-SourceFile -Dirs $DriverSourceDirs -Name $name
    if (-not $source) {
        throw "Driver payload '$name' not found in: $($DriverSourceDirs -join ', '). Build the KMDF driver first."
    }
    Copy-Item -LiteralPath $source -Destination (Join-Path $Destination $name) -Force
    Write-Host "Staged $name from $source"
}

if (-not (Test-Path -LiteralPath $InstallerExe -PathType Leaf)) {
    throw "UpperFilters helper '$InstallerExe' is missing. Run: cargo build --manifest-path src-tauri/Cargo.toml --release --bin ar-filter-installer"
}
Copy-Item -LiteralPath $InstallerExe -Destination (Join-Path $Destination "ar-filter-installer.exe") -Force
Write-Host "Staged ar-filter-installer.exe from $InstallerExe"

if ($RequireSigned) {
    foreach ($name in @("ar_hid_filter.sys", "ar_hid_filter.cat")) {
        $signature = Get-AuthenticodeSignature -LiteralPath (Join-Path $Destination $name)
        if ($signature.Status -ne [System.Management.Automation.SignatureStatus]::Valid) {
            throw "Staged '$name' is not Authenticode-signed ($($signature.Status)); refusing to bundle an unsigned kernel driver."
        }
    }
    Write-Host "Authenticode verification passed for ar_hid_filter.sys and ar_hid_filter.cat."
}

# Stage hunt data inside src-tauri so bundle.resources stays under one root.
# (Referencing ../targets directly breaks Tauri NSIS resource layout.)
if (-not (Test-Path -LiteralPath $HuntDataSource -PathType Container)) {
    throw "Hunt data source '$HuntDataSource' not found. Run from the repository root."
}
foreach ($sub in @("profiles", "trees", "sequences", "fixtures")) {
    $srcDir = Join-Path $HuntDataSource $sub
    if (-not (Test-Path -LiteralPath $srcDir -PathType Container)) {
        throw "Hunt data subdirectory '$srcDir' is missing; refusing to stage an incomplete bundle."
    }
    $dstDir = Join-Path $HuntDestination $sub
    New-Item -ItemType Directory -Force -Path $dstDir | Out-Null
    Copy-Item -Path (Join-Path $srcDir "*") -Destination $dstDir -Recurse -Force
    Write-Host "Staged hunt data $sub -> $dstDir"
}

# Tester-mode CI certificate (public half only). Present only when sign-ev.ps1
# used its ephemeral fallback; real EV signing needs no shipped certificate.
$certDst = Join-Path $Destination "ci-ev.cer"
$certCandidates = @()
if ($env:RUNNER_TEMP) { $certCandidates += (Join-Path $env:RUNNER_TEMP "ci-ev.cer") }
$certCandidates += "release-artifacts/ci-ev.cer"
$certSrc = $certCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if ($certSrc) {
    Copy-Item -LiteralPath $certSrc -Destination $certDst -Force
    Write-Host "Staged tester certificate from $certSrc"
} else {
    New-Item -ItemType File -Force -Path $certDst | Out-Null
    Write-Warning "No CI tester certificate found; staged empty placeholder ci-ev.cer (installer import will no-op)."
}

Write-Host "Installer payload ready in ${Destination}:"
Get-ChildItem -LiteralPath $Destination -File | ForEach-Object {
    Write-Host ("  {0}  ({1} bytes)" -f $_.Name, $_.Length)
}
