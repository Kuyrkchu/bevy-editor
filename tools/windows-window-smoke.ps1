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
$portable = $null
$oldDpi = [IntPtr]::Zero
$editorFrame = $null
function Report([string]$Message) {
    $Message | Tee-Object -FilePath (Join-Path $out 'checks.txt') -Append
}
function Count-FrameColors($Frame, [int]$FirstRow, [int]$LastRow) {
    $colors = [System.Collections.Generic.HashSet[int]]::new()
    for ($y=$FirstRow; $y -lt $LastRow; $y+=7) {
        for ($x=16; $x -lt ($Frame.Width - 16); $x+=11) {
            [void]$colors.Add($Frame.GetPixel($x, $y).ToArgb())
        }
    }
    return $colors.Count
}
function Measure-HeaderDifference($Reference, $Frame) {
    if ($Reference.Width -ne $Frame.Width -or $Reference.Height -ne $Frame.Height) {
        throw 'Editor client size changed between window checkpoints.'
    }
    $changed = 0
    $samples = 0
    # Compare only the editor's upper-left chrome, not animated scene pixels.
    for ($y=8; $y -lt 116; $y+=4) {
        for ($x=10; $x -lt 230; $x+=4) {
            $a = $Reference.GetPixel($x, $y)
            $b = $Frame.GetPixel($x, $y)
            $delta = [Math]::Abs([int]$a.R - [int]$b.R) +
                [Math]::Abs([int]$a.G - [int]$b.G) +
                [Math]::Abs([int]$a.B - [int]$b.B)
            if ($delta -ge 45) { $changed++ }
            $samples++
        }
    }
    return $changed / $samples
}
# Photograph only a small crop within the focused test window. No capture is
# saved if the game loses focus; diagnostic failure cannot change the probe.
function Save-QuitState([IntPtr]$Window, $Visible, [int]$X, [int]$Y, [string]$State) {
    $left = [Math]::Max(0,$X-32); $top = [Math]::Max(0,$Y-14)
    $right = [Math]::Min($Visible.Width,$X+32); $bottom = [Math]::Min($Visible.Height,$Y+14)
    try {
        if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window) { return }
        $shot = [System.Drawing.Bitmap]::new($right-$left,$bottom-$top)
        try {
            $g = [System.Drawing.Graphics]::FromImage($shot)
            try { $g.CopyFromScreen($Visible.X+$left,$Visible.Y+$top,0,0,$shot.Size) }
            finally { $g.Dispose() }
            if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window) { return }
            $shot.Save((Join-Path $out "portable-quit-$State.png"),[System.Drawing.Imaging.ImageFormat]::Png)
        } finally { $shot.Dispose() }
    } catch { Report "Portable: could not capture Quit state ${State}: $($_.Exception.Message)" }
}
function Send-EditorKey([IntPtr]$Window, [byte]$Key) {
    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Editor lost focus before the keyboard event.'
    }
    [BevyWindowSmoke]::keybd_event($Key, 0, 0, [UIntPtr]::Zero)
    try { Start-Sleep -Milliseconds 180 }
    finally { [BevyWindowSmoke]::keybd_event($Key, 0, 2, [UIntPtr]::Zero) }
}
function Save-EditorProject([IntPtr]$Window, $Editor, [string]$Project) {
    $projectFile = Join-Path $Project 'project.json'
    $beforeScene = (Get-Content -LiteralPath $projectFile -Raw | ConvertFrom-Json).scenes |
        ConvertTo-Json -Depth 100 -Compress
    # A quiet no-op save must still touch the project file. Never infer a
    # write from a GUI toast or its text.
    $stale = [DateTime]::new(2000,1,1,0,0,0,[DateTimeKind]::Utc)
    [System.IO.File]::SetLastWriteTimeUtc($projectFile, $stale)
    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Ctrl+S: editor lost focus before the save.'
    }
    [BevyWindowSmoke]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) # Ctrl down
    try {
        Start-Sleep -Milliseconds 400
        Send-EditorKey $Window 0x53 # S
        $deadline = [DateTime]::UtcNow.AddSeconds(12)
        do {
            $Editor.Refresh()
            if ($Editor.HasExited) { throw 'Ctrl+S: editor closed before saving.' }
            if ([DateTime]::UtcNow -gt $deadline) {
                throw 'Ctrl+S: project.json was not rewritten.'
            }
            Start-Sleep -Milliseconds 150
        } until ([System.IO.File]::GetLastWriteTimeUtc($projectFile) -gt $stale.AddDays(1))
    } finally { [BevyWindowSmoke]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
    $afterScene = (Get-Content -LiteralPath $projectFile -Raw | ConvertFrom-Json).scenes |
        ConvertTo-Json -Depth 100 -Compress
    if ($afterScene -cne $beforeScene) {
        throw 'Ctrl+S: saved project altered the scene data.'
    }
    $check = Start-Process -FilePath $Binary -ArgumentList "--check ""$Project""" -PassThru -Wait
    if ($check.ExitCode -ne 0) { throw "Ctrl+S: saved project failed --check ($($check.ExitCode))." }
    Report 'Ctrl+S: project.json rewritten, scenes unchanged, and --check passed.'
}
# WinRT OCR can return the score as one word or several. Parse only the
# Courtyard HUD row to the left of Restart, never digits elsewhere on screen.
function Read-CourtyardScore($Items, $Courtyard, $Restart) {
    $row = @($Items | Where-Object {
        $_.x -ge ($Courtyard.x + $Courtyard.w - 6) -and $_.x -lt $Restart.x -and
        [Math]::Abs(($_.y + $_.h/2) - ($Courtyard.y + $Courtyard.h/2)) -le ($Courtyard.h * 0.65)
    } | Sort-Object x)
    $found = [regex]::Matches(($row.text -join ' '), '(?<!\S)([0-3])\s*/\s*3(?!\S)')
    if ($found.Count -eq 1) { return [int]$found[0].Groups[1].Value }
    return -1
}
function Move-PortablePlayer([IntPtr]$Window) {
    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Portable: focus lost before movement.'
    }
    # The disposable fixture lines up one pickup with the spawn on the +Z
    # axis. Holding S may overshoot, but it cannot skip the fixed-tick pickup.
    [BevyWindowSmoke]::keybd_event(0x53, 0, 0, [UIntPtr]::Zero)
    try { Start-Sleep -Milliseconds 3600 }
    finally { [BevyWindowSmoke]::keybd_event(0x53, 0, 2, [UIntPtr]::Zero) }
    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Portable: focus lost during movement.'
    }
}
function Click-PortableRestart([IntPtr]$Window, $Visible, $Word, [int]$HudHeight) {
    $x = [int](($Word.x+$Word.w/2)/3)
    $y = [int](($Word.y+$Word.h/2)/3)
    if ($Word.w -le 0 -or $Word.h -le 0 -or $x -lt 4 -or $x -ge ($Visible.Width-4) -or
        $y -lt 5 -or $y -ge $HudHeight -or [BevyWindowSmoke]::GetForegroundWindow() -ne $Window -or
        -not [BevyWindowSmoke]::SetCursorPos(($Visible.X+$x),($Visible.Y+$y))) {
        throw 'Portable: invalid Restart hit location.'
    }
    Start-Sleep -Milliseconds 600
    $cursor = [BevyWindowSmoke+Point]::new()
    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $Window -or
        -not [BevyWindowSmoke]::GetCursorPos([ref]$cursor) -or
        $cursor.X -ne ($Visible.X+$x) -or $cursor.Y -ne ($Visible.Y+$y) -or
        [BevyWindowSmoke]::WindowFromPoint($cursor) -ne $Window) {
        throw 'Portable: cursor is not over Restart in the focused game window.'
    }
    [BevyWindowSmoke]::SendLeftButton($true)
    try { Start-Sleep -Milliseconds 70 }
    finally { [BevyWindowSmoke]::SendLeftButton($false) }
}
function Set-CourtyardMovementFixture([string]$Project) {
    $path = Join-Path $Project 'project.json'
    $fixture = Get-Content -Raw -LiteralPath $path | ConvertFrom-Json
    $scene = $fixture.scenes[$fixture.start]
    $player = @($scene.actors | Where-Object { $_.role -eq 'Player' })
    $pickups = @($scene.actors | Where-Object { $_.role -eq 'Pickup' })
    if ($scene.name -cne 'Courtyard' -or ($fixture.bindings -join '') -cne 'WASD' -or
        $player.Count -ne 1 -or $pickups.Count -ne 3 -or $player[0].pos[0] -ne -6 -or
        $player[0].pos[2] -ne 0 -or $pickups[0].pos[0] -ne -5 -or $pickups[0].pos[2] -ne 3) {
        throw 'Courtyard: template changed; review the portable movement route.'
    }
    # Move only the first Star in the temporary project, before any save or
    # export checks. Do not edit the shipped demo or the installed editor.
    $pickups[0].pos[0] = $player[0].pos[0]
    $fixture | ConvertTo-Json -Depth 100 | Set-Content -LiteralPath $path -Encoding utf8
}
# Distinguish an accepted Quit with slow shutdown from an unhandled click.
function Find-PortableExitRequest([string]$Log, [long]$NotBefore, [long]$NotAfter) {
    if (-not (Test-Path -LiteralPath $Log -PathType Leaf)) { return }
    foreach ($line in (Get-Content -LiteralPath $Log -ErrorAction SilentlyContinue)) {
        if ($line -match 'PORTABLE_UI_TRACE app_exit frame=\d+ utc_ms=(\d+)') {
            $ms = [long]$Matches[1]
            if ($ms -ge $NotBefore -and $ms -le $NotAfter) { return $ms }
        }
    }
}
function Invoke-PortableSmoke {
    # The source and exported directory no longer exist under their old
    # paths, the editor has exited, and the game starts from an unrelated cwd.
    $export = Join-Path $root 'ExportBeforeMove'
    $relocated = Join-Path $root 'PortableMoved'
    $sourceMoved = Join-Path $root 'OriginalMoved'
    $cwd = (New-Item -ItemType Directory -Path (Join-Path $root 'UnrelatedCwd')).FullName
    $exporter = Start-Process -FilePath $Binary -ArgumentList "--export ""$project"" ""$export""" -PassThru -Wait
    if ($exporter.ExitCode -ne 0) { throw "Portable: --export failed ($($exporter.ExitCode))." }
    $gameName = 'Game.exe'
    $projectHash = (Get-FileHash -LiteralPath (Join-Path $project 'project.json')).Hash
    Move-Item -LiteralPath $project -Destination $sourceMoved
    Move-Item -LiteralPath $export -Destination $relocated
    if ((Test-Path -LiteralPath $project) -or (Test-Path -LiteralPath $export)) {
        throw 'Portable: old path still resolves.'
    }
    $exe = Join-Path $relocated $gameName
    if (-not (Test-Path -LiteralPath (Join-Path $relocated 'run.rill') -PathType Leaf) -or
        (Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $Binary).Hash -or
        (Get-FileHash -LiteralPath (Join-Path $relocated 'project.json')).Hash -ne $projectHash) {
        throw 'Portable: incomplete package or unexpected export bytes.'
    }
    $script:portable = Start-Process -FilePath $exe -WorkingDirectory $cwd -PassThru `
        -RedirectStandardOutput (Join-Path $out 'portable.stdout.txt') `
        -RedirectStandardError (Join-Path $out 'portable.stderr.txt')
    Report "Portable: relocated Game.exe PID=$($portable.Id); source moved; unrelated cwd."
    $until = [DateTime]::UtcNow.AddSeconds(55)
    $stage = 'initial'
    $retryAt = [DateTime]::MinValue
    $attempts = 0
    $lastScore = -1
    $last = [IntPtr]::Zero
    $candidate = Join-Path $out 'portable-last-client.png'
    $hudPath = Join-Path $root 'hud.png'
    $ocr = Join-Path $PSScriptRoot 'windows-smoke-ocr.ps1'
    $ocrHost = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    while ([DateTime]::UtcNow -lt $until) {
        $portable.Refresh()
        if ($portable.HasExited) { throw "Portable: exited before Quit ($($portable.ExitCode))." }
        $win = $portable.MainWindowHandle
        if ($win -eq [IntPtr]::Zero -or $portable.MainWindowTitle -ne 'WindowSmoke') {
            Start-Sleep -Milliseconds 400
            continue
        }
        if ($win -ne $last) {
            [void][BevyWindowSmoke]::ShowWindowAsync($win, 3)
            $last = $win
        }
        [void][BevyWindowSmoke]::SetForegroundWindow($win)
        Start-Sleep -Milliseconds 400
        if ([BevyWindowSmoke]::GetForegroundWindow() -ne $win -or
            [BevyWindowSmoke]::IsIconic($win)) { continue }
        $rect = [BevyWindowSmoke+Rect]::new()
        $origin = [BevyWindowSmoke+Point]::new()
        if (-not [BevyWindowSmoke]::GetClientRect($win,[ref]$rect) -or
            -not [BevyWindowSmoke]::ClientToScreen($win,[ref]$origin)) {
            throw 'Portable: could not read focused client geometry.'
        }
        $bounds = [System.Drawing.Rectangle]::new($origin.X,$origin.Y,$rect.Right,$rect.Bottom)
        $visible = [System.Drawing.Rectangle]::Intersect([System.Windows.Forms.Screen]::FromHandle($win).WorkingArea, $bounds)
        if ($visible.Width -lt 420 -or $visible.Height -lt 300) {
            throw "Portable: focused client too small: $visible"
        }
        $frame = [System.Drawing.Bitmap]::new($visible.Width,$visible.Height)
        try {
            $g = [System.Drawing.Graphics]::FromImage($frame)
            try { $g.CopyFromScreen($visible.Location,[System.Drawing.Point]::Empty,$visible.Size) }
            finally { $g.Dispose() }
            if ([BevyWindowSmoke]::GetForegroundWindow() -ne $win) { continue }
            $frame.Save($candidate,[System.Drawing.Imaging.ImageFormat]::Png)
            if ((Count-FrameColors $frame 8 100) -lt 12) { continue }
            # Require visible scene pixels as well as a readable HUD. Count
            # Courtyard's warm pickups and cool floor well below the HUD.
            $gold = 0; $floor = 0
            for ($sy = [int][Math]::Floor($frame.Height*0.22); $sy -lt ($frame.Height*0.82); $sy += 8) {
                for ($sx = [int][Math]::Floor($frame.Width*0.10); $sx -lt ($frame.Width*0.90); $sx += 8) {
                    $c = $frame.GetPixel($sx,$sy)
                    if ($c.R -ge 145 -and $c.G -ge 105 -and
                        ([int]$c.R-[int]$c.G) -ge 18 -and ([int]$c.G-[int]$c.B) -ge 22) { $gold++ }
                    if ($c.G -ge 120 -and $c.B -ge 105 -and
                        ([int]$c.G-[int]$c.R) -ge 22 -and ([int]$c.B-[int]$c.R) -ge 18) { $floor++ }
                }
            }
            if ($gold -lt 12 -or $floor -lt 100) {
                Report "Portable: scene not visible yet (pickup samples=$gold; floor samples=$floor)."
                continue
            }
            Report "Portable: scene pixels detected (pickup samples=$gold; floor samples=$floor)."
            # At 3x scale OCR can identify the small HUD words; only analyze
            # the top of our captured client, never the desktop or runner UI.
            $hudHeight = [Math]::Min(164,$frame.Height)
            $scaled = [System.Drawing.Bitmap]::new($frame.Width*3,$hudHeight*3)
            try {
                $g = [System.Drawing.Graphics]::FromImage($scaled)
                try {
                    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    $g.DrawImage($frame, [System.Drawing.Rectangle]::new(0,0,$scaled.Width,$scaled.Height),
                        [System.Drawing.Rectangle]::new(0,0,$frame.Width,$hudHeight),[System.Drawing.GraphicsUnit]::Pixel)
                } finally { $g.Dispose() }
                $scaled.Save($hudPath,[System.Drawing.Imaging.ImageFormat]::Png)
            } finally { $scaled.Dispose() }
            $words = & $ocrHost -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $ocr -Png $hudPath
            if ($LASTEXITCODE -ne 0) { throw "Portable: Windows OCR failed ($LASTEXITCODE)." }
            $words | Set-Content -LiteralPath (Join-Path $out 'portable-ocr.json') -Encoding utf8
            $items = @($words | ConvertFrom-Json)
            $quit = @($items | Where-Object { $_.text -match '^Quit$' })
            $restart = @($items | Where-Object { $_.text -match '^Restart$' })
            $courtyard = @($items | Where-Object { $_.text -match '^Courtyard$' })
            if ($quit.Count -ne 1 -or $restart.Count -ne 1 -or $courtyard.Count -ne 1) { continue }
            $score = Read-CourtyardScore $items $courtyard[0] $restart[0]
            if ($score -ne $lastScore) {
                Report "Portable: stage=$stage OCR score=$score (unreadable=-1)."
                $lastScore = $score
            }
            if ($stage -eq 'initial') {
                if ($score -ne 0) { continue }
                $frame.Save((Join-Path $out '05-portable-game.png'),[System.Drawing.Imaging.ImageFormat]::Png)
                Copy-Item -LiteralPath $hudPath -Destination (Join-Path $out '05-portable-hud.png')
                $stage = 'pickup'
                $until = [DateTime]::UtcNow.AddSeconds(35)
                $retryAt = [DateTime]::MinValue
                $attempts = 0
            }
            if ($stage -eq 'pickup') {
                if ($score -eq 0 -and $attempts -lt 3 -and [DateTime]::UtcNow -ge $retryAt) {
                    $attempts++
                    Report "Portable: holding S in Game.exe (attempt $attempts)."
                    Move-PortablePlayer $win
                    $retryAt = [DateTime]::UtcNow.AddSeconds(4)
                }
                if ($score -ne 1) { continue }
                $frame.Save((Join-Path $out '06-portable-pickup.png'),[System.Drawing.Imaging.ImageFormat]::Png)
                Copy-Item -LiteralPath $hudPath -Destination (Join-Path $out '06-portable-hud.png')
                $stage = 'restart'
                $until = [DateTime]::UtcNow.AddSeconds(32)
                $retryAt = [DateTime]::MinValue
                $attempts = 0
            }
            if ($stage -eq 'restart') {
                if ($score -eq 1 -and $attempts -lt 2 -and [DateTime]::UtcNow -ge $retryAt) {
                    $attempts++
                    Report "Portable: clicking Restart in Game.exe (attempt $attempts)."
                    Click-PortableRestart $win $visible $restart[0] $hudHeight
                    $retryAt = [DateTime]::UtcNow.AddSeconds(8)
                }
                if ($score -ne 0 -or $attempts -eq 0) { continue }
                $frame.Save((Join-Path $out '07-portable-restart.png'),[System.Drawing.Imaging.ImageFormat]::Png)
                Copy-Item -LiteralPath $hudPath -Destination (Join-Path $out '07-portable-hud.png')
                Report 'Portable: observed score 0/3 -> 1/3 via S -> 0/3 via Restart.'
            }
            if ($quit[0].x -le 0 -or $quit[0].w -le 0 -or $quit[0].y -le 0 -or $quit[0].h -le 0) {
                throw 'Portable: invalid Quit word coordinates.'
            }
            $x = [int](($quit[0].x+$quit[0].w/2)/3)
            $y = [int](($quit[0].y+$quit[0].h/2)/3)
            if ($x -lt 4 -or $x -ge ($frame.Width-4) -or $y -lt 5 -or $y -ge $hudHeight) {
                throw 'Portable: Quit is outside the expected client HUD.'
            }
            if ([BevyWindowSmoke]::GetForegroundWindow() -ne $win) { throw 'Portable: lost focus before Quit.' }
            $target = [BevyWindowSmoke+Point]::new()
            $target.X = $visible.X + $x
            $target.Y = $visible.Y + $y
            # Establish a neutral reference away from the top HUD before
            # comparing hover and held-button visuals.
            if ([BevyWindowSmoke]::SetCursorPos(($visible.X+[int]($visible.Width/2)),($visible.Y+[int]($visible.Height/2)))) {
                Start-Sleep -Milliseconds 250
                Save-QuitState $win $visible $x $y 'neutral'
            }
            if (-not [BevyWindowSmoke]::SetCursorPos($target.X,$target.Y)) {
                throw 'Portable: could not move the pointer to Quit.'
            }
            # Let the software renderer and event loop process the cursor move
            # before sending a distinct down/up to the HUD.
            Start-Sleep -Milliseconds 600
            $cursor = [BevyWindowSmoke+Point]::new()
            if ([BevyWindowSmoke]::GetForegroundWindow() -ne $win -or
                -not [BevyWindowSmoke]::GetCursorPos([ref]$cursor) -or
                $cursor.X -ne $target.X -or $cursor.Y -ne $target.Y -or
                [BevyWindowSmoke]::WindowFromPoint($cursor) -ne $win) {
                throw 'Portable: cursor is not over Quit in the focused game window.'
            }
            Report "Portable: Quit hit location verified at screen ($($cursor.X),$($cursor.Y))."
            Save-QuitState $win $visible $x $y 'hover'
            # Keep capture I/O outside the down/up interval: this is a click,
            # not a hold, even when the software renderer is under load.
            $click = [System.Diagnostics.Stopwatch]::StartNew()
            [BevyWindowSmoke]::SendLeftButton($true)
            try { Start-Sleep -Milliseconds 70 }
            finally { [BevyWindowSmoke]::SendLeftButton($false) }
            $click.Stop()
            $quitUp = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            Report "Portable: click_up utc_ms=$quitUp"
            Report "Portable: SendInput accepted both mouse events; down/up elapsed $($click.ElapsedMilliseconds) ms."
            if (-not $portable.WaitForExit(12000)) {
                $quitTimeout = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
                Report "Portable: quit_timeout utc_ms=$quitTimeout"
                Save-QuitState $win $visible $x $y 'timeout'
                $request = Find-PortableExitRequest (Join-Path $out 'portable.stderr.txt') ($quitUp - $click.ElapsedMilliseconds - 20) $quitTimeout
                if ($null -ne $request) {
                    Report "Portable: accepted Quit requested AppExit at $request before the timeout; no Escape sent."
                    if ($portable.WaitForExit(12000)) {
                        $portable.Refresh()
                        $ended = ([DateTimeOffset]($portable.ExitTime)).ToUnixTimeMilliseconds()
                        throw "Portable: accepted Quit exceeded the 12 s budget; exit code $($portable.ExitCode) after $($ended - $quitUp) ms without Escape."
                    }
                    throw 'Portable: accepted Quit requested AppExit but the process remained active after diagnostic wait.'
                }
                # Escape reaches the same AppExit branch through keyboard input.
                # This is diagnostic only: a failed Quit click cannot pass.
                if ([BevyWindowSmoke]::GetForegroundWindow() -ne $win) {
                    throw 'Portable: Quit click did not exit; cannot diagnose Escape because focus changed.'
                }
                Report "Portable: escape_sent utc_ms=$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
                Send-EditorKey $win 0x1B
                if ($portable.WaitForExit(12000)) {
                    $portable.Refresh()
                    Report "Portable: exit_after_timeout utc_ms=$(([DateTimeOffset]($portable.ExitTime)).ToUnixTimeMilliseconds())"
                    throw "Portable: No AppExit was observed before the Quit timeout; process exited after diagnostic Escape with code $($portable.ExitCode)."
                }
                throw 'Portable: neither the Quit click nor Escape exited within their timeouts.'
            }
            Report "Portable: exit_after_quit utc_ms=$(([DateTimeOffset]($portable.ExitTime)).ToUnixTimeMilliseconds())"
            if ($portable.ExitCode -ne 0) {
                throw "Portable: game exited after Quit with code $($portable.ExitCode)."
            }
            Remove-Item -LiteralPath $candidate -ErrorAction SilentlyContinue
            Report 'Portable: Courtyard movement, pickup, Restart and Quit verified; Quit exited with code 0.'
            return
        } finally { $frame.Dispose() }
    }
    throw "Portable: timed out at stage=$stage; last HUD score=$lastScore (unreadable=-1)."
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
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
}
'@
    # Use physical pixels for both Win32 coordinates and the screen copy.
    $oldDpi = [BevyWindowSmoke]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
    if ($oldDpi -eq [IntPtr]::Zero) { throw 'Could not set per-monitor DPI awareness for capture.' }
    New-Item -ItemType Directory -Path $root | Out-Null
    $demo = Start-Process -FilePath $Binary -ArgumentList "--demo ""$project""" -PassThru -Wait
    if ($demo.ExitCode -ne 0 -or -not (Test-Path -LiteralPath (Join-Path $project 'project.json'))) {
        throw "Demo creation failed with exit $($demo.ExitCode)."
    }
    Set-CourtyardMovementFixture $project
    $launch = @{
        FilePath = $Binary
        ArgumentList = "--edit ""$project"""
        PassThru = $true
        RedirectStandardOutput = (Join-Path $out 'editor.stdout.txt')
        RedirectStandardError = (Join-Path $out 'editor.stderr.txt')
    }
    $editor = Start-Process @launch
    $deadline = [DateTime]::UtcNow.AddSeconds(65)
    $lastWindow = [IntPtr]::Zero
    $renderedFrames = 0
    $lastColors = 'not captured'
    $phase = 0
    $names = @('01-editor','02-f5','03-escape','04-reopened')
    while ([DateTime]::UtcNow -lt $deadline) {
        $editor.Refresh()
        if ($editor.HasExited) { throw "Editor exited before capture: $($editor.ExitCode)." }
        $window = $editor.MainWindowHandle
        if ($window -ne [IntPtr]::Zero -and $editor.MainWindowTitle -match '^Bevy Editor.*WindowSmoke') {
            if ($window -ne $lastWindow) {
                # Maximize the temporary editor to fit the usable Windows screen.
                [void][BevyWindowSmoke]::ShowWindowAsync($window, 3)
                $lastWindow = $window
            }
            [void][BevyWindowSmoke]::SetForegroundWindow($window)
            Start-Sleep -Milliseconds 500
            if ([BevyWindowSmoke]::GetForegroundWindow() -eq $window -and -not [BevyWindowSmoke]::IsIconic($window)) {
                $rect = [BevyWindowSmoke+Rect]::new()
                $origin = [BevyWindowSmoke+Point]::new()
                if (-not [BevyWindowSmoke]::GetClientRect($window, [ref]$rect) -or
                    -not [BevyWindowSmoke]::ClientToScreen($window, [ref]$origin)) {
                    throw 'Could not map the focused client area to screen coordinates.'
                }
                $screen = [System.Windows.Forms.Screen]::FromHandle($window)
                $bounds = [System.Drawing.Rectangle]::new($origin.X, $origin.Y, $rect.Right, $rect.Bottom)
                $visible = [System.Drawing.Rectangle]::Intersect($screen.WorkingArea, $bounds)
                if ($visible.Width -lt 420 -or $visible.Height -lt 300) {
                    throw "Focused editor client area too small: $visible"
                }
                $frame = [System.Drawing.Bitmap]::new($visible.Width, $visible.Height)
                try {
                    $graphics = [System.Drawing.Graphics]::FromImage($frame)
                    try { $graphics.CopyFromScreen($visible.Location, [System.Drawing.Point]::Empty, $visible.Size) }
                    finally { $graphics.Dispose() }
                    if ([BevyWindowSmoke]::GetForegroundWindow() -ne $window) {
                        $renderedFrames = 0
                        continue
                    }
                    # ShowWindowAsync queues maximize. A new process can still give us
                    # its startup size; don't compare its header until it matches.
                    if ($phase -eq 3 -and ($frame.Width -ne $editorFrame.Width -or
                        $frame.Height -ne $editorFrame.Height)) {
                        $renderedFrames = 0
                        $lastColors = "reopen client ${visible}; expected $($editorFrame.Width)x$($editorFrame.Height)"
                        $frame.Save((Join-Path $out 'last-client.png'), [System.Drawing.Imaging.ImageFormat]::Png)
                        continue
                    }
                    # Reject blank captures at all stages. F5 needs a different
                    # upper-left header. Escape and a fresh editor process must restore the baseline.
                    $topColors = Count-FrameColors $frame 16 114
                    $middleColors = Count-FrameColors $frame ([int]($frame.Height / 3)) ([int]($frame.Height * 2 / 3))
                    $delta = if ($phase -eq 0) { 0.0 } else { Measure-HeaderDifference $editorFrame $frame }
                    $lastColors = "upper=$topColors middle=$middleColors headerDiff=$delta"
                    $frameMatches = switch ($phase) {
                        0 { $topColors -ge 12 -and $middleColors -ge 12 }
                        1 { $middleColors -ge 12 -and $delta -ge 0.18 }
                        2 { $topColors -ge 12 -and $middleColors -ge 12 -and $delta -le 0.06 }
                        3 { $topColors -ge 12 -and $middleColors -ge 12 -and $delta -le 0.06 }
                    }
                    if (-not $frameMatches) {
                        $renderedFrames = 0
                        $frame.Save((Join-Path $out 'last-client.png'), [System.Drawing.Imaging.ImageFormat]::Png)
                        continue
                    }
                    $renderedFrames++
                    if ($renderedFrames -lt 2) { continue }
                    $frame.Save((Join-Path $out ($names[$phase] + '.png')), [System.Drawing.Imaging.ImageFormat]::Png)
                    Remove-Item -LiteralPath (Join-Path $out 'last-client.png') -ErrorAction SilentlyContinue
                    Report "$($names[$phase]): $($editor.MainWindowTitle); $visible; $lastColors"
                    if ($phase -eq 3) {
                        Report "Reopen: fresh editor process $($editor.Id) loaded the saved project and restored the editor header."
                        Stop-Process -Id $editor.Id
                        if (-not $editor.WaitForExit(5000)) { throw 'Portable: reopened editor did not exit.' }
                        Invoke-PortableSmoke
                        return
                    }
                    if ($phase -eq 2) {
                        Save-EditorProject $window $editor $project
                        # Close the first process before asking a new editor to
                        # load the saved file from disk. Keep separate logs.
                        $firstEditorId = $editor.Id
                        Stop-Process -Id $firstEditorId
                        if (-not $editor.WaitForExit(5000)) { throw 'Reopen: first editor did not exit.' }
                        $launch.RedirectStandardOutput = Join-Path $out 'reopen.stdout.txt'
                        $launch.RedirectStandardError = Join-Path $out 'reopen.stderr.txt'
                        $editor = Start-Process @launch
                        if ($editor.Id -eq $firstEditorId) { throw 'Reopen: expected a new editor process.' }
                        $lastWindow = [IntPtr]::Zero
                    } elseif ($phase -eq 0) {
                        $editorFrame = [System.Drawing.Bitmap]::new($frame)
                        Send-EditorKey $window 0x74 # F5
                    } else {
                        Send-EditorKey $window 0x1B # Escape
                    }
                    $phase++
                    $renderedFrames = 0
                    $deadline = [DateTime]::UtcNow.AddSeconds(35)
                    continue
                } finally { $frame.Dispose() }
            }
        }
        $renderedFrames = 0
        Start-Sleep -Milliseconds 250
    }
    throw "Timed out at $($names[$phase]) before two matching client frames ($lastColors); see runner diagnostics."
} catch {
    Report "FAIL: $($_.Exception.Message)"
    throw
} finally {
    if ($null -ne $editorFrame) { $editorFrame.Dispose() }
    if ($oldDpi -ne [IntPtr]::Zero) { [void][BevyWindowSmoke]::SetThreadDpiAwarenessContext($oldDpi) }
    if ($null -ne $editor -and -not $editor.HasExited) {
        Stop-Process -Id $editor.Id -ErrorAction SilentlyContinue
        [void]$editor.WaitForExit(3000)
    }
    if ($null -ne $portable -and -not $portable.HasExited) {
        Stop-Process -Id $portable.Id -ErrorAction SilentlyContinue
        [void]$portable.WaitForExit(3000)
    }
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
}
