param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$Output
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Only run the foreground-window probe on a disposable Windows Actions runner.'
}
$Binary = (Resolve-Path -LiteralPath $Binary).Path
$out = (New-Item -ItemType Directory -Force -Path $Output).FullName
$root = Join-Path ([System.IO.Path]::GetTempPath()) "BevyWindow-$([Guid]::NewGuid())"
$project = Join-Path $root 'WindowSmoke'
$editor = $null
function Report([string]$Message) {
    $Message | Tee-Object -FilePath (Join-Path $out 'checks.txt') -Append
}
try {
    Report "userInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
    Report "binarySha256=$((Get-FileHash -LiteralPath $Binary).Hash)"
    if (-not [Environment]::UserInteractive) {
        throw 'Runner has no interactive desktop; not a GUI pass.'
    }
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class BevyWindowSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Rect r);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
}
'@
    New-Item -ItemType Directory -Path $root | Out-Null
    $demo = Start-Process -FilePath $Binary -ArgumentList "--demo ""$project""" -PassThru -Wait
    if ($demo.ExitCode -ne 0 -or -not (Test-Path -LiteralPath (Join-Path $project 'project.json'))) {
        throw "Demo creation failed with exit $($demo.ExitCode)."
    }
    $launch = @{
        FilePath = $Binary
        ArgumentList = "--edit ""$project"""
        PassThru = $true
        RedirectStandardOutput = (Join-Path $out 'editor.stdout.txt')
        RedirectStandardError = (Join-Path $out 'editor.stderr.txt')
    }
    $editor = Start-Process @launch
    $deadline = [DateTime]::UtcNow.AddSeconds(35)
    while ([DateTime]::UtcNow -lt $deadline) {
        $editor.Refresh()
        if ($editor.HasExited) { throw "Editor exited before capture: $($editor.ExitCode)." }
        $window = $editor.MainWindowHandle
        if ($window -ne [IntPtr]::Zero -and $editor.MainWindowTitle -match '^Bevy Editor.*WindowSmoke') {
            [void][BevyWindowSmoke]::SetForegroundWindow($window)
            Start-Sleep -Milliseconds 500
            if ([BevyWindowSmoke]::GetForegroundWindow() -eq $window -and -not [BevyWindowSmoke]::IsIconic($window)) {
                $rect = [BevyWindowSmoke+Rect]::new()
                if (-not [BevyWindowSmoke]::GetWindowRect($window, [ref]$rect)) {
                    throw 'Could not read the focused window bounds.'
                }
                $desktop = [System.Windows.Forms.SystemInformation]::VirtualScreen
                $bounds = [System.Drawing.Rectangle]::FromLTRB($rect.Left, $rect.Top, $rect.Right, $rect.Bottom)
                $visible = [System.Drawing.Rectangle]::Intersect($desktop, $bounds)
                if ($visible.Width -lt 320 -or $visible.Height -lt 240) {
                    throw "Focused editor window is not sufficiently on screen: $visible"
                }
                $frame = [System.Drawing.Bitmap]::new($visible.Width, $visible.Height)
                try {
                    $graphics = [System.Drawing.Graphics]::FromImage($frame)
                    try { $graphics.CopyFromScreen($visible.Location, [System.Drawing.Point]::Empty, $visible.Size) }
                    finally { $graphics.Dispose() }
                    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $window) { continue }
                    $colors = [System.Collections.Generic.HashSet[int]]::new()
                    for ($y=48; $y -lt $frame.Height; $y+=17) {
                        for ($x=8; $x -lt $frame.Width; $x+=17) {
                            [void]$colors.Add($frame.GetPixel($x, $y).ToArgb())
                        }
                    }
                    if ($colors.Count -lt 16) { continue }
                    $frame.Save((Join-Path $out '01-editor.png'), [System.Drawing.Imaging.ImageFormat]::Png)
                    Report "Focused Windows editor window captured: $($editor.MainWindowTitle); $visible"
                    return
                } finally { $frame.Dispose() }
            }
        }
        Start-Sleep -Milliseconds 250
    }
    throw 'Timed out before a visible, focused, nonblank editor frame; see runner and editor diagnostics.'
} catch {
    Report "FAIL: $($_.Exception.Message)"
    throw
} finally {
    if ($null -ne $editor -and -not $editor.HasExited) {
        Stop-Process -Id $editor.Id -ErrorAction SilentlyContinue
        [void]$editor.WaitForExit(3000)
    }
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
}
