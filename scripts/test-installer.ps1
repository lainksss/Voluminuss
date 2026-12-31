# Run after package.ps1 -SmokeTest. No production registry entry is changed.
param([Parameter(Mandatory)][string]$Version, [switch]$SkipLaunch)
$ErrorActionPreference='Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a stable version.' }
$name='VoluminussSetupTest'
$dir=Join-Path $env:LOCALAPPDATA 'Programs\Voluminuss Test'
$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstall="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$($name)_is1"
$link=Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
$setup=(Get-Item "$PSScriptRoot\..\target\dist\VoluminussSetupTest-$Version-x64-Setup.exe").FullName
function Read-TestStartup {
    if (Test-Path -LiteralPath $run) { (Get-Item -LiteralPath $run).GetValue($name) }
}
if (!$SkipLaunch -and (Get-Process voluminuss -ErrorAction SilentlyContinue)) { throw 'Quit Voluminuss before running this test.' }
if((Test-Path $dir) -or (Test-Path $link) -or (Test-Path $uninstall) -or (Read-TestStartup)){throw 'Existing test data'}
function Invoke-TestSetup($file,$extra){
    $p=Start-Process -FilePath $file -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $extra" -WindowStyle Hidden -PassThru -Wait
    if($p.ExitCode){throw "Setup failed $($p.ExitCode)"}
}
try{
    Invoke-TestSetup $setup "/LANG=fr /DIR=`"$dir`""
    if(!(Test-Path $link) -or !(Test-Path $uninstall) -or (Read-TestStartup) -ne "`"$dir\voluminuss.exe`" --tray"){throw 'Fresh install failed'}
    (Get-ChildItem $dir | Measure-Object Length -Sum).Sum
    if (!$SkipLaunch) {
        $app = Start-Process -FilePath "$dir\voluminuss.exe" -ArgumentList '--tray' -WindowStyle Hidden -PassThru
        Start-Sleep -Seconds 2
        if ($app.HasExited) { throw 'Tray launch failed' }
    } else {
        Write-Warning 'Skipping the live tray launch and shutdown check.'
    }
    Invoke-TestSetup $setup '/LANG=en'
    if ((!$SkipLaunch -and !$app.HasExited) -or !(Read-TestStartup)) { throw 'Upgrade with startup enabled failed' }
    Remove-ItemProperty -LiteralPath $run -Name $name
    Invoke-TestSetup $setup '/LANG=en'
    if((Read-TestStartup) -or !(Test-Path "$dir\voluminuss.exe")){throw 'Upgrade failed'}
    'Install and upgrade passed'
}finally{
    if(Test-Path "$dir\unins000.exe"){Invoke-TestSetup "$dir\unins000.exe" ''}
}
if((Test-Path $link) -or (Test-Path $uninstall) -or (Read-TestStartup) -or (Test-Path $dir)){throw 'Uninstall incomplete'}
'Uninstall passed'
