# Renders tools/revs-run/assets/rank_6_8.png: "6th", "7th", "8th" for the Total Results rows of 8-player
# matches (the game has "1st".."5th" only). Three 46 x 26 tiles at 4x (184 x 104 each), like the game's
# small rank pictures: a tall, narrow geometric sans (Century Gothic, squeezed), the letters' core
# 12 points high from y 7, in one colour with a soft glow of the same colour. textures.rs puts them on
# the rank sheet next to "5th" and the results rows point at them.
# -Glow: alpha (of 255) of each of the 8 glow strokes; 30 matches the game's glow and make-rank-art-lang.ps1.
param([string]$Style = "Regular", [int]$Glow = 30, [string]$Out = "")
Add-Type -AssemblyName System.Drawing
if ($Out -eq "") { $Out = Join-Path $PSScriptRoot "revs-run\assets\rank_6_8.png" }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$k = 4; $tw = 46 * $k; $th = 26 * $k
# The game's core box for "5th": x 12..32, y 7..18 (inclusive) in its tile.
$coreX = 12 * $k; $coreY = 7 * $k; $coreW = 21 * $k; $coreH = 12 * $k
$ranks = @(
    @{ Text = "6th"; Colour = @(40, 190, 225) },
    @{ Text = "7th"; Colour = @(70, 205, 95) },
    @{ Text = "8th"; Colour = @(180, 180, 190) }
)
$family = New-Object System.Drawing.FontFamily "Century Gothic"
$fs = [System.Drawing.FontStyle]$Style
$bmp = New-Object System.Drawing.Bitmap ($tw * 3), $th, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.Clear([System.Drawing.Color]::Transparent)
$fmt = [System.Drawing.StringFormat]::GenericTypographic
for ($i = 0; $i -lt 3; $i++) {
    $r = $ranks[$i]
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddString($r.Text, $family, [int]$fs, 100.0, (New-Object System.Drawing.PointF 0, 0), $fmt)
    # Squeeze and scale the letters into the core box (cap height and width of the game's "5th").
    $b = $path.GetBounds()
    $m = New-Object System.Drawing.Drawing2D.Matrix
    $m.Translate($i * $tw + $coreX, $coreY)
    $m.Scale($coreW / $b.Width, $coreH / $b.Height)
    $m.Translate(-$b.X, -$b.Y)
    $path.Transform($m)
    $c = $r.Colour
    # The glow: wide faint strokes in the letters' colour, narrowing towards them.
    for ($j = 0; $j -lt 8; $j++) {
        $pw = 4.5 * $k * (1 - $j / 8.0)
        $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb($Glow, $c[0], $c[1], $c[2])), $pw
        $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $g.DrawPath($pen, $path)
        $pen.Dispose()
    }
    # The letters, a little bolder than the font's regular weight (the game's strokes are ~2 points).
    $fill = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, $c[0], $c[1], $c[2]))
    $g.FillPath($fill, $path)
    $edge = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, $c[0], $c[1], $c[2])), (0.45 * $k)
    $edge.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawPath($edge, $path)
    $fill.Dispose(); $edge.Dispose(); $path.Dispose()
}
$g.Dispose()
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
Write-Output "$Out ($($tw * 3) x $th)"
