param(
    [string]$Page = 'home',
    [string]$DataDir = (Join-Path $env:TEMP 'hpb_qa_drive'),
    [string]$Size = '1280x820',
    [string]$Pos = '36,36',
    [string]$ActionList = '',
    [string]$OutDir = (Join-Path $env:TEMP 'hpb_shots'),
    [switch]$Fresh,
    [switch]$Release,
    [switch]$Demo
)
# Drives the real HPBridge window with synthetic mouse/keyboard input and
# captures screenshots between steps. Used for end-to-end interaction QA.
# Action syntax:  wait:800 | click:120,540 | drag:x1,y1,x2,y2[,steps[,delayMs]]
#                 sendkeys:text | key:13 | shot:name
# Pass -Demo to force the simulated phone; without it the app uses a real
# connected device if one is present (default: auto/demo when none).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class QaInput {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint uCode, uint uMapType);
}
"@
$root = Split-Path -Parent $PSScriptRoot
$exe = if ($Release) { Join-Path $root 'target\release\hp-bridge.exe' } else { Join-Path $root 'target\debug\hp-bridge.exe' }
if (-not (Test-Path $exe)) { throw "exe not found: $exe" }
if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Force -Path $OutDir | Out-Null }
if ($Fresh -and (Test-Path $DataDir)) { Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue }

function Shot([string]$name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.X, $b.Y, 0, 0, $b.Size)
    $p = Join-Path $OutDir ($name + '.png')
    $bmp.Save($p, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Output "shot $p"
}
function Click([int]$x, [int]$y) {
    [QaInput]::SetCursorPos($x, $y) | Out-Null
    Start-Sleep -Milliseconds 120
    [QaInput]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 95
    [QaInput]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
}
function KeyCombo([byte]$mod, [byte]$vk) {
    [QaInput]::keybd_event($mod, [byte][QaInput]::MapVirtualKey($mod, 0), 0, [UIntPtr]::Zero)
    [QaInput]::keybd_event($vk, [byte][QaInput]::MapVirtualKey($vk, 0), 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 40
    [QaInput]::keybd_event($vk, [byte][QaInput]::MapVirtualKey($vk, 0), 2, [UIntPtr]::Zero)
    [QaInput]::keybd_event($mod, [byte][QaInput]::MapVirtualKey($mod, 0), 2, [UIntPtr]::Zero)
}
function KeyTap([byte]$vk) {
    [QaInput]::keybd_event($vk, [byte][QaInput]::MapVirtualKey($vk, 0), 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 35
    [QaInput]::keybd_event($vk, [byte][QaInput]::MapVirtualKey($vk, 0), 2, [UIntPtr]::Zero)
}

$Actions = @($ActionList -split '\|' | Where-Object { $_ -ne '' })
$argList = @('--page', $Page, '--data-dir', $DataDir, '--size', $Size, '--pos', $Pos)
if ($Demo) { $argList = @('--demo') + $argList }
$proc = Start-Process -FilePath $exe -ArgumentList $argList -PassThru
try {
    $deadline = (Get-Date).AddSeconds(12)
    while ((Get-Date) -lt $deadline -and $proc.MainWindowHandle -eq 0) { Start-Sleep -Milliseconds 150; $proc.Refresh() }
    if ($proc.MainWindowHandle -ne 0) { [QaInput]::ShowWindow($proc.MainWindowHandle, 5) | Out-Null; [QaInput]::SetForegroundWindow($proc.MainWindowHandle) | Out-Null }
    Start-Sleep -Milliseconds 1200
    foreach ($a in $Actions) {
        $i = $a.IndexOf(':')
        $kind = if ($i -gt 0) { $a.Substring(0, $i) } else { $a }
        $arg = if ($i -gt 0) { $a.Substring($i + 1) } else { '' }
        switch ($kind) {
            'wait' { Start-Sleep -Milliseconds ([int]$arg) }
            'click' { $p = $arg.Split(','); Click ([int]$p[0]) ([int]$p[1]); Start-Sleep -Milliseconds 120 }
            'paste' {
                Set-Clipboard -Value $arg
                Start-Sleep -Milliseconds 150
                KeyCombo 0x11 0x56
                Start-Sleep -Milliseconds 200
            }
            'drag' {
                $p = $arg.Split(',')
                $x1 = [int]$p[0]; $y1 = [int]$p[1]; $x2 = [int]$p[2]; $y2 = [int]$p[3]
                $steps = if ($p.Length -gt 4) { [int]$p[4] } else { 12 }
                $delay = if ($p.Length -gt 5) { [int]$p[5] } else { 22 }
                [QaInput]::SetCursorPos($x1, $y1) | Out-Null
                Start-Sleep -Milliseconds 120
                [QaInput]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                Start-Sleep -Milliseconds 90
                for ($k = 1; $k -le $steps; $k++) {
                    $xx = [int]($x1 + ($x2 - $x1) * $k / $steps)
                    $yy = [int]($y1 + ($y2 - $y1) * $k / $steps)
                    [QaInput]::SetCursorPos($xx, $yy) | Out-Null
                    Start-Sleep -Milliseconds $delay
                }
                Start-Sleep -Milliseconds 80
                [QaInput]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
                Start-Sleep -Milliseconds 200
            }
            'sendkeys' { [System.Windows.Forms.SendKeys]::SendWait($arg); Start-Sleep -Milliseconds 200 }
            'key' { KeyTap ([byte][Convert]::ToInt32($arg, 16)); Start-Sleep -Milliseconds 120 }
            'shot' { Shot $arg }
            default { Write-Output "unknown action: $a" }
        }
    }
    Start-Sleep -Milliseconds 300
} finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    # Stop-Process -Force skips the app's graceful on_exit, so clean up any
    # streaming children it left behind (adb exec-out screenrecord + ffmpeg).
    Start-Sleep -Milliseconds 150
    try {
        Get-CimInstance Win32_Process -Filter "Name='adb.exe'" | Where-Object { $_.CommandLine -match 'screenrecord' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
        Get-CimInstance Win32_Process -Filter "Name='ffmpeg.exe'" | Where-Object { $_.CommandLine -match 'image2pipe' -and $_.CommandLine -match 'h264' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    } catch { }
}
