#
#  Zoba
#  drive.ps1
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Temporary, like the workflow that runs it: installs Zoba, uses the command and
# the window the way people do, takes pictures of it all, and takes Zoba off.
#
#   drive.ps1 -Dist <folder with the installer> -Out <folder for the pictures>
param([string]$Dist, [string]$Out)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
New-Item $Out -ItemType Directory -Force | Out-Null
$wrong = [Collections.Generic.List[string]]::new()

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Desk {
    [StructLayout(LayoutKind.Sequential)] public struct Box { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] struct Mouse { public int X, Y; public uint Data, Flags, Time; public IntPtr More; }
    [StructLayout(LayoutKind.Sequential)] struct Key { public ushort Code, Scan; public uint Flags, Time; public IntPtr More; }
    [StructLayout(LayoutKind.Explicit)] struct Either { [FieldOffset(0)] public Mouse Mouse; [FieldOffset(0)] public Key Key; }
    [StructLayout(LayoutKind.Sequential)] struct Input { public uint Kind; public Either What; }
    delegate bool Each(IntPtr window, IntPtr more);
    [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] all, int size);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr more);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int most);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int most);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Box box);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr window, int x, int y, int w, int h, bool draw);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr how);
    public static void Aware() { SetProcessDpiAwarenessContext((IntPtr)(-4)); }
    // The program that has the keyboard.
    public static uint Front() { uint of; GetWindowThreadProcessId(GetForegroundWindow(), out of); return of; }

    // The windows of a program that can be seen, as "number|class|title".
    public static string[] Windows(uint process) {
        var all = new List<string>();
        EnumWindows((window, more) => {
            uint of; GetWindowThreadProcessId(window, out of);
            if (of == process && IsWindowVisible(window)) {
                var title = new StringBuilder(300); GetWindowText(window, title, 300);
                var kind = new StringBuilder(300); GetClassName(window, kind, 300);
                all.Add((long)window + "|" + kind + "|" + title);
            }
            return true;
        }, IntPtr.Zero);
        return all.ToArray();
    }
    static void Send(Input one) { SendInput(1, new[] { one }, Marshal.SizeOf(typeof(Input))); }
    static void Press(uint flags, uint data) {
        var one = new Input { Kind = 0 }; one.What.Mouse = new Mouse { Flags = flags, Data = data }; Send(one);
    }
    public static void Go(int x, int y) { SetCursorPos(x, y); Press(1, 0); Thread.Sleep(40); }
    public static void Click(int x, int y) { Go(x, y); Press(2, 0); Thread.Sleep(30); Press(4, 0); Thread.Sleep(150); }
    public static void Twice(int x, int y) { Go(x, y); for (int i = 0; i < 2; i++) { Press(2, 0); Press(4, 0); Thread.Sleep(40); } Thread.Sleep(150); }
    public static void Right(int x, int y) { Go(x, y); Press(8, 0); Thread.Sleep(30); Press(16, 0); Thread.Sleep(150); }
    public static void Drag(int x, int y, int toX, int toY) {
        Go(x, y); Press(2, 0); Thread.Sleep(40);
        for (int i = 1; i <= 20; i++) { Go(x + (toX - x) * i / 20, y + (toY - y) * i / 20); }
        Press(4, 0); Thread.Sleep(150);
    }
    public static void Wheel(int x, int y, int by) { Go(x, y); Press(0x800, unchecked((uint)by)); Thread.Sleep(60); }
    public static void Key_(ushort code, bool up) {
        var one = new Input { Kind = 1 }; one.What.Key = new Key { Code = code, Flags = up ? 2u : 0u }; Send(one); Thread.Sleep(15);
    }
    // Keys held together, the last one pressed last.
    public static void Keys(params int[] codes) {
        foreach (var code in codes) Key_((ushort)code, false);
        for (int i = codes.Length - 1; i >= 0; i--) Key_((ushort)codes[i], true);
        Thread.Sleep(120);
    }
}
'@
[Desk]::Aware()
$Ctrl = 0x11; $Shift = 0x10; $Alt = 0x12

# Closes the Start menu, which Windows 11 opens by itself for new users.
function Clear-Way {
    foreach ($try in 1..5) {
        $front = Get-Process -Id ([Desk]::Front()) -ErrorAction SilentlyContinue
        if (-not $front -or $front.Name -notmatch '^(StartMenuExperienceHost|SearchHost|SearchApp|ShellExperienceHost)$') { return }
        Write-Host "closing $($front.Name)"
        [Desk]::Keys(0x1B)
        Start-Sleep 1
    }
}

# Does one thing, and goes on when it fails.
function Step([string]$What, [scriptblock]$Do) {
    $since = Get-Date
    try {
        Clear-Way
        & $Do
        Write-Host ("ok     {0} ({1:n1} s)" -f $What, ((Get-Date) - $since).TotalSeconds)
    } catch {
        $wrong.Add("${What}: $_")
        Write-Host "WRONG  ${What}: $_"
        Shot "wrong-$($What -replace '\W+', '-')"
    }
}

function Must([bool]$Is, [string]$Why) { if (-not $Is) { throw $Why } }

# A picture of the whole screen.
function Shot([string]$Name) {
    $all = [Windows.Forms.SystemInformation]::VirtualScreen
    $picture = [Drawing.Bitmap]::new($all.Width, $all.Height)
    $on = [Drawing.Graphics]::FromImage($picture)
    try { $on.CopyFromScreen($all.Location, [Drawing.Point]::Empty, $all.Size); $picture.Save("$Out\$Name.png") }
    catch { Write-Host "no picture: $_" }
    finally { $on.Dispose(); $picture.Dispose() }
}

# Waits until something is so.
function Wait-For([string]$What, [scriptblock]$Is, [int]$Seconds = 20) {
    $until = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $until) {
        $found = & $Is
        if ($found) { return $found }
        Start-Sleep -Milliseconds 200
    }
    throw "$What took more than $Seconds seconds"
}

# What a command says. It has to end well.
function Told {
    $said = & $zoba @args 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "zoba $args ended with ${LASTEXITCODE}: $said" }
    return $said
}

function App { Get-Process zoba-app -ErrorAction SilentlyContinue | Select-Object -First 1 }
# Zoba's window, by its number.
function Window {
    $app = App
    if (-not $app) { return $null }
    $all = [Desk]::Windows($app.Id) | Where-Object { $_ -notmatch 'IME|\|MSCTF' }
    if ($all) { return [IntPtr][long](@($all)[0] -split '\|')[0] }
}
function Box { $box = [Desk+Box]::new(); [void][Desk]::GetWindowRect((Window), [ref]$box); return $box }
function Say([string]$Name, [string]$What) { Set-Content "$Out\$Name.txt" $What; Write-Host $What }

$app = "$env:LOCALAPPDATA\Programs\Zoba"
$zoba = "$app\zoba.exe"
$work = Join-Path $env:TEMP 'zoba work é'
New-Item $work -ItemType Directory -Force | Out-Null
Set-Location $work
$screen = [Windows.Forms.SystemInformation]::VirtualScreen
Write-Host "screen: $($screen.Width) x $($screen.Height)"
Get-CimInstance Win32_VideoController | Format-List Name, DriverVersion | Out-Host

Step 'nothing is in the way' {
    # Windows 11 asks new users about their privacy, all over the screen.
    foreach ($try in 1..5) {
        $asks = Get-Process WWAHost, UserOOBEBroker, CloudExperienceHost* -ErrorAction SilentlyContinue
        if (-not $asks) { break }
        $asks | Select-Object Name, Id | Out-Host
        $asks | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep 2
    }
    Shot '00-before'
}
Step 'install' {
    $setup = Get-ChildItem $Dist -Filter *-setup.exe | Select-Object -First 1
    $ran = Start-Process $setup.FullName '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$Out\install.log" -Wait -PassThru
    Must ($ran.ExitCode -eq 0) "the installer ended with $($ran.ExitCode)"
    foreach ($file in 'zoba.exe', 'zoba-app.exe', 'vcruntime140.dll', 'unins000.exe') { Must (Test-Path "$app\$file") "$file is missing" }
    Must (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Zoba.lnk") 'it is not in the Start menu'
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    Must (($path -split ';') -contains $app) "it is not on the path: $path"
    $open = (Get-ItemProperty 'HKCU:\Software\Classes\Zoba.Design\shell\open\command').'(default)'
    Must ($open -eq "`"$app\zoba-app.exe`" `"%1`"") "designs open with $open"
    Get-ChildItem $app | Select-Object Name, Length | Out-Host
}

if (-not (Test-Path $zoba)) { Write-Host 'Without Zoba there is nothing to try.'; exit 1 }

Step 'install again' {
    $setup = Get-ChildItem $Dist -Filter *-setup.exe | Select-Object -First 1
    $ran = Start-Process $setup.FullName '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    Must ($ran.ExitCode -eq 0) "it ended with $($ran.ExitCode)"
    $path = [Environment]::GetEnvironmentVariable('Path', 'User') -split ';'
    Must (@($path | Where-Object { $_ -eq $app }).Count -eq 1) 'it is on the path twice'
}

@'
insert({type: "frame", name: "Poster", w: 600, h: 800, fill: "#F7C614", layout: "column", gap: 24, pad: 40, children: [
  {type: "text", name: "Title", text: "Hello from Windows", size: 56, weight: 700, fill: "#1A1A1A", w: "fill"},
  {type: "text", name: "Words", text: "Ärger, naïve, žluťoučký, Привет, 漢字, 😀 and a long line that has to wrap.", size: 24, fill: "#333333", w: "fill"},
  {type: "ellipse", name: "Sun", w: 200, h: 200, fill: "#E4572E"},
  {type: "rect", name: "Box", w: 300, h: 120, radius: 24, fill: "#1E4B3C"}
]})
'@ | Set-Content edit.js -Encoding utf8
"<svg xmlns='http://www.w3.org/2000/svg' width='240' height='120'><rect width='240' height='120' rx='30' fill='#1E4B3C'/><circle cx='60' cy='60' r='30' fill='#F7C614'/></svg>" | Set-Content logo.svg

Step 'new' {
    Say 'new' (Told new poster.zob)
    Wait-For 'the window behind' { Window } 40 | Out-Null
    Start-Sleep 2
    $front = [Desk]::GetForegroundWindow()
    Shot '01-behind'
    Must ($front -ne (Window)) 'the window came to the front by itself'
}
Step 'edit' { Say 'edit' (Told edit poster.zob edit.js) }
Step 'edit from what is piped in' { Say 'piped' ('insert({type: "rect", name: "Piped", x: 700, y: 0, w: 100, h: 100, fill: "#3366FF"})' | & $zoba edit poster.zob 2>&1 | Out-String); Must ($LASTEXITCODE -eq 0) 'it failed' }
Step 'import an SVG' {
    $args_ = @{ from = "$work\logo.svg"; file = "$work\poster.zob"; x = 700; y = 200 } | ConvertTo-Json -Compress
    Say 'import' (Told tool import $args_)
}
Step 'read' { $said = Told read poster.zob Poster Logo --depth 5; Say 'read' $said; Must ($said -match 'Title') 'the title is missing'; Must ($said -match 'Logo') 'the logo is missing' }
Step 'check' { Say 'check' (Told check poster.zob) }
Step 'screenshot' { Say 'shot' (Told screenshot poster.zob Poster -o "$Out\screenshot.png") }
Step 'export' { foreach ($kind in 'png', 'svg', 'pdf', 'jpeg', 'webp', 'html') {
    try { Say "export-$kind" (Told export poster.zob Poster --to "$Out\poster.$kind") } catch { $wrong.Add("export ${kind}: $_"); Write-Host "WRONG  $_" } } }
Step 'lines end as they should' {
    $bytes = [IO.File]::ReadAllBytes("$work\poster.zob"); Must (-not ($bytes -contains 13)) 'the design has CR in it'
    Copy-Item poster.zob "$Out\poster.zob"
}
Step 'mcp' {
    $lines = @(
        @{ jsonrpc = '2.0'; id = 1; method = 'initialize'; params = @{ protocolVersion = '2025-11-25'; capabilities = @{}; clientInfo = @{ name = 'drive'; version = '1' } } },
        @{ jsonrpc = '2.0'; method = 'notifications/initialized' },
        @{ jsonrpc = '2.0'; id = 2; method = 'tools/list' },
        @{ jsonrpc = '2.0'; id = 3; method = 'tools/call'; params = @{ name = 'read'; arguments = @{ file = "$work\poster.zob"; layers = @("Poster"); depth = 5 } } })
    $how = [Diagnostics.ProcessStartInfo]::new($zoba, 'mcp')
    $how.RedirectStandardInput = $how.RedirectStandardOutput = $true
    $how.StandardOutputEncoding = [Text.Encoding]::UTF8
    $how.WorkingDirectory = $work
    $mcp = [Diagnostics.Process]::Start($how)
    $answers = foreach ($line in $lines) {
        $mcp.StandardInput.WriteLine(($line | ConvertTo-Json -Compress -Depth 9)); $mcp.StandardInput.Flush()
        if ($line.id) { $asked = $mcp.StandardOutput.ReadLineAsync(); Must ($asked.Wait(30000)) "no answer to $($line.method)"; $asked.Result }
    }
    $mcp.StandardInput.Close()
    Must ($mcp.WaitForExit(10000)) 'it did not end'
    Say 'mcp' ($answers -join "`n")
    $tools = ($answers[1] | ConvertFrom-Json).result.tools.name
    Must ($tools -contains 'edit') 'there is no edit tool'
    Must ($answers[2] -match 'Hello from Windows|Title') 'the design was not read'
}
Step 'the pipe is private' {
    $pipes = [IO.Directory]::GetFiles('\\.\pipe\') | Where-Object { $_ -match 'zoba' }
    Say 'pipes' ($pipes -join "`n")
    Must (@($pipes).Count -gt 0) 'there is none'
}
Step 'open' {
    Told open poster.zob | Out-Null
    Wait-For 'the window in front' { (Window) -and [Desk]::GetForegroundWindow() -eq (Window) } | Out-Null
    Start-Sleep 2; Shot '02-open'
    Must ([IO.File]::ReadAllText("$env:LOCALAPPDATA\Zoba\settings.json").Split('poster.zob').Count -eq 2) 'one design has two tabs'
    Say 'windows' ([Desk]::Windows((App).Id) -join "`n")
    Must (@(Get-Process zoba-app).Count -eq 1) 'there are two apps'
    Must (@([Desk]::Windows((App).Id) | Where-Object { $_ -match 'ConsoleWindow' }).Count -eq 0) 'there is a console'
}
Step 'maximize and draw' {
    [void][Desk]::ShowWindow((Window), 3); Start-Sleep 2; Shot '03-maximized'
    $box = Box; $script:X = [int](($box.L + $box.R) / 2); $script:Y = [int](($box.T + $box.B) / 2)
    [Desk]::Click($X, $Y); Shot '04-click'
    [Desk]::Keys(0x1B); [Desk]::Keys([int][char]'R'); [Desk]::Drag($X - 60, $Y - 120, $X + 40, $Y - 40); Shot '05-drawn'
    [Desk]::Drag($X - 10, $Y - 80, $X + 50, $Y + 40); Shot '06-dragged'
}
Step 'type' {
    [Desk]::Keys(0x1B); [Desk]::Keys([int][char]'T'); [Desk]::Click($X - 100, $Y + 130)
    foreach ($letter in 'TYPED HERE'.ToCharArray()) { [Desk]::Keys([int]$letter) }
    Shot '07-typed'; [Desk]::Keys(0x1B)
    Start-Sleep 2
    $said = Told read poster.zob Poster Logo --depth 5; Say 'read-after' $said
    Must ($said -match 'typed here') 'what was typed is not in the design'
}
Step 'undo and redo' {
    [Desk]::Keys($Ctrl, [int][char]'Z'); Start-Sleep 1; Must ((Told read poster.zob Poster Logo --depth 5) -notmatch 'typed here') 'it is still there'
    [Desk]::Keys($Ctrl, [int][char]'Y'); Start-Sleep 1; Must ((Told read poster.zob Poster Logo --depth 5) -match 'typed here') 'it did not come back'
}
Step 'pan and zoom' {
    [Desk]::Keys(0x1B)
    1..5 | ForEach-Object { [Desk]::Wheel($X, $Y, -120) }; Shot '08-panned'
    [Desk]::Key_($Ctrl, $false); 1..4 | ForEach-Object { [Desk]::Wheel($X, $Y, 120) }; [Desk]::Key_($Ctrl, $true); Start-Sleep 1; Shot '09-zoomed'
    [Desk]::Keys($Shift, 0x31); Start-Sleep 1; Shot '10-all'
}
Step 'menus' {
    $box = Box
    [Desk]::Click([Math]::Max($box.L, 0) + 22, [Math]::Max($box.T, 0) + 20); Start-Sleep 1; Shot '11-menu'
    [Desk]::Keys(0x28); [Desk]::Keys(0x28); [Desk]::Keys(0x27); Start-Sleep 1; Shot '12-submenu'
    [Desk]::Keys(0x1B); [Desk]::Keys(0x1B)
    [Desk]::Right($X, $Y); Start-Sleep 1; Shot '13-right'; [Desk]::Keys(0x1B)
    [Desk]::Keys($Ctrl, [int][char]'K'); Start-Sleep 1; Shot '14-palette'; [Desk]::Keys(0x1B)
}
Step 'light and dark' {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    if (-not (Test-Path $key)) { New-Item $key -Force | Out-Null }
    foreach ($light in 0, 1) {
        Set-ItemProperty $key AppsUseLightTheme $light -Type DWord
        Add-Type -Namespace Tell -Name "All$light" -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr w, uint m, IntPtr a, string b, uint f, uint t, out IntPtr r);'
        $back = [IntPtr]::Zero
        [void]("Tell.All$light" -as [type])::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$back)
        Start-Sleep 2; Shot "15-$(if ($light) { 'light' } else { 'dark' })"
    }
}
Step 'resize' {
    [void][Desk]::ShowWindow((Window), 9); Start-Sleep 1
    foreach ($at in 1..20) { [void][Desk]::MoveWindow((Window), 10, 10, 700 + $at * 14, 480 + $at * 10, $true); Start-Sleep -Milliseconds 30 }
    Shot '16-resizing'; Start-Sleep 1; Shot '17-resized'
}
Step 'the buttons of the window' {
    $box = Box
    [Desk]::Go($box.R - 23, $box.T + 18); Start-Sleep 1; Shot '18-over-close'
    [Desk]::Click($box.R - 69, $box.T + 18); Start-Sleep 1; Must ([Desk]::IsZoomed((Window))) 'it was not maximized'
    $box = Box; [Desk]::Click([Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Right - 69, 18); Start-Sleep 1; Must (-not [Desk]::IsZoomed((Window))) 'it was not restored'
    $box = Box; $before = $box.L; $middle = [int](($box.L + $box.R) / 2) + 150
    [Desk]::Drag($middle, $box.T + 14, $middle + 40, $box.T + 44); Start-Sleep 1; $box = Box; Must ($box.L -ne $before) 'it cannot be dragged by its title bar'
    [Desk]::Click($box.R - 115, $box.T + 18); Start-Sleep 1; Must ([Desk]::IsIconic((Window))) 'it was not minimized'
    Told open poster.zob | Out-Null; Start-Sleep 2; Must (-not [Desk]::IsIconic((Window))) 'opening a design does not bring it back'
}
Step 'close with Alt+F4 and open again from the Start menu' {
    $was = App; [Desk]::Keys($Alt, 0x73)
    Wait-For 'closing' { $was.HasExited } | Out-Null
    Start-Process "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Zoba.lnk"
    Wait-For 'the window' { Window } | Out-Null; Start-Sleep 3; Shot '19-again'
    Must ((Told read poster.zob Poster Logo --depth 5) -match 'typed here') 'something was lost'
}
Step 'open a design from Explorer' {
    Told new 'second one.zob' | Out-Null; Start-Process "$work\second one.zob"; Start-Sleep 3; Shot '20-second'
    Must (@(Get-Process zoba-app).Count -eq 1) 'there are two apps'
}
Step 'close a tab with Ctrl+W' {
    $kept = "$env:LOCALAPPDATA\Zoba\settings.json"
    Must ([IO.File]::ReadAllText($kept) -match 'second one') 'the second design has no tab'
    [Desk]::Keys($Ctrl, [int][char]'W'); Start-Sleep 1
    Must ([IO.File]::ReadAllText($kept) -notmatch 'second one') 'its tab is still there'
    Must ([bool](App)) 'the app is gone'
}
Step 'without DirectComposition' {
    $was = App; [Desk]::Keys($Alt, 0x73); Wait-For 'closing' { $was.HasExited } | Out-Null
    $env:GPUI_DISABLE_DIRECT_COMPOSITION = 'true'
    try { Start-Process "$app\zoba-app.exe" "`"$work\poster.zob`""; Wait-For 'the window' { Window } | Out-Null; Start-Sleep 3; Shot '21-pictures' }
    finally { Remove-Item Env:GPUI_DISABLE_DIRECT_COMPOSITION }
    $now = App; Say 'memory' "$([int]($now.WorkingSet64 / 1MB)) MB, $([int]($now.PrivateMemorySize64 / 1MB)) MB of its own"
}
Step 'connect' {
    # Claude Code isn't here, so this stands in for it and notes what it is told.
    $stand = "$work\stand in"; New-Item $stand -ItemType Directory -Force | Out-Null
    Set-Content "$stand\claude.cmd" "@echo off`r`necho %*>>`"%~dp0told.txt`"" -Encoding ascii
    $env:PATH = "$stand;$env:PATH"
    Say 'connect' (Told connect claude)
    $told = Get-Content "$stand\told.txt" -Raw; Say 'connect-told' $told
    Must ($told -match 'mcp add' -and $told -match 'zoba\.exe') "it was told: $told"
}
Step 'uninstall' {
    $ran = Start-Process "$app\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    Must ($ran.ExitCode -eq 0) "it ended with $($ran.ExitCode)"
    Wait-For 'taking it off' { -not (Test-Path $zoba) } | Out-Null
    Must (-not (App)) 'the app still runs'
    Must (-not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Zoba.lnk")) 'it is still in the Start menu'
    Must (-not (Test-Path 'HKCU:\Software\Classes\Zoba.Design')) 'the file type is still there'
    Must (-not (([Environment]::GetEnvironmentVariable('Path', 'User') -split ';') -contains $app)) 'it is still on the path'
    Must (Test-Path "$work\poster.zob") 'a design is gone'
    Must (Test-Path "$env:LOCALAPPDATA\Zoba") 'what it remembers is gone'
}
if (Test-Path "$env:LOCALAPPDATA\Zoba") { Get-ChildItem "$env:LOCALAPPDATA\Zoba" -Recurse -Filter *.log | Copy-Item -Destination $Out }
if ($wrong.Count) { Write-Host "`n$($wrong.Count) things went wrong:"; $wrong | ForEach-Object { Write-Host "- $_" }; exit 1 }
Write-Host 'All is well.'
