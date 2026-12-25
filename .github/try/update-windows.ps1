# Temporary: has Zoba update itself on Windows, in every way there is.
#
#   update-windows.ps1 -Trial <folder from two.sh> -Out <folder for what comes of it>
param([string]$Trial, [string]$Out)
. "$PSScriptRoot\common.ps1"
$old = ([regex]'(?m)^version = "(.*)"').Match([IO.File]::ReadAllText("$PSScriptRoot\..\..\Cargo.toml")).Groups[1].Value
$new = '9.0.0'
$data = "$env:LOCALAPPDATA\Zoba"
$kept = "$data\settings.json"
$installed = "$env:LOCALAPPDATA\Programs\Zoba"
$folder = "$env:USERPROFILE\My Zoba"
$app = $installed
$zoba = "$app\zoba.exe"

$served = Start-Process python '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', "`"$Trial\site`"" `
    -RedirectStandardError "$Out\asked.txt" -PassThru -WindowStyle Hidden
Wait-For 'the server' { try { Invoke-WebRequest http://127.0.0.1:8765/releases/latest/download/SHA256SUMS -UseBasicParsing } catch { $null } } | Out-Null

function Is([string]$Version) { $said = & $zoba --version; Must ($said -eq "zoba $Version") "it is $said and not $Version" }
function Settings { if (Test-Path $kept) { Get-Content $kept -Raw | ConvertFrom-Json } }
function Looked { $own = Settings; if ($own) { $own.updates.looked } }
# Has it look again when it is started, with its window in a place that is known.
function Forget([string]$When = 'by-itself') {
    New-Item $data -ItemType Directory -Force | Out-Null
    $own = Settings
    if (-not $own) { $own = [pscustomobject]@{} }
    $updates = [pscustomobject]@{ when = $When; looked = $null; ran = if ($own.updates) { $own.updates.ran } else { $null }; told = $null }
    $own | Add-Member updates $updates -Force
    $own | Add-Member window @(20, 20, 960, 640) -Force
    [IO.File]::WriteAllText($kept, ($own | ConvertTo-Json -Depth 9))
}
function Leave {
    Get-Process zoba-app, zoba -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep 1
}
function Clean {
    Get-ChildItem $app | Select-Object Name, Length | Out-Host
    Get-ChildItem "$data\Updates" -ErrorAction SilentlyContinue | Out-Host
    Must (-not (Get-ChildItem $app -Filter *.old)) 'old programs are still there'
    Must (-not (Test-Path "$data\Updates\room")) 'the room is still there'
    Must (-not (Get-ChildItem "$data\Updates" -Filter Zoba-*)) 'the file is still there'
}
function Install-Old {
    Leave
    $setup = Get-ChildItem "$Trial\old" -Filter *-setup.exe | Select-Object -First 1
    if ($app -eq $installed) {
        $ran = Start-Process $setup.FullName '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
        Must ($ran.ExitCode -eq 0) "the installer ended with $($ran.ExitCode)"
    } else {
        if (Test-Path $app) { Remove-Item $app -Recurse -Force }
        $zip = Get-ChildItem "$Trial\old" -Filter *.zip | Select-Object -First 1
        Expand-Archive $zip.FullName "$work\zip" -Force
        Move-Item "$work\zip\Zoba" $app
    }
    Is $old
}
# What a command says that has to fail.
function Refused {
    $said = & $zoba @args 2>&1 | Out-String
    Must ($LASTEXITCODE -ne 0) "zoba $args went well: $said"
    return $said
}
# Clicks on what is blue at the right end of the window, between two heights: the
# sign, or the button in the card under it.
function Click-Blue([int]$From, [int]$To) {
    $box = Box
    $picture = [Drawing.Bitmap]::new(330, $To - $From)
    $on = [Drawing.Graphics]::FromImage($picture)
    $left = $box.R - 330; $top = $box.T + $From
    $on.CopyFromScreen($left, $top, 0, 0, $picture.Size)
    $on.Dispose()
    $xs = @(); $ys = @()
    for ($y = 0; $y -lt $picture.Height; $y += 2) { for ($x = 0; $x -lt $picture.Width; $x += 2) {
        $ink = $picture.GetPixel($x, $y)
        $light = [Math]::Abs($ink.R - 0x2D) + [Math]::Abs($ink.G - 0x6B) + [Math]::Abs($ink.B - 0xFF)
        $dark = [Math]::Abs($ink.R - 0x5B) + [Math]::Abs($ink.G - 0x9B) + [Math]::Abs($ink.B - 0xFF)
        if ($light -lt 24 -or $dark -lt 24) { $xs += $x; $ys += $y }
    } }
    $picture.Dispose()
    Must ($xs.Count -gt 100) "nothing is blue there ($($xs.Count))"
    # The middle one, because words can be blue too.
    $x = $left + ($xs | Sort-Object)[[int]($xs.Count / 2)]; $y = $top + ($ys | Sort-Object)[[int]($ys.Count / 2)]
    Write-Host "blue at $x, $y"
    [Desk]::Click($x, $y); Start-Sleep 1
}
function Restarts([string]$Name) {
    Told open poster.zob | Out-Null
    Wait-For 'looking' { Looked } 90 | Out-Null
    Start-Sleep 1; Shot "$Name-ready"
    Click-Blue 0 40
    Shot "$Name-card"
    $before = (App).Id
    Click-Blue 45 250
    Shot "$Name-restarting"
    Wait-For 'the new one' { $now = App; $now -and $now.Id -ne $before -and (Window) } 90 | Out-Null
    Start-Sleep 5; Shot "$Name-after"
    Is $new
    Must ((Told read poster.zob Poster --depth 5) -match 'Hello from here') 'the design is gone'
    Must (@(Get-Process zoba-app).Count -eq 1) 'there are two apps'
    if (Test-Path "$data\Updates\room\setup.log") { Copy-Item "$data\Updates\room\setup.log" "$Out\$Name-setup.log" }
    Clean
}
function Quits([string]$Name) {
    Start-Process "$app\zoba-app.exe" "`"$work\poster.zob`""
    Wait-For 'the window' { Window } 40 | Out-Null
    Wait-For 'looking' { Looked } 90 | Out-Null
    Start-Sleep 1
    Is $old
    [void][Desk]::SetForegroundWindow((Window))
    $was = App; $since = Get-Date
    [Desk]::Keys($Alt, 0x73)
    Start-Sleep 1; Shot "$Name-quitting"
    Wait-For 'going' { $was.HasExited } 90 | Out-Null
    Write-Host "it went after $([int]((Get-Date) - $since).TotalSeconds) seconds"
    Is $new
    Start-Process "$app\zoba-app.exe" "`"$work\poster.zob`""
    Wait-For 'the window' { Window } 40 | Out-Null
    Start-Sleep 4; Shot "$Name-again"
    Must ((Told read poster.zob Poster --depth 5) -match 'Hello from here') 'the design is gone'
    Clean
}
function Damage([string]$Ending) {
    $file = Get-ChildItem "$Trial\site\releases\download\v$new" -Filter "*$Ending" | Select-Object -First 1
    Copy-Item $file.FullName "$Trial\kept"
    $own = [IO.File]::Open($file.FullName, 'Open', 'ReadWrite')
    $own.Position = [long]($own.Length / 2); $byte = $own.ReadByte(); $own.Position--; $own.WriteByte($byte -bxor 1); $own.Dispose()
    try { $said = Refused update } finally { Copy-Item "$Trial\kept" $file.FullName -Force }
    Must ($said -match "isn't what was published") "it said: $said"
    Is $old
}
function By-Command {
    $said = Told update; Write-Host $said
    Must ($said -match "Zoba is $([regex]::Escape($new)) now") "it said: $said"
    Is $new
    Must ((Told update) -match 'is the newest') 'it does not know that it is the newest'
    Clean
}

Copy-Item "$PSScriptRoot\edit.js" .
foreach ($way in 'installed', 'folder') {
    if ($way -eq 'folder') { $app = $folder; $zoba = "$app\zoba.exe" }
    $ending = if ($way -eq 'installed') { '-setup.exe' } else { '.zip' }
    Step "$way, install" { Install-Old; Shot '00-before' }
    Step "$way, check" { $said = Told update --check; Write-Host $said; Must ($said -match "Zoba 9.0.0 is out, and this is $old") 'it says nothing'; Is $old }
    Step "$way, damaged" { Damage $ending }
    Step "$way, by command" { By-Command }
    Step "$way, install again" { Install-Old; Forget }
    Step "$way, begin" { if (-not (Test-Path poster.zob)) { Told new poster.zob | Out-Null; Told edit poster.zob edit.js | Out-Null } else { Told read poster.zob | Out-Null } }
    Step "$way, refuses while it is open" { Must ((Refused update) -match 'Zoba is open') 'it does not say why'; Is $old }
    Step "$way, restart" { Restarts "01-$way" }
    Step "$way, install once more" { Install-Old; Forget }
    Step "$way, quit" { Quits "02-$way" }
}
Step 'only when asked' {
    Install-Old; Forget 'asked'
    $asked = @(Select-String SHA256SUMS "$Out\asked.txt").Count
    Start-Process "$app\zoba-app.exe" "`"$work\poster.zob`""
    Wait-For 'the window' { Window } 40 | Out-Null
    Start-Sleep 8
    Must (@(Select-String SHA256SUMS "$Out\asked.txt").Count -eq $asked) 'it looked'
    [void][Desk]::SetForegroundWindow((Window)); Start-Sleep 1
    [Desk]::Keys($Alt, 0x73); Wait-For 'going' { -not (App) } | Out-Null
    Is $old
}
Step 'taking it off leaves nothing' {
    Leave
    $app = $installed; $zoba = "$app\zoba.exe"
    # Somebody still uses the old one.
    Set-Content "$app\zoba.exe.1.old" 'left'
    $ran = Start-Process "$app\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    Must ($ran.ExitCode -eq 0) "it ended with $($ran.ExitCode)"
    Wait-For 'taking it off' { -not (Test-Path $app) } | Out-Null
}
Stop-Process $served.Id -Force
if (Test-Path "$data\Updates") { Get-ChildItem "$data\Updates" -Recurse | Select-Object FullName, Length | Out-Host }
Finish
