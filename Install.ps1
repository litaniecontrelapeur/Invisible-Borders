$ErrorActionPreference = 'Stop'
try {
    if (-not [Environment]::Is64BitOperatingSystem) { throw '64-bit Windows 11 is required.' }
    $build = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuildNumber
    if ([int]$build -lt 22000) { throw 'Windows 11 (build 22000 or later) is required.' }
    $source = Join-Path $PSScriptRoot 'InvisibleBorders.exe'
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        throw 'InvisibleBorders.exe is missing. This is the source package. Download the compiled Windows artifact from GitHub Actions (see README.md). No Rust installation is needed to run the compiled app.'
    }
    $install = Join-Path $env:LOCALAPPDATA 'InvisibleBorders'
    $exe = Join-Path $install 'InvisibleBorders.exe'
    $startup = [Environment]::GetFolderPath('Startup')
    if ([string]::IsNullOrWhiteSpace($startup)) { throw 'The user Startup folder could not be located.' }
    $link = Join-Path $startup 'InvisibleBorders.lnk'
    New-Item -ItemType Directory -Path $install -Force | Out-Null
    if (Test-Path -LiteralPath $exe) {
        $p = Start-Process -FilePath $exe -ArgumentList '--stop' -Wait -PassThru
        if ($p.ExitCode -ne 0) { throw 'The previous instance could not be stopped safely. Exit from the notification area and try again.' }
    }
    if ($source -ne $exe) { Copy-Item -LiteralPath $source -Destination $exe -Force }
    foreach ($name in @('Uninstall.ps1','Uninstall.cmd')) {
        $from = Join-Path $PSScriptRoot $name
        $to = Join-Path $install $name
        if ($from -ne $to) { Copy-Item -LiteralPath $from -Destination $to -Force }
    }
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($link)
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $install
    $shortcut.Description = 'Invisible Borders - hide native Windows 11 window borders'
    $shortcut.Save()
    $p = Start-Process -FilePath $exe -PassThru
    Start-Sleep -Milliseconds 1000
    $p.Refresh()
    if ($p.HasExited -and $p.ExitCode -ne 0) {
        Remove-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue
        throw 'The application reported a startup error. Automatic startup was removed.'
    }
    Write-Host "Installed: $exe"
    Write-Host 'Automatic startup enabled for this user. Find Invisible Borders in the notification area.'
    exit 0
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    exit 1
}
