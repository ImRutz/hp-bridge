param(
    [string]$Page = 'home',
    [string]$Out = '',
    [string]$DataDir = (Join-Path $env:TEMP 'hpb_qa_data'),
    [string]$Size = '1280x820',
    [string]$Pos = '36,36',
    [int]$WaitSec = 5,
    [switch]$Fresh,
    [switch]$Release,
    [string[]]$ExtraArgs = @()
)
# Launches HPBridge for a moment and captures the primary screen to a PNG.
# Used for visual QA of every page (run with -Page <slug>).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent $PSScriptRoot
$exe = if ($Release) { Join-Path $root 'target\release\hp-bridge.exe' } else { Join-Path $root 'target\debug\hp-bridge.exe' }
if (-not (Test-Path $exe)) { throw "exe not found: $exe" }
if (-not $Out) { $Out = Join-Path $env:TEMP ("hpb_shot_{0}.png" -f $Page) }
$outDir = Split-Path -Parent $Out
if ($outDir -and -not (Test-Path $outDir)) { New-Item -ItemType Directory -Force -Path $outDir | Out-Null }
if ($Fresh -and (Test-Path $DataDir)) { Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue }

$argList = @('--page', $Page, '--data-dir', $DataDir, '--size', $Size, '--pos', $Pos) + $ExtraArgs
$proc = Start-Process -FilePath $exe -ArgumentList $argList -PassThru
try {
    Start-Sleep -Seconds $WaitSec
    if ($proc.HasExited) { throw "HPBridge exited early with code $($proc.ExitCode)" }
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.X, $b.Y, 0, 0, $b.Size)
    $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    "saved $Out ($([math]::Round((Get-Item $Out).Length / 1KB)) KB) page=$Page"
} finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
}
