#
#  Zoba
#  crash.ps1
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Temporary: runs the tests of the app again and again, and says where they crash.
param([string]$Out, [int]$Minutes = 14)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
New-Item $Out -ItemType Directory -Force | Out-Null
$made = cargo test --no-run -p zoba-app --lib --message-format=json | ForEach-Object { $_ | ConvertFrom-Json }
$exe = ($made | Where-Object { $_.executable }).executable | Select-Object -Last 1
Write-Host "tests: $exe"
Set-Location crates/zoba-app
$cdb = 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe'
$symbols = "srv*$env:RUNNER_TEMP\symbols*https://msdl.microsoft.com/download/symbols;$(Split-Path $exe)"
# The debugger's own heap would hide things.
$env:_NO_DEBUG_HEAP = '1'
# This is read where it first stops, which is the crash.
Set-Content "$Out\ask.txt" ".lines`n.lastevent`nr`nkn 60`n~*kn 45`nq" -Encoding ascii
$until = (Get-Date).AddMinutes($Minutes)
$runs = 0; $bad = 0
while ((Get-Date) -lt $until -and $bad -lt 4) {
    $both = foreach ($at in 1, 2) {
        $asked = '-g', '-G', '-y', "`"$symbols`"", '-cf', "`"$Out\ask.txt`"", "`"$exe`""
        # At first only what has a graphics card of its own.
        if ($runs -lt 80) { $asked += 'canvas::surface' }
        Start-Process $cdb $asked -PassThru -NoNewWindow -RedirectStandardOutput "$Out\out-$at.txt" -RedirectStandardError "$Out\err-$at.txt"
    }
    foreach ($one in $both) { $null = $one.Handle; $one.WaitForExit() }
    foreach ($at in 1, 2) {
        $runs++
        if (Select-String -Path "$Out\out-$at.txt" -Pattern 'Access violation', '\.\.\. FAILED', 'test result: FAILED' -Quiet) {
            $bad++
            Copy-Item "$Out\out-$at.txt" "$Out\bad-$bad.txt"
        }
    }
}
$well = (Select-String -Path "$Out\out-*.txt" -Pattern 'test result: ok').Count
Write-Host "$runs runs, $bad bad, $well of the last two ended well"
