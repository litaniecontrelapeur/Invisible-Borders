$ErrorActionPreference = 'Stop'
try {
    $install = Join-Path $env:LOCALAPPDATA 'InvisibleBorders'
    $exe = Join-Path $install 'InvisibleBorders.exe'
    $startup = [Environment]::GetFolderPath('Startup')
    if ([string]::IsNullOrWhiteSpace($startup)) { throw 'The user Startup folder could not be located.' }
    $link = Join-Path $startup 'InvisibleBorders.lnk'
    if (Test-Path -LiteralPath $exe) {
        $p = Start-Process -FilePath $exe -ArgumentList '--stop' -Wait -PassThru
        if ($p.ExitCode -ne 0) { throw 'Could not stop the application safely. Exit from the notification area and try again.' }
    }
    if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link -Force }
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if (Get-ItemProperty -LiteralPath $run -Name InvisibleBorders -ErrorAction SilentlyContinue) {
        Remove-ItemProperty -LiteralPath $run -Name InvisibleBorders
    }
    $settings = 'HKCU:\Software\InvisibleBorders'
    if (Get-ItemProperty -LiteralPath $settings -Name StartupDisabled -ErrorAction SilentlyContinue) {
        Remove-ItemProperty -LiteralPath $settings -Name StartupDisabled
    }
    foreach ($name in @('InvisibleBorders.exe','Uninstall.ps1','Uninstall.cmd','Desinstalar.ps1','Desinstalar.cmd')) {
        $path = Join-Path $install $name
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
    }
    if ((Test-Path -LiteralPath $install) -and -not (Get-ChildItem -LiteralPath $install -Force)) {
        Remove-Item -LiteralPath $install -Force
    }
    Write-Host 'Uninstalled. If a border was not restored, close and reopen that window.'
    exit 0
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    exit 1
}
