# Windows, keys, clicks and pictures for inside.ps1, which loads this file. Keys and clicks go through Windows'
# SendInput, to whatever is in front, so this is for a sandbox and never for a desktop somebody works on.

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class Desktop {
    [StructLayout(LayoutKind.Sequential)]
    struct Mouse { public int X, Y; public uint Data, Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct Key { public ushort Code, Scan; public uint Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Explicit)]
    struct Either { [FieldOffset(0)] public Mouse Mouse; [FieldOffset(0)] public Key Key; }
    [StructLayout(LayoutKind.Sequential)]
    struct Input { public uint Type; public Either What; }
    [StructLayout(LayoutKind.Sequential)]
    public struct Place { public int X, Y; }

    [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] inputs, int size);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr window, ref Place place);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();

    // The size SendInput wants: 40 bytes in a 64-bit process.
    public static int InputSize() { return Marshal.SizeOf(typeof(Input)); }

    static bool Send(Input input) { return SendInput(1, new[] { input }, InputSize()) == 1; }

    // Presses a key or lets it go. The arrows need the flag of the extended keys, else they are the number pad's.
    public static bool KeyTo(ushort code, bool up) {
        uint flags = (up ? 2u : 0u) | (code >= 0x25 && code <= 0x28 ? 1u : 0u);
        var key = new Key { Code = code, Scan = (ushort)MapVirtualKey(code, 0), Flags = flags };
        return Send(new Input { Type = 1, What = new Either { Key = key } });
    }

    // Clicks at a place inside a window, counted in the pixels of a screen at 100 %.
    public static bool ClickIn(IntPtr window, int x, int y) {
        double scale = GetDpiForWindow(window) / 96.0;
        var place = new Place { X = (int)(x * scale), Y = (int)(y * scale) };
        if (!ClientToScreen(window, ref place) || !SetCursorPos(place.X, place.Y)) return false;
        return Send(new Input { What = new Either { Mouse = new Mouse { Flags = 2 } } })
            && Send(new Input { What = new Either { Mouse = new Mouse { Flags = 4 } } });
    }

    // Windows lets a program change the window in front only when it had the last input, so Alt is tapped first.
    public static bool ToFront(IntPtr window) {
        if (GetForegroundWindow() != window) {
            KeyTo(0x12, false);
            KeyTo(0x12, true);
            SetForegroundWindow(window);
            System.Threading.Thread.Sleep(300);
        }
        return GetForegroundWindow() == window;
    }
}
'@
[Desktop]::SetProcessDPIAware() | Out-Null

$keys = @{ Ctrl = 0x11; Enter = 0x0D; Left = 0x25; Down = 0x28; F5 = 0x74 }

function Send-Keys([IntPtr]$window, [string[]]$names) {
    # Presses each key in turn in $window: a name of $keys, a letter, or Ctrl+ and a letter. An error stops the run,
    # since keys sent to another window would make each later step fail for a reason that is not said.
    foreach ($name in $names) {
        if (-not [Desktop]::ToFront($window)) { throw "the window did not come to the front for the key $name" }
        $codes = @($name -split '\+' | ForEach-Object { if ($keys.ContainsKey($_)) { $keys[$_] } else { [int][char]$_.ToUpper() } })
        $sent = @($codes | ForEach-Object { [Desktop]::KeyTo($_, $false) })
        [array]::Reverse($codes)
        $sent += @($codes | ForEach-Object { [Desktop]::KeyTo($_, $true) })
        if ($sent -contains $false) { throw "Windows did not take the key $name" }
        Start-Sleep -Milliseconds 150
    }
}

function Save-Picture([string]$name) {
    # The screen as C:\out\<name>.png.
    try {
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save("$out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
    } catch {
        Add-Error "no picture $name of the screen: $_"
    }
}

function Wait-Until([int]$seconds, [scriptblock]$done) {
    # Whether $done gave true within $seconds.
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $done)) {
        if ($watch.Elapsed.TotalSeconds -ge $seconds) { return $false }
        Start-Sleep -Milliseconds 200
    }
    return $true
}
