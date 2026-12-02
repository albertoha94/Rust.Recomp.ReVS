# Renders tools/revs-run/assets/marker_5_8.png: the digits 5-8 for the "5P".."8P" marks over players 5-8 in
# 8-player matches (the game's mark sheet has 1-4 only, in each language's style: "1P", "P1", "J1", "1人").
# Four 16 x 32 cells at 4x (64 x 128 each), like the sheet's digits: pale grey, the core 18 points high from
# y 5 and about 11 wide from x 2, a darker drop shadow 2 points down and right and a faint glow. textures.rs
# puts each next to the sheet's own letter ("P", "J", "人") in an empty row of the sheet.
param([string]$Font = "Century Gothic", [string]$Style = "Bold", [string]$Out = "")
Add-Type -AssemblyName System.Drawing
if ($Out -eq "") { $Out = Join-Path $PSScriptRoot "revs-run\assets\marker_5_8.png" }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$k = 4; $cw = 16 * $k; $ch = 32 * $k
$coreX = 2 * $k; $coreY = 5 * $k; $coreW = 11 * $k; $coreH = 18 * $k
$family = New-Object System.Drawing.FontFamily $Font
$fs = [System.Drawing.FontStyle]$Style
$bmp = New-Object System.Drawing.Bitmap ($cw * 4), $ch, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.Clear([System.Drawing.Color]::Transparent)
$fmt = [System.Drawing.StringFormat]::GenericTypographic
for ($i = 0; $i -lt 4; $i++) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddString([string](5 + $i), $family, [int]$fs, 100.0, (New-Object System.Drawing.PointF 0, 0), $fmt)
    # Scale the digit into the core box.
    $b = $path.GetBounds()
    $m = New-Object System.Drawing.Drawing2D.Matrix
    $m.Translate($i * $cw + $coreX, $coreY)
    $m.Scale($coreW / $b.Width, $coreH / $b.Height)
    $m.Translate(-$b.X, -$b.Y)
    $path.Transform($m)
    # The faint glow: wide, very light strokes in the shadow's grey.
    for ($j = 0; $j -lt 4; $j++) {
        $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(14, 200, 200, 200)), (4.0 * $k * (1 - $j / 4.0))
        $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $g.DrawPath($pen, $path)
    }
    # The drop shadow, 2 points down and right, softened.
    $sh = $path.Clone()
    $sm = New-Object System.Drawing.Drawing2D.Matrix
    $sm.Translate(1.5 * $k, 1.5 * $k)
    $sh.Transform($sm)
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(70, 110, 110, 110)), (1.0 * $k)
    $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawPath($pen, $sh)
    $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(110, 100, 100, 100))), $sh)
    # The digit.
    $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 208, 208, 208))), $path)
}
$g.Dispose()
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output "wrote $Out"
