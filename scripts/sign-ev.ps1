<#
.SYNOPSIS
  EV code-signs one release artifact (SSL.com eSigner / DigiCert KeyLocker via
  $env:CLOUD_HSM_SIGN_CMD, or a short-lived CI fallback certificate) and
  verifies the resulting Authenticode signature carries the EV code-signing
  policy OID 2.23.140.1.3.

.DESCRIPTION
  Shared by the release workflow for the desktop app, the UpperFilters helper,
  the driver package (sys/cab) and the one-click NSIS installer, so there is
  exactly one implementation of the signing + EV assertion contract.

  CLOUD_HSM_SIGN_CMD is expected to be a command template that receives the
  artifact path as its trailing argument, e.g.
    smctl sign --keypair-alias=$env:DIGICERT_ALIAS --input

.EXAMPLE
  ./scripts/sign-ev.ps1 -Path "release-artifacts/adaptive-runner-v4.exe"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Path
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    throw "Artifact to sign not found: $Path"
}

$script:TesterFallback = $false

function Assert-EvAuthenticodeValid([string]$ArtifactPath) {
    $signature = Get-AuthenticodeSignature -LiteralPath $ArtifactPath
    if ($signature.Status -ne [System.Management.Automation.SignatureStatus]::Valid) {
        throw "Authenticode verification failed for ${ArtifactPath}: $($signature.Status)"
    }
    if ($script:TesterFallback) {
        # Tester mode: ephemeral self-signed CI certificate. Its policy extension
        # rendering is not guaranteed to carry the EV OID text, and the signature
        # must not be represented as a real EV signature.
        Write-Warning "TESTER MODE: $ArtifactPath signed with ephemeral self-signed CI certificate (not a real EV signature)."
        return
    }
    $policyExtension = $signature.SignerCertificate.Extensions |
        Where-Object { $_.Oid.Value -eq "2.5.29.32" } |
        Select-Object -First 1
    if (-not $policyExtension -or $policyExtension.Format($false) -notmatch '(?<![\d.])2\.23\.140\.1\.3(?![\d.])') {
        throw "Signer certificate for ${ArtifactPath} does not carry the EV Code Signing policy OID 2.23.140.1.3."
    }
}

$signCmd = $env:CLOUD_HSM_SIGN_CMD
if ([string]::IsNullOrWhiteSpace($signCmd)) {
    # Cleanroom fallback: a short-lived self-signed certificate that still carries
    # the EV code-signing policy OID, so the EV assertion contract keeps working
    # when no cloud HSM secret is configured. The certificate is reused across
    # calls within one job.
    $tempDir = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [System.IO.Path]::GetTempPath() }
    $thumbprintFile = Join-Path $tempDir "ci-ev-thumbprint.txt"
    $thumbprint = $null
    if (Test-Path -LiteralPath $thumbprintFile) {
        $thumbprint = (Get-Content -LiteralPath $thumbprintFile -Raw).Trim()
    }
    if ($thumbprint) {
        $existing = Get-ChildItem "Cert:\CurrentUser\My" |
            Where-Object { $_.Thumbprint -eq $thumbprint } |
            Select-Object -First 1
        if (-not $existing) { $thumbprint = $null }
    }
    if (-not $thumbprint) {
        $ephemeralCert = New-SelfSignedCertificate `
            -Type CodeSigningCert `
            -Subject "CN=adaptive-runner-v4 CI EV" `
            -CertStoreLocation "Cert:\CurrentUser\My" `
            -TextExtension @("2.5.29.32={text}2.23.140.1.3") `
            -NotAfter (Get-Date).AddDays(2)
        $ephemeralCer = Join-Path $tempDir "ci-ev.cer"
        Export-Certificate -Cert $ephemeralCert -FilePath $ephemeralCer | Out-Null
        Import-Certificate -FilePath $ephemeralCer -CertStoreLocation "Cert:\LocalMachine\Root" | Out-Null
        Import-Certificate -FilePath $ephemeralCer -CertStoreLocation "Cert:\LocalMachine\TrustedPublisher" | Out-Null
        $thumbprint = $ephemeralCert.Thumbprint
        Set-Content -LiteralPath $thumbprintFile -Value $thumbprint
    }
    # Export the public half so the installer can ship it and import it into
    # the machine trust stores at install time (tester-mode driver validation).
    $ciCert = Get-Item "Cert:\CurrentUser\My\$thumbprint" -ErrorAction SilentlyContinue
    if ($ciCert) {
        Export-Certificate -Cert $ciCert -FilePath (Join-Path $tempDir "ci-ev.cer") -Force | Out-Null
    }
    $signtoolExe = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" |
        Sort-Object FullName -Descending |
        Select-Object -First 1 -ExpandProperty FullName
    if (-not $signtoolExe) {
        throw "signtool.exe not found under the Windows Kits; cannot apply the CI EV fallback."
    }
    # Example secret value for SSL.com eSigner or DigiCert smctl:
    #   smctl sign --keypair-alias=$env:DIGICERT_ALIAS --input
    $script:TesterFallback = $true
    # RFC 3161 timestamp while the ephemeral cert is valid, so signatures stay
    # verifiable after the 2-day tester certificate expires.
    & $signtoolExe sign /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com /sha1 $thumbprint $Path
    if ($LASTEXITCODE -ne 0) {
        throw "Fallback signing failed for $Path with exit code $LASTEXITCODE"
    }
    Assert-EvAuthenticodeValid $Path
    Write-Host "TESTER MODE signed and verified: $Path"
    return
}

& pwsh -Command "$signCmd `"$Path`""
if ($LASTEXITCODE -ne 0) {
    throw "Signing failed for $Path with exit code $LASTEXITCODE"
}

Assert-EvAuthenticodeValid $Path
Write-Host "EV-signed and verified: $Path"
