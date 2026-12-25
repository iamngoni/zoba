# Temporary: what the trials on Windows share. They have $Out, and set $app and
# $zoba.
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


$work = Join-Path $env:TEMP 'zoba work é'
New-Item $work -ItemType Directory -Force | Out-Null
Set-Location $work
$screen = [Windows.Forms.SystemInformation]::VirtualScreen
Write-Host "screen: $($screen.Width) x $($screen.Height)"
Get-CimInstance Win32_VideoController | Format-List Name, DriverVersion | Out-Host

Step 'nothing is in the way' {
    # Something on GitHub's machines asks for a newer Linux, in a window of its own.
    Get-Process wsl, bash, WindowsTerminal, OpenConsole -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object {
        Write-Host "closing $($_.Name)"; Stop-Process $_ -Force -ErrorAction SilentlyContinue
    }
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

function Finish {
    if ($wrong.Count) { Write-Host "`n$($wrong.Count) things went wrong:"; $wrong | ForEach-Object { Write-Host "- $_" }; exit 1 }
    Write-Host 'All is well.'
}
