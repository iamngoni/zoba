#
#  Zoba
#  crash.ps1
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Temporary: runs the tests of the app again and again, and says where they crash.
param([string]$Out, [int]$Minutes = 12)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
New-Item $Out -ItemType Directory -Force | Out-Null
$key = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps'
New-Item $key -Force | Out-Null
Set-ItemProperty $key DumpFolder $Out -Type ExpandString
Set-ItemProperty $key DumpType 2 -Type DWord
Set-ItemProperty $key DumpCount 6 -Type DWord

$made = cargo test --no-run -p zoba-app --lib --message-format=json | ForEach-Object { $_ | ConvertFrom-Json }
$exe = ($made | Where-Object { $_.executable }).executable | Select-Object -Last 1
Write-Host "tests: $exe"
Set-Location crates/zoba-app
$until = (Get-Date).AddMinutes($Minutes)
$runs = 0; $bad = 0
while ((Get-Date) -lt $until -and $bad -lt 4) {
    $both = foreach ($at in 1, 2) {
        Start-Process $exe -PassThru -NoNewWindow -RedirectStandardOutput "$Out\out-$at.txt" -RedirectStandardError "$Out\err-$at.txt"
    }
    foreach ($one in $both) { $null = $one.Handle; $one.WaitForExit() }
    foreach ($at in 0, 1) {
        $runs++
        if ($both[$at].ExitCode -ne 0) {
            $bad++
            Write-Host ("run {0} ended with 0x{1:x}" -f $runs, $both[$at].ExitCode)
            Copy-Item "$Out\out-$($at + 1).txt" "$Out\bad-$bad.txt"
            Get-Content "$Out\out-$($at + 1).txt" | Select-String 'panicked|FAILED' | Out-Host
        }
    }
}
Write-Host "$runs runs, $bad bad"
Start-Sleep 5
$cdb = 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe'
$env:_NT_SYMBOL_PATH = "srv*$env:RUNNER_TEMP\symbols*https://msdl.microsoft.com/download/symbols"
foreach ($dump in Get-ChildItem $Out -Filter *.dmp) {
    & $cdb -z $dump.FullName -y "$env:_NT_SYMBOL_PATH;$(Split-Path $exe)" -c '.lines; .ecxr; r; kn 60; ~*kn 40; q' *> "$Out\$($dump.BaseName).txt"
    Get-Content "$Out\$($dump.BaseName).txt" | Select-Object -First 130 | Out-Host
    Remove-Item $dump.FullName
}
