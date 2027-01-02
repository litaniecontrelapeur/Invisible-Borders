param(
    [string]$Executable = "$PSScriptRoot\target\release\InvisibleBorders.exe",
    [string]$Thumbprint = $env:IB_SIGNING_THUMBPRINT,
    [string]$TimestampServer = 'http://timestamp.digicert.com'
)
$ErrorActionPreference = 'Stop'
$version = (Select-String -LiteralPath "$PSScriptRoot\Cargo.toml" -Pattern '^version = "([0-9.]+)"').Matches[0].Groups[1].Value -replace '\.0$', ''
$folder = Join-Path $PSScriptRoot 'target\package'
$archive = Join-Path $PSScriptRoot "target\InvisibleBorders-v$version-Windows-x64.zip"
$files = @('Install.cmd','Uninstall.cmd','Install.ps1','Uninstall.ps1','README.md','OCTICONS-LICENSE.txt')
if ($Thumbprint) {
    if ($Thumbprint -notmatch '^[0-9a-f]{40}$') { throw 'Invalid certificate thumbprint.' }
    $cert = Get-ChildItem Cert:\CurrentUser\My,Cert:\LocalMachine\My -CodeSigningCert |
        Where-Object { $_.Thumbprint -eq $Thumbprint -and $_.HasPrivateKey } |
        Select-Object -First 1
    if (!$cert -or !$cert.Verify()) { throw 'A trusted code signing certificate with a private key is required.' }
}
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$binary = Join-Path $folder 'InvisibleBorders.exe'
Copy-Item -LiteralPath $Executable -Destination $binary -Force
foreach ($file in $files) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $folder -Force
}
if ($Thumbprint) {
    foreach ($name in 'InvisibleBorders.exe','Install.ps1','Uninstall.ps1') {
        $path = Join-Path $folder $name
        Set-AuthenticodeSignature -LiteralPath $path -Certificate $cert -HashAlgorithm SHA256 -TimestampServer $TimestampServer | Out-Null
        $signature = Get-AuthenticodeSignature -LiteralPath $path
        if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate -or
            $signature.SignerCertificate.Thumbprint -ne $Thumbprint) {
            throw "Signature or timestamp verification failed for $name."
        }
    }
} else {
    Write-Warning 'Packaging without a signing certificate.'
}
$hash = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath (Join-Path $folder 'SHA256.txt') -Value "$hash  InvisibleBorders.exe" -Encoding ascii
$paths = ($files + 'InvisibleBorders.exe' + 'SHA256.txt') | ForEach-Object { Join-Path $folder $_ }
Compress-Archive -LiteralPath $paths -DestinationPath $archive -Force
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$archive.sha256" -Value "$hash  $(Split-Path $archive -Leaf)" -Encoding ascii
Write-Output $archive
