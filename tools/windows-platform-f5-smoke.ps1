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
$sourceHome = Join-Path $root 'Проекты редактора'
$project = Join-Path $sourceHome 'FreshPlatformSmoke'
$editor = $null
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
function Send-EditorKey([IntPtr]$Window, [byte]$Key) {
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Editor lost focus before the keyboard event.'
    }
    [BevyPlatformSmoke]::keybd_event($Key, 0, 0, [UIntPtr]::Zero)
    try { Start-Sleep -Milliseconds 180 }
    finally { [BevyPlatformSmoke]::keybd_event($Key, 0, 2, [UIntPtr]::Zero) }
}
function Send-StableJump([IntPtr]$Window, [string]$Context) {
    $space = 0x20
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw "${Context} Space: window lost focus before key down."
    }
    if (([BevyPlatformSmoke]::GetAsyncKeyState($space) -band 0x8000) -ne 0) {
        throw "${Context} Space: Space was already down before test."
    }
    $heldSamples = 0
    [BevyPlatformSmoke]::keybd_event($space, 0, 0, [UIntPtr]::Zero)
    try {
        # One physical key stroke, sustained across several fixed updates even on a slow runner.
        for ($i = 0; $i -lt 6; $i++) {
            Start-Sleep -Milliseconds 100
            if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
                throw "${Context} Space: window lost focus during key hold at sample $i."
            }
            if (([BevyPlatformSmoke]::GetAsyncKeyState($space) -band 0x8000) -ne 0) {
                $heldSamples++
            }
        }
    } finally { [BevyPlatformSmoke]::keybd_event($space, 0, 2, [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 100
    $released = ([BevyPlatformSmoke]::GetAsyncKeyState($space) -band 0x8000) -eq 0
    Report "${Context} Space: downSamples=$heldSamples/6 released=$released (OS key state, not in-game proof)."
    if ($heldSamples -ne 6 -or -not $released) {
        throw "${Context} Space: Windows did not observe a complete stable down/up cycle."
    }
}
function Wait-TreeScroll([IntPtr]$Window, [long]$Since, [string]$Position) {
    $trace = Join-Path $out 'reopen.stderr.txt'
    $deadline = [DateTime]::UtcNow.AddSeconds(4)
    do {
        if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
            throw 'Scene Tree lost the foreground window during the wheel check.'
        }
        # Startup can log an unmaximized viewport outside the current client.
        # Check newest samples first and never accept a position from older geometry.
        $lines = @(Get-Content -LiteralPath $trace -Tail 160)
        [array]::Reverse($lines)
        foreach ($line in $lines) {
            if ($line -match '^RILL_TREE_SCROLL_SMOKE: ms=(\d+) x=(\d+) y=(\d+) offset=(\d+) view=(\d+) content=(\d+)$') {
                $m = $Matches
                if ([long]$m[1] -lt $Since -or [int]$m[5] -lt 6 -or [int]$m[6] -le [int]$m[5]) { break }
                $offset = [int]$m[4]
                if (($Position -eq 'top' -and $offset -le 1) -or ($Position -eq 'down' -and $offset -gt 3)) {
                    return [PSCustomObject]@{ X=[int]$m[2]; Y=[int]$m[3]; Offset=$offset; View=[int]$m[5]; Content=[int]$m[6] }
                }
                break
            }
        }
        Start-Sleep -Milliseconds 100
    } until ([DateTime]::UtcNow -ge $deadline)
    throw "Scene Tree: did not observe a scrollable viewport at position '$Position'."
}
function Get-RenderedTreeShot([IntPtr]$Window, [string]$Position) {
    $request = Join-Path $out 'tree-render-request.txt'
    $shotPath = Join-Path $out "tree-render-$Position.png"
    $pending = "$request.pending"
    [IO.File]::WriteAllText($pending, $Position)
    [IO.File]::Move($pending, $request, $true)
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) { throw 'Scene Tree lost the foreground window before screenshot.' }
        if (Test-Path -LiteralPath $shotPath) {
            $src = $null
            try {
                $src = [System.Drawing.Image]::FromFile($shotPath)
                return [System.Drawing.Bitmap]::new($src)
            } catch {
                # Read only a complete PNG. A save in progress is not a screenshot.
            } finally { if ($src) { $src.Dispose() } }
        }
        Start-Sleep -Milliseconds 80
    } until ([DateTime]::UtcNow -ge $deadline)
    $captureTrace = @(Get-Content -LiteralPath (Join-Path $out 'reopen.stderr.txt') |
        Where-Object { $_ -match 'RILL_TREE_CAPTURE:|Cannot save screenshot' })
    throw "Scene Tree: did not capture renderer frame '$Position'. Trace: $($captureTrace -join '; ')"
}
function Get-TreePixelDelta($Base, $Current, $Region) {
    $changed = $total = 0
    for ($y = $Region.Top; $y -lt $Region.Bottom; $y += 2) {
        for ($x = $Region.Left; $x -lt $Region.Right; $x += 2) {
            $a = $Base.GetPixel($x, $y)
            $b = $Current.GetPixel($x, $y)
            if (([math]::Abs([int]$a.R - [int]$b.R) + [math]::Abs([int]$a.G - [int]$b.G) +
                [math]::Abs([int]$a.B - [int]$b.B)) -ge 60) { $changed++ }
            $total++
        }
    }
    return $changed / [double]$total
}
function Test-TreeScroll([IntPtr]$Window, $ClientOrigin, $Visible) {
    $first = Wait-TreeScroll $Window 0 'top'
    if ($first.View -lt 56) { throw "Scene Tree viewport too short: $($first.View) px, expected at least 56." }
    $point = [System.Drawing.Point]::new(($ClientOrigin.X + $first.X), ($ClientOrigin.Y + $first.Y))
    Report "Scene Tree: targeting ($($point.X),$($point.Y)) from client ($($ClientOrigin.X),$($ClientOrigin.Y)); viewport $($first.View) px."
    if (!$Visible.Contains($point)) { throw 'Scene Tree wheel target is outside the visible client.' }
    # Bevy screenshots are client-relative, unlike CopyFromScreen.
    $left = [math]::Max(0, $first.X - 142)
    $right = $first.X - 8
    $top = [int][math]::Floor($first.Y - $first.View / 2) + 4
    $height = $first.View - 8
    $region = [System.Drawing.Rectangle]::new($left, $top, ($right-$left), $height)
    [System.Windows.Forms.Cursor]::Position = $point
    Start-Sleep -Milliseconds 250
    $baseline = Get-RenderedTreeShot $Window 'before'
    try {
        if ($top -lt 0 -or $region.Bottom -gt $baseline.Height -or $region.Right -gt $baseline.Width -or $region.Width -lt 64) {
            throw 'Scene Tree: pixel verification crop outside the rendered client.'
        }
        $since = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        [BevyPlatformSmoke]::mouse_event(0x0800, 0, 0, [uint32]4294966936, [UIntPtr]::Zero) # wheel down 360
        $down = Wait-TreeScroll $Window $since 'down'
        $changed = Get-RenderedTreeShot $Window 'down'
        try { $visibleDown = Get-TreePixelDelta $baseline $changed $region }
        finally { $changed.Dispose() }
        $since = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        [BevyPlatformSmoke]::mouse_event(0x0800, 0, 0, 360, [UIntPtr]::Zero)
        $up = Wait-TreeScroll $Window $since 'top'
        $restored = Get-RenderedTreeShot $Window 'top'
        try { $visibleUp = Get-TreePixelDelta $baseline $restored $region }
        finally { $restored.Dispose() }
        Report "Scene Tree: native wheel moved offset $($first.Offset) -> $($down.Offset) -> $($up.Offset) px (viewport $($first.View), content $($first.Content))."
        Report ('Scene Tree: renderer row delta after down/up {0:P1} / {1:P1}; crop {2}.' -f $visibleDown, $visibleUp, $region)
        if ($visibleDown -lt 0.025 -or $visibleUp -gt 0.008) {
            throw 'Scene Tree: rendered row pixels did not scroll and return to the baseline.'
        }
    } finally { $baseline.Dispose() }
}
function Get-SceneFieldRegion($Frame, $Visible, $ClientOrigin, [string]$Trace) {
    # Use the last real widget geometry rather than assuming a splitter position.
    $line = Get-Content -LiteralPath $Trace -Tail 160 |
        Where-Object { $_ -match '^RILL_INSPECTOR_FIELD: ' } | Select-Object -Last 1
    if (!$line -or $line -notmatch '^RILL_INSPECTOR_FIELD: left=(-?\d+) top=(-?\d+) right=(-?\d+) bottom=(-?\d+)$') {
        throw 'Inspector: did not observe the scene-name field rectangle.'
    }
    $left = [int]$Matches[1] + $ClientOrigin.X - $Visible.X
    $top = [int]$Matches[2] + $ClientOrigin.Y - $Visible.Y
    $width = [int]$Matches[3] - [int]$Matches[1]
    $height = [int]$Matches[4] - [int]$Matches[2]
    if ($left -lt 0 -or $top -lt 0 -or $width -lt 30 -or $height -lt 14 -or
        ($left + $width) -gt $Frame.Width -or ($top + $height) -gt $Frame.Height) {
        throw 'Inspector: scene-name field is outside the visible client.'
    }
    [System.Drawing.Rectangle]::new($left, $top, $width, $height)
}
function Read-SceneField($Frame, [string]$Label, [System.Drawing.Rectangle]$region) {
    # Search only inside the editable field, not the matching Scene Tree or tab.
    $left = $region.Left
    $top = $region.Top
    # Both fixture names are short and the text field is left aligned.
    # Avoid a very wide, nearly empty image that Windows OCR can skip.
    $width = [Math]::Min(96, $region.Width)
    $height = $region.Height
    $textRegion = [System.Drawing.Rectangle]::new($left, $top, $width, $height)
    $crop = $Frame.Clone($textRegion, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $ocrPath = Join-Path $out 'last-scene-field.png'
    # Native Windows OCR missed the small but complete 12 px text on the
    # runner. Magnify the same crop and convert the detected center back.
    $scale = 3
    $pad = 12
    $scaled = [System.Drawing.Bitmap]::new($width * $scale + 2 * $pad, $height * $scale + 2 * $pad)
    try {
        $g = [System.Drawing.Graphics]::FromImage($scaled)
        try {
            $g.Clear([System.Drawing.Color]::FromArgb(28, 29, 33))
            $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $dest = [System.Drawing.Rectangle]::new($pad, $pad, $width * $scale, $height * $scale)
            $g.DrawImage($crop, $dest)
        } finally { $g.Dispose() }
        $scaled.Save($ocrPath, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally { $scaled.Dispose(); $crop.Dispose() }
    $json = & $ocrHost -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $ocr -Png $ocrPath
    if ($LASTEXITCODE -ne 0) { throw "Inspector OCR failed ($LASTEXITCODE)." }
    $words = @($json | ConvertFrom-Json)
    $hits = @($words | Where-Object { $_.text -ieq $Label })
    Report "Inspector: expected '$Label'; read '$((@($words | ForEach-Object text)) -join ' ')'." | Out-Host
    if ($hits.Count -ne 1) { throw "Expected one '$Label' in the Inspector scene-name field." }
    $cx = ($hits[0].x + $hits[0].w / 2 - $pad) / $scale
    $cy = ($hits[0].y + $hits[0].h / 2 - $pad) / $scale
    if ($cx -lt 0 -or $cx -ge $width -or $cy -lt 0 -or $cy -ge $height) {
        throw 'Inspector OCR center was outside the original crop.'
    }
    [System.Drawing.Point]::new($left + [int]$cx, $top + [int]$cy)
}
function Send-InspectorChord([IntPtr]$Window, [byte]$Modifier, [byte]$Key) {
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Inspector: editor lost focus before the keyboard shortcut.'
    }
    [BevyPlatformSmoke]::keybd_event($Modifier, 0, 0, [UIntPtr]::Zero)
    try {
        Start-Sleep -Milliseconds 250
        Send-EditorKey $Window $Key
        Start-Sleep -Milliseconds 150
    } finally { [BevyPlatformSmoke]::keybd_event($Modifier, 0, 2, [UIntPtr]::Zero) }
}
function Edit-SceneName([IntPtr]$Window, $Visible, $Frame, [string]$OldName, [string]$NewName, [System.Drawing.Rectangle]$Field) {
    $point = Read-SceneField $Frame $OldName $Field
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Inspector: editor lost focus before the click.'
    }
    [System.Windows.Forms.Cursor]::Position =
        [System.Drawing.Point]::new($Visible.X + $point.X, $Visible.Y + $point.Y)
    # Let the slow software-rendered UI observe pointer hover before mouse-down.
    Start-Sleep -Milliseconds 500
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Inspector: editor lost focus during hover.'
    }
    [BevyPlatformSmoke]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    try { Start-Sleep -Milliseconds 350 }
    finally { [BevyPlatformSmoke]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 500
    Report "Inspector: clicked screen x=$($Visible.X + $point.X) y=$($Visible.Y + $point.Y)."
    # This build disables bevy_egui's manage_clipboard feature. Exercise the
    # supported keyboard path instead and let the software-rendered UI consume
    # each input before the next one. No retries or direct fixture writes.
    # Keep Control down until egui has consumed the select-all, not merely
    # until Windows reports a key event. Do not start typing into a caret.
    $trace = Join-Path $out 'editor.stderr.txt'
    $since = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    [BevyPlatformSmoke]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
    try {
        Start-Sleep -Milliseconds 250
        Send-EditorKey $Window 0x41
        $selectionDeadline = [DateTime]::UtcNow.AddSeconds(3)
        $confirmed = $false
        do {
            if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
                throw 'Inspector: editor lost focus while selecting the old name.'
            }
            $confirmed = $null -ne (Get-Content -LiteralPath $trace -Tail 30 |
                Where-Object {
                    $_ -match '^RILL_INSPECTOR_SMOKE: ms=(\d+) .*focus=true selected=true changed=false keys=[1-9]\d* text_events=0 length=7 expected_match=false$' -and
                        [long]$Matches[1] -ge $since
                } | Select-Object -Last 1)
            if (!$confirmed) { Start-Sleep -Milliseconds 100 }
        } until ($confirmed -or [DateTime]::UtcNow -ge $selectionDeadline)
        if (!$confirmed) { throw 'Inspector: editor did not consume Ctrl+A as a selection.' }
        Report 'Inspector: editor confirmed the old name is selected.'
    } finally { [BevyPlatformSmoke]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 350
    $selection = [System.Drawing.Bitmap]::new($Visible.Width, $Visible.Height)
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($selection)
        try { $graphics.CopyFromScreen($Visible.Location, [System.Drawing.Point]::Empty, $Visible.Size) }
        finally { $graphics.Dispose() }
        $selection.Save((Join-Path $out '04a-inspector-selection.png'), [System.Drawing.Imaging.ImageFormat]::Png)
    } finally { $selection.Dispose() }
    $typingSince = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    foreach ($letter in $NewName.ToCharArray()) {
        $vk = [byte][char]([char]::ToUpperInvariant($letter))
        if ($vk -lt 0x41 -or $vk -gt 0x5A) { throw 'Inspector fixture accepts ASCII letters only.' }
        if ([char]::IsUpper($letter)) { Send-InspectorChord $Window 0x10 $vk }
        else { Send-EditorKey $Window $vk }
        Start-Sleep -Milliseconds 350
    }
    Start-Sleep -Milliseconds 500
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Inspector: editor lost focus before the pre-save capture.'
    }
    $typedDeadline = [DateTime]::UtcNow.AddSeconds(3)
    $exactText = $false
    do {
        if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
            throw 'Inspector: editor lost focus while accepting the new name.'
        }
        $exactText = $null -ne (Get-Content -LiteralPath $trace -Tail 30 |
            Where-Object {
                $_ -match '^RILL_INSPECTOR_SMOKE: ms=(\d+) .*focus=true selected=false changed=true .*expected_match=true$' -and
                    [long]$Matches[1] -ge $typingSince
            } | Select-Object -Last 1)
        if (!$exactText) { Start-Sleep -Milliseconds 100 }
    } until ($exactText -or [DateTime]::UtcNow -ge $typedDeadline)
    if (!$exactText) { throw 'Inspector: field did not contain the exact intended name.' }
    $edited = [System.Drawing.Bitmap]::new($Visible.Width, $Visible.Height)
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($edited)
        try { $graphics.CopyFromScreen($Visible.Location, [System.Drawing.Point]::Empty, $Visible.Size) }
        finally { $graphics.Dispose() }
        $edited.Save((Join-Path $out '04b-inspector-before-save.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        try {
            [void](Read-SceneField $edited $NewName $Field)
        } catch {
            Report ('Inspector: pre-save screenshot did not corroborate the exact field value: ' + $_.Exception.Message)
        }
    } finally { $edited.Dispose() }
    # The first window's capture can be stale. Require exact app state here;
    # strict project JSON and OCR in the fresh editor remain mandatory.
    Report "Inspector: exact value confirmed by the widget before Ctrl+S."
    Send-EditorKey $Window 0x09 # Leave the text field; saving is a separate step.
}
function Save-EditorProject([IntPtr]$Window, $Editor, [string]$Project, [string]$ExpectedScenes) {
    $projectFile = Join-Path $Project 'project.json'
    # Require a fresh write and compare actual data, not a GUI toast.
    $stale = [DateTime]::new(2000,1,1,0,0,0,[DateTimeKind]::Utc)
    [System.IO.File]::SetLastWriteTimeUtc($projectFile, $stale)
    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $Window) {
        throw 'Ctrl+S: editor lost focus before the save.'
    }
    [BevyPlatformSmoke]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) # Ctrl down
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
    } finally { [BevyPlatformSmoke]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
    $saved = Get-Content -LiteralPath $projectFile -Raw | ConvertFrom-Json
    $afterScene = $saved.scenes | ConvertTo-Json -Depth 100 -Compress
    if ($afterScene -cne $ExpectedScenes) {
        $expected = $ExpectedScenes | ConvertFrom-Json
        Report "Ctrl+S mismatch: first saved scene '$($saved.scenes[0].name)', expected '$(@($expected)[0].name)'."
        # Fixture data only. Keep both versions to separate the rename from unrelated save normalization.
        Set-Content -LiteralPath (Join-Path $out 'expected-scenes.json') -Value $ExpectedScenes -Encoding utf8
        Set-Content -LiteralPath (Join-Path $out 'saved-scenes.json') -Value $afterScene -Encoding utf8
        throw 'Ctrl+S: saved scenes do not match the single expected Inspector rename.'
    }
    $check = Start-Process -FilePath $Binary -ArgumentList "--check ""$Project""" -PassThru -Wait
    if ($check.ExitCode -ne 0) { throw "Ctrl+S: saved project failed --check ($($check.ExitCode))." }
    Report 'Ctrl+S: project.json rewritten; only the expected scene name changed; --check passed.'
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
public static class BevyPlatformSmoke {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w, out Rect r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr w, ref Point p);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr w, int command);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpiContext);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
}
'@
    # Use physical pixels for both Win32 coordinates and the screen copy.
    $oldDpi = [BevyPlatformSmoke]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
    if ($oldDpi -eq [IntPtr]::Zero) { throw 'Could not set per-monitor DPI awareness for capture.' }
    New-Item -ItemType Directory -Path $sourceHome -Force | Out-Null
    Report 'Unicode path fixture: fresh source in Cyrillic parent; export, relocation, and independent working directory use Cyrillic and spaces.'
    $demo = Start-Process -FilePath $Binary -ArgumentList "--platform ""$project""" -PassThru -Wait
    if ($demo.ExitCode -ne 0 -or -not (Test-Path -LiteralPath (Join-Path $project 'project.json'))) {
        throw "Platform template creation failed with exit $($demo.ExitCode)."
    }
    # Apply a test-only script to the new template, not samples/Skyline.
    $path = Join-Path $project 'project.json'
    $fixture = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    if ($null -eq $fixture.scenes[0].platform) { throw 'Expected a fresh 2D platform scene.' }
    $pilots = @($fixture.scenes[0].actors | Where-Object name -eq 'Pilot')
    if ($pilots.Count -ne 1) { throw 'Expected exactly one template Pilot.' }
    $pilots[0].script = @'
if state == 0 && grounded { state = 1; }
if state == 1 && vy > 1.0 { state = 2; }
if state == 2 && landed { state = 3; }
if state == 1 { hint = "FRESH READY"; }
if state == 3 { hint = "FRESH LANDED"; }
'@
    [IO.File]::WriteAllText($path, ($fixture | ConvertTo-Json -Depth 100), [Text.UTF8Encoding]::new($false))
    $check = Start-Process -FilePath $Binary -ArgumentList "--check ""$project""" -PassThru -Wait
    if ($check.ExitCode -ne 0) { throw 'Fresh 2D fixture did not pass --check.' }
    $ocr = Join-Path $PSScriptRoot 'windows-smoke-ocr.ps1'
    $ocrHost = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    $launch = @{
        FilePath = $Binary
        ArgumentList = "--edit ""$project"""
        PassThru = $true
        RedirectStandardOutput = (Join-Path $out 'editor.stdout.txt')
        RedirectStandardError = (Join-Path $out 'editor.stderr.txt')
    }
    $oldSceneName = [string]$fixture.scenes[0].name
    $newSceneName = 'Harbor'
    if ($oldSceneName -cne 'Skyline') { throw 'Expected the Skyline template scene before rename.' }
    # Restrict the application's event trace to this synthetic editor process.
    $previousInspectorSmoke = $env:RILL_INSPECTOR_SMOKE
    try {
        $env:RILL_INSPECTOR_SMOKE = $newSceneName
        $editor = Start-Process @launch
    } finally {
        $env:RILL_INSPECTOR_SMOKE = $previousInspectorSmoke
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(65)
    $lastWindow = [IntPtr]::Zero
    $renderedFrames = 0
    $lastColors = 'not captured'
    $phase = 0
    $names = @('01-editor','02-f5-ready','03-f5-landed','04-escape','05-reopened','06-portable-ready','07-portable-landed')
    while ([DateTime]::UtcNow -lt $deadline) {
        $editor.Refresh()
        if ($editor.HasExited) { throw "Editor exited before capture: $($editor.ExitCode)." }
        $window = $editor.MainWindowHandle
        $expectedTitle = if ($phase -lt 5) { '^Bevy Editor.*FreshPlatformSmoke' } else { '^' + [regex]::Escape([string]$fixture.title) + '$' }
        if ($window -ne [IntPtr]::Zero -and $editor.MainWindowTitle -match $expectedTitle) {
            if ($window -ne $lastWindow) {
                # Maximize the temporary editor to fit the usable Windows screen.
                [void][BevyPlatformSmoke]::ShowWindowAsync($window, 3)
                $lastWindow = $window
            }
            [void][BevyPlatformSmoke]::SetForegroundWindow($window)
            Start-Sleep -Milliseconds 500
            if ([BevyPlatformSmoke]::GetForegroundWindow() -eq $window -and -not [BevyPlatformSmoke]::IsIconic($window)) {
                $rect = [BevyPlatformSmoke+Rect]::new()
                $origin = [BevyPlatformSmoke+Point]::new()
                if (-not [BevyPlatformSmoke]::GetClientRect($window, [ref]$rect) -or
                    -not [BevyPlatformSmoke]::ClientToScreen($window, [ref]$origin)) {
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
                    if ([BevyPlatformSmoke]::GetForegroundWindow() -ne $window) {
                        $renderedFrames = 0
                        continue
                    }
                    # ShowWindowAsync queues maximize. A new process can still give us
                    # its startup size; don't compare its header until it matches.
                    if ($phase -eq 4 -and ($frame.Width -ne $editorFrame.Width -or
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
                    $delta = if ($phase -eq 0) { 0.0 } elseif ($phase -lt 5) { Measure-HeaderDifference $editorFrame $frame } else { 0.0 }
                    $lastColors = "upper=$topColors middle=$middleColors headerDiff=$delta"
                    $frameMatches = switch ($phase) {
                        0 { $topColors -ge 12 -and $middleColors -ge 12 }
                        1 { $middleColors -ge 12 -and $delta -ge 0.18 }
                        2 { $middleColors -ge 12 -and $delta -ge 0.18 }
                        3 { $topColors -ge 12 -and $middleColors -ge 12 -and $delta -le 0.06 }
                        4 { $topColors -ge 12 -and $middleColors -ge 12 -and $delta -le 0.06 }
                        { $_ -in 5,6 } { $middleColors -ge 12 }
                    }
                    if ($frameMatches -and $phase -in 1,2,5,6) {
                        $width = [Math]::Min(900, $frame.Width)
                        $left = [int](($frame.Width - $width) / 2)
                        $region = [System.Drawing.Rectangle]::new($left, $frame.Height - 135, $width, 135)
                        $footer = $frame.Clone($region, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
                        $ocrPath = Join-Path $out 'last-footer.png'
                        try { $footer.Save($ocrPath, [System.Drawing.Imaging.ImageFormat]::Png) }
                        finally { $footer.Dispose() }
                        $words = & $ocrHost -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $ocr -Png $ocrPath
                        if ($LASTEXITCODE -ne 0) { throw "Windows OCR failed ($LASTEXITCODE)." }
                        $read = (@($words | ConvertFrom-Json) | ForEach-Object text) -join ' '
                        $read | Set-Content -LiteralPath (Join-Path $out 'last-footer.txt')
                        $expected = if ($phase -in 1,5) { 'READY' } else { 'LANDED' }
                        $frameMatches = $read -match ("\bFRESH\s+" + $expected + "\b")
                        $lastColors += "; OCR: $read"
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
                    if ($phase -eq 6) {
                        if (-not $editor.CloseMainWindow() -or -not $editor.WaitForExit(12000) -or $editor.ExitCode -ne 0) {
                            throw 'Portable: game did not exit cleanly after the OS close request.'
                        }
                        Report 'Portable: relocated Game.exe painted, responded to Space with a new landing, and exited 0 after OS close.'
                        return
                    }
                    if ($phase -eq 4) {
                        $field = Get-SceneFieldRegion $frame $visible $origin (Join-Path $out 'reopen.stderr.txt')
                        [void](Read-SceneField $frame $newSceneName $field)
                        Report "Reopen: renamed scene visible in the Inspector."
                        Report "Reopen: fresh editor process $($editor.Id) loaded the saved project and restored the editor header."
                        Test-TreeScroll $window $origin $visible
                        Stop-Process -Id $editor.Id
                        if (-not $editor.WaitForExit(5000)) { throw 'Portable: reopened editor did not exit.' }
                        $export = Join-Path $root 'Исходный экспорт'
                        $relocated = Join-Path $root 'Перенесённая игра'
                        $unrelated = Join-Path $root 'Отдельный рабочий каталог'
                        $pack = Start-Process -FilePath $Binary -ArgumentList "--export ""$project"" ""$export""" -PassThru -Wait
                        if ($pack.ExitCode -ne 0) { throw "Portable: export failed ($($pack.ExitCode))." }
                        Move-Item -LiteralPath $project -Destination (Join-Path $root 'Архив исходника')
                        Move-Item -LiteralPath $export -Destination $relocated
                        New-Item -ItemType Directory -Path $unrelated | Out-Null
                        if ((Test-Path -LiteralPath $project) -or (Test-Path -LiteralPath $export)) {
                            throw 'Portable: an original path remained after relocation.'
                        }
                        $portable = Join-Path $relocated 'Game.exe'
                        $editor = Start-Process -FilePath $portable -WorkingDirectory $unrelated -PassThru `
                            -RedirectStandardOutput (Join-Path $out 'portable.stdout.txt') `
                            -RedirectStandardError (Join-Path $out 'portable.stderr.txt')
                        $lastWindow = [IntPtr]::Zero
                    } elseif ($phase -eq 3) {
                        $expect = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
                        if ($expect.scenes[0].name -cne $oldSceneName) { throw 'Disk scene changed before Inspector edit.' }
                        $expect.scenes[0].name = $newSceneName
                        $expectedScenes = $expect.scenes | ConvertTo-Json -Depth 100 -Compress
                        $field = Get-SceneFieldRegion $frame $visible $origin (Join-Path $out 'editor.stderr.txt')
                        Edit-SceneName $window $visible $frame $oldSceneName $newSceneName $field
                        Save-EditorProject $window $editor $project $expectedScenes
                        # Close the first process before asking a new editor to
                        # load the saved file from disk. Keep separate logs.
                        $firstEditorId = $editor.Id
                        Stop-Process -Id $firstEditorId
                        if (-not $editor.WaitForExit(5000)) { throw 'Reopen: first editor did not exit.' }
                        $launch.RedirectStandardOutput = Join-Path $out 'reopen.stdout.txt'
                        $launch.RedirectStandardError = Join-Path $out 'reopen.stderr.txt'
                        $previousTreeSmoke = $env:RILL_TREE_SCROLL_SMOKE
                        try {
                            $env:RILL_TREE_SCROLL_SMOKE = (Resolve-Path -LiteralPath $out).Path
                            $env:RILL_INSPECTOR_SMOKE = $newSceneName
                            $editor = Start-Process @launch
                        } finally {
                            $env:RILL_TREE_SCROLL_SMOKE = $previousTreeSmoke
                            $env:RILL_INSPECTOR_SMOKE = $previousInspectorSmoke
                        }
                        if ($editor.Id -eq $firstEditorId) { throw 'Reopen: expected a new editor process.' }
                        $lastWindow = [IntPtr]::Zero
                    } elseif ($phase -eq 0) {
                        $editorFrame = [System.Drawing.Bitmap]::new($frame)
                        Send-EditorKey $window 0x74 # F5
                    } elseif ($phase -eq 5) {
                        Send-StableJump $window 'Portable'
                    } elseif ($phase -eq 1) {
                        Send-StableJump $window 'F5' # Same single Space hold as the standalone game.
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
    if ($oldDpi -ne [IntPtr]::Zero) { [void][BevyPlatformSmoke]::SetThreadDpiAwarenessContext($oldDpi) }
    if ($null -ne $editor -and -not $editor.HasExited) {
        Stop-Process -Id $editor.Id -ErrorAction SilentlyContinue
        [void]$editor.WaitForExit(3000)
    }
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
}
