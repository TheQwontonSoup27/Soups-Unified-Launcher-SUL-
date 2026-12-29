# What does a person see in the first moment of SUL's window: its own purple, or a white flash?
# Starts the program several times and watches two points of its window on the screen, the middle and the title bar, many times a
# second. A flash of one picture lasts about 16 thousandths of a second: too short for a screenshot, long enough for an eye.
# Every start runs in portable mode in its own temporary folder, so it lists no games and touches no one's settings.
# It sees only what is on the screen. If another window lies in front of SUL's, SUL's purple never comes, and that start is counted
# apart: it says nothing about a flash. `-Screen 2` opens SUL on the second screen, where nothing is in the way.
# Works on GitHub's Windows machine and on an ordinary PC (Windows PowerShell or PowerShell 7). It only measures: it fails when no
# window comes, not on a flash.
param([Parameter(Mandatory)][string]$Exe, [int]$Starts = 10, [int]$Milliseconds = 600, [int]$Screen = 0)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

namespace Sul
{
    public static class Eye
    {
        delegate bool Seen(IntPtr window, IntPtr more);
        delegate bool Lit(IntPtr monitor, IntPtr screen, IntPtr box, IntPtr more);
        struct Box { public int Left, Top, Right, Bottom; }
        // SHELLEXECUTEINFO, the way Explorer starts a program.
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct Order
        {
            public int size; public uint how; public IntPtr window; public string verb, file, words, folder; public int show;
            public IntPtr instance, list; public string kind; public IntPtr key; public uint hotKey; public IntPtr monitor, program;
        }

        [DllImport("user32.dll")] static extern bool EnumWindows(Seen seen, IntPtr more);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint program);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int room);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Box box);
        [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
        [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr window);
        [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr window, IntPtr screen);
        [DllImport("user32.dll")] static extern int GetSystemMetrics(int which);
        [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr screen, IntPtr box, Lit lit, IntPtr more);
        [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool ShellExecuteExW(ref Order order);
        [DllImport("kernel32.dll")] static extern int GetProcessId(IntPtr program);
        [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr screen, int x, int y);
        [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr screen);
        [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleBitmap(IntPtr screen, int wide, int high);
        [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr paper, IntPtr picture);
        [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr to, int x, int y, int wide, int high, IntPtr from, int fromX, int fromY, uint how);

        const uint Nothing = 0xFFFFFFFF;
        static IntPtr behind;
        static int left, high;

        // Keeps a picture of the whole screen (all monitors), to know later what was behind the window.
        public static void Remember()
        {
            SetProcessDPIAware();
            left = GetSystemMetrics(76); high = GetSystemMetrics(77);
            int wide = GetSystemMetrics(78), tall = GetSystemMetrics(79);
            IntPtr screen = GetDC(IntPtr.Zero);
            if (behind == IntPtr.Zero)
            {
                behind = CreateCompatibleDC(screen);
                SelectObject(behind, CreateCompatibleBitmap(screen, wide, tall));
            }
            BitBlt(behind, 0, 0, wide, tall, screen, left, high, 0x00CC0020);
            ReleaseDC(IntPtr.Zero, screen);
        }

        // Starts the program so that its window opens on this screen, counted from 1. Gives its number.
        public static int StartOn(string exe, int which)
        {
            List<IntPtr> screens = new List<IntPtr>();
            EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr monitor, IntPtr screen, IntPtr box, IntPtr more) { screens.Add(monitor); return true; }, IntPtr.Zero);
            if (which > screens.Count) throw new ArgumentException("there is no screen " + which);
            Order order = new Order();
            order.size = Marshal.SizeOf(typeof(Order));
            order.how = 0x40 | 0x100 | 0x200000; // give back the program, wait until it runs, on this screen
            order.file = exe;
            order.show = 1;
            order.monitor = screens[which - 1];
            if (!ShellExecuteExW(ref order)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            return GetProcessId(order.program);
        }

        static IntPtr Find(int program, string title)
        {
            IntPtr found = IntPtr.Zero;
            EnumWindows(delegate(IntPtr window, IntPtr more)
            {
                uint owner;
                GetWindowThreadProcessId(window, out owner);
                if (owner != (uint)program) return true;
                StringBuilder text = new StringBuilder(100);
                GetWindowText(window, text, text.Capacity);
                if (text.ToString() != title) return true;
                found = window;
                return false;
            }, IntPtr.Zero);
            return found;
        }

        // A colour as Windows gives it: blue, green, red from high to low.
        static string Name(uint colour)
        {
            if (colour == Nothing) return "nothing";
            uint red = colour & 255, green = (colour >> 8) & 255, blue = (colour >> 16) & 255;
            if (red >= 240 && green >= 240 && blue >= 240) return "white";
            if (Math.Abs((int)red - 0x4d) <= 8 && Math.Abs((int)green - 0x10) <= 8 && Math.Abs((int)blue - 0xb6) <= 8) return "purple";
            return string.Format("#{0:x2}{1:x2}{2:x2}", red, green, blue);
        }

        // One line about one start. `times` in milliseconds after the window showed; `before` is what the screen showed there earlier.
        public static string Say(uint before, double[] times, uint[] middle, uint[] top)
        {
            double white = 0, longest = 0, purple = -1;
            for (int i = 0; i < times.Length; i++)
            {
                double next = i + 1 < times.Length ? times[i + 1] : times[i];
                longest = Math.Max(longest, next - times[i]);
                if (Name(middle[i]) == "white" || Name(top[i]) == "white") white += next - times[i];
                if (purple < 0 && Name(middle[i]) == "purple" && Name(top[i]) == "purple") purple = times[i];
            }
            string first = times.Length == 0 ? "nothing" : Name(middle[0]) + " / " + Name(top[0]);
            string say = purple < 0 ? "cannot tell, SUL's purple never came (is another window in front?)"
                : Name(before) == "white" ? "cannot tell, the screen behind it was white"
                : white > 0 ? string.Format("WHITE for {0:F0} ms", white) : "no white";
            return string.Format("{0}; first seen {1}; purple {2}; looked {3} times, longest gap {4:F0} ms", say, first,
                purple < 0 ? "never" : string.Format("after {0:F0} ms", purple), times.Length, longest);
        }

        // Watches the window of `program` for `length` milliseconds from the moment Windows shows it.
        public static string Watch(int program, string title, int length)
        {
            Stopwatch clock = Stopwatch.StartNew();
            IntPtr window = IntPtr.Zero;
            while (window == IntPtr.Zero)
            {
                if (clock.ElapsedMilliseconds > 30000) return null;
                window = Find(program, title);
            }
            // Both points lie on one upright line of the screen, so one small copy per look gets them from the same picture.
            IntPtr screen = GetDC(IntPtr.Zero), line = CreateCompatibleDC(screen);
            SelectObject(line, CreateCompatibleBitmap(screen, 1, 4000));
            while (!IsWindowVisible(window))
            {
                if (clock.ElapsedMilliseconds > 30000) return null;
            }
            double shown = clock.Elapsed.TotalMilliseconds;
            Box box;
            GetWindowRect(window, out box);
            int x = (box.Left + box.Right) / 2, y = (box.Top + box.Bottom) / 2, bar = box.Top + 12;
            List<double> times = new List<double>();
            List<uint> middle = new List<uint>(), top = new List<uint>();
            while (clock.Elapsed.TotalMilliseconds - shown < length)
            {
                times.Add(clock.Elapsed.TotalMilliseconds - shown);
                BitBlt(line, 0, 0, 1, y - bar + 1, screen, x, bar, 0x00CC0020);
                top.Add(GetPixel(line, 0, 0));
                middle.Add(GetPixel(line, 0, y - bar));
            }
            ReleaseDC(IntPtr.Zero, screen);
            return Say(GetPixel(behind, x - left, y - high), times.ToArray(), middle.ToArray(), top.ToArray());
        }
    }
}
'@

$folder = Join-Path ([System.IO.Path]::GetTempPath()) "sul-first-frames-$PID"
$lines = @()
$white = 0
$unclear = 0
for ($start = 1; $start -le $Starts; $start++) {
    $root = Join-Path $folder $start
    New-Item -ItemType Directory -Path $root | Out-Null
    New-Item -ItemType File -Path (Join-Path $root 'portable.marker') | Out-Null
    $env:SUL_APP_ROOT = $root
    [Sul.Eye]::Remember()
    $app = if ($Screen) { Get-Process -Id ([Sul.Eye]::StartOn($Exe, $Screen)) }
    else { Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput (Join-Path $root 'out.txt') -RedirectStandardError (Join-Path $root 'err.txt') }
    $null = $app.Handle
    $said = [Sul.Eye]::Watch($app.Id, 'Soups Unified Launcher', $Milliseconds)
    if (-not $said) {
        if (-not $app.HasExited) { $app.Kill() }
        Write-Host "::error::no window appeared at start $start"
        exit 1
    }
    if ($said -like 'WHITE*') { $white++ }
    if ($said -like 'cannot tell*') { $unclear++ }
    $lines += "start ${start}: $said"
    Start-Sleep -Milliseconds 1500
    $app.Refresh()
    if (-not $app.HasExited) { $null = $app.CloseMainWindow() }
    if (-not $app.WaitForExit(15000)) { $app.Kill() }
}
$lines = @("White showed in $white of $($Starts - $unclear) starts$(if ($unclear) { ", and $unclear more could not be told" }).") + $lines
$lines | Write-Host
if ($env:GITHUB_ACTIONS) { Write-Host "::notice title=The first moment of the window::$($lines -join '%0A')" }
Remove-Item -Recurse -Force $folder -ErrorAction SilentlyContinue
