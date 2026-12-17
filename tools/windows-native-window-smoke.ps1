# Capture actual client pixels and click the OCR-verified native game Quit control.
param(
    [Parameter(Mandatory)][int]$GamePid,
    [Parameter(Mandatory)][string]$Output,
    [Parameter(Mandatory)][string]$GameLog
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows' -or -not [Environment]::UserInteractive) {
    throw 'Only run this foreground probe on a disposable interactive Windows Actions runner.'
}
$out = (New-Item -ItemType Directory -Force -Path $Output).FullName
$game = Get-Process -Id $GamePid
if ($game.ProcessName -ne 'Game' -or $game.SessionId -ne (Get-Process -Id $PID).SessionId) {
    throw 'Unexpected target process or desktop session.'
}
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class BevyNativeSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w, out Rect r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr w, ref Point p);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr w, int command);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpiContext);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point point);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point point);
    // INPUT contains a union; MOUSEINPUT is its largest member on Win32 and Win64.
    [StructLayout(LayoutKind.Sequential)]
    public struct MouseInput {
        public int Dx, Dy;
        public uint MouseData, Flags, Time;
        public UIntPtr ExtraInfo;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct Input {
        public uint Type;
        public MouseInput Mouse;
    }
    [DllImport("user32.dll", SetLastError = true)]
    private static extern uint SendInput(uint count, [In] Input[] inputs, int inputSize);
    public static void SendLeftButton(bool down) {
        var input = new Input { Type = 0, Mouse = new MouseInput { Flags = down ? 2u : 4u } };
        if (SendInput(1, new[] { input }, Marshal.SizeOf(typeof(Input))) != 1) {
            var code = Marshal.GetLastWin32Error();
            throw new InvalidOperationException("SendInput rejected mouse " + (down ? "down" : "up") +
                "; Win32 error " + code);
        }
    }
}
'@
$oldDpi = [BevyNativeSmoke]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
if ($oldDpi -eq [IntPtr]::Zero) { throw 'Could not set physical-pixel DPI context.' }
try {
    $ocr = Join-Path $PSScriptRoot 'windows-smoke-ocr.ps1'
    $ocrHost = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    $hudPath = Join-Path $out 'topbar.png'
    $until = [DateTime]::UtcNow.AddSeconds(35)
    $win = [IntPtr]::Zero
    while ([DateTime]::UtcNow -lt $until) {
        $game.Refresh()
        if ($game.HasExited) { throw 'Game exited before Quit.' }
        $current = $game.MainWindowHandle
        if ($current -eq [IntPtr]::Zero -or $game.MainWindowTitle -ne 'FirstLight') {
            Start-Sleep -Milliseconds 400
            continue
        }
        if ($win -ne $current) {
            $win = $current
            [void][BevyNativeSmoke]::ShowWindowAsync($win, 3)
        }
        [void][BevyNativeSmoke]::SetForegroundWindow($win)
        Start-Sleep -Milliseconds 400
        if ([BevyNativeSmoke]::GetForegroundWindow() -ne $win -or [BevyNativeSmoke]::IsIconic($win)) { continue }
        $rect = [BevyNativeSmoke+Rect]::new()
        $origin = [BevyNativeSmoke+Point]::new()
        if (-not [BevyNativeSmoke]::GetClientRect($win,[ref]$rect) -or
            -not [BevyNativeSmoke]::ClientToScreen($win,[ref]$origin)) { throw 'Could not read client geometry.' }
        $bounds = [System.Drawing.Rectangle]::new($origin.X,$origin.Y,$rect.Right,$rect.Bottom)
        $visible = [System.Drawing.Rectangle]::Intersect([System.Windows.Forms.Screen]::FromHandle($win).WorkingArea, $bounds)
        if ($visible.Width -lt 420 -or $visible.Height -lt 300 -or $visible.Top -ne $origin.Y) {
            throw "Unexpected visible client geometry: $visible"
        }
        $frame = [System.Drawing.Bitmap]::new($visible.Width,$visible.Height)
        try {
            $g = [System.Drawing.Graphics]::FromImage($frame)
            try { $g.CopyFromScreen($visible.Location,[System.Drawing.Point]::Empty,$visible.Size) }
            finally { $g.Dispose() }
            if ([BevyNativeSmoke]::GetForegroundWindow() -ne $win) { continue }
            $frame.Save((Join-Path $out 'last-client.png'),[System.Drawing.Imaging.ImageFormat]::Png)
            $colors = [System.Collections.Generic.HashSet[int]]::new()
            for ($y=110; $y -lt ($frame.Height-18); $y+=7) {
                for ($x=16; $x -lt ($frame.Width-16); $x+=11) { [void]$colors.Add($frame.GetPixel($x,$y).ToArgb()) }
            }
            if ($colors.Count -lt 120) { continue }
            $height = 110
            $scaled = [System.Drawing.Bitmap]::new($frame.Width*3,$height*3)
            try {
                $g = [System.Drawing.Graphics]::FromImage($scaled)
                try {
                    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    $g.DrawImage($frame,[System.Drawing.Rectangle]::new(0,0,$scaled.Width,$scaled.Height),
                        [System.Drawing.Rectangle]::new(0,0,$frame.Width,$height),[System.Drawing.GraphicsUnit]::Pixel)
                } finally { $g.Dispose() }
                $scaled.Save($hudPath,[System.Drawing.Imaging.ImageFormat]::Png)
            } finally { $scaled.Dispose() }
            $words = & $ocrHost -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $ocr -Png $hudPath
            if ($LASTEXITCODE -ne 0) { throw 'Windows OCR failed.' }
            $words | Set-Content -LiteralPath (Join-Path $out 'ocr.json') -Encoding utf8
            $items = @($words | ConvertFrom-Json)
            $quit = @($items | Where-Object { $_.text -match '^Quit$' })
            $restart = @($items | Where-Object { $_.text -match '^Restart$' })
            if ($quit.Count -ne 1 -or $restart.Count -ne 1 -or [Math]::Abs($restart[0].y-$quit[0].y) -gt 30) { continue }
            $x = [int](($quit[0].x+$quit[0].w/2)/3)
            $y = [int](($quit[0].y+$quit[0].h/2)/3)
            if ($x -lt 4 -or $x -ge ($frame.Width-4) -or $y -lt 5 -or $y -ge 60) { continue }
            $frame.Save((Join-Path $out 'native-firstlight.png'),[System.Drawing.Imaging.ImageFormat]::Png)
            $target = [BevyNativeSmoke+Point]::new()
            $target.X = $visible.X+$x
            $target.Y = $visible.Y+$y
            if (-not [BevyNativeSmoke]::SetCursorPos($target.X,$target.Y)) { throw 'Could not position cursor.' }
            $hovered = $false
            $hoverUntil = [DateTime]::UtcNow.AddSeconds(3)
            do {
                Start-Sleep -Milliseconds 120
                $response = Get-Content -LiteralPath $GameLog -Tail 18 |
                    Where-Object { $_ -match '^RILL_NATIVE_WINDOW_SMOKE: quit hovered=' } |
                    Select-Object -Last 1
                $hovered = $response -match 'quit hovered=true down=false clicked=false$'
            } until ($hovered -or [DateTime]::UtcNow -ge $hoverUntil -or [DateTime]::UtcNow -ge $until)
            if (-not $hovered) {
                Write-Output "Quit label at ($x,$y) is not hovered in egui; recapturing, no click sent."
                # Force a new cursor-moved event even if the next OCR pass returns the same point.
                [void][BevyNativeSmoke]::SetCursorPos($visible.X+20,$visible.Y+125)
                continue
            }
            $currentOrigin = [BevyNativeSmoke+Point]::new()
            if (-not [BevyNativeSmoke]::ClientToScreen($win,[ref]$currentOrigin) -or
                $currentOrigin.X -ne $origin.X -or $currentOrigin.Y -ne $origin.Y) {
                throw 'FirstLight client origin moved after the hover check.'
            }
            $cursor = [BevyNativeSmoke+Point]::new()
            if ([BevyNativeSmoke]::GetForegroundWindow() -ne $win -or
                -not [BevyNativeSmoke]::GetCursorPos([ref]$cursor) -or
                $cursor.X -ne $target.X -or $cursor.Y -ne $target.Y -or [BevyNativeSmoke]::WindowFromPoint($cursor) -ne $win) {
                throw 'Quit no longer belongs to the foreground native window.'
            }
            Write-Output "FirstLight: $($frame.Width)x$($frame.Height); $($colors.Count) sampled colors below HUD; Quit at ($x,$y)."
            [BevyNativeSmoke]::SendLeftButton($true)
            try { Start-Sleep -Milliseconds 150 }
            finally { [BevyNativeSmoke]::SendLeftButton($false) }
            $delay = [System.Diagnostics.Stopwatch]::StartNew()
            if (-not $game.WaitForExit(12000)) { throw 'Quit did not stop the native game within 12 seconds.' }
            $game.Refresh()
            Write-Output "Native Quit closed the game in $($delay.ElapsedMilliseconds) ms; Python will check the exit code."
            return
        } finally { $frame.Dispose() }
    }
    throw 'Timed out before confirming rendered scene pixels and a hover on the FirstLight Quit button.'
} finally {
    [void][BevyNativeSmoke]::SetThreadDpiAwarenessContext($oldDpi)
}
