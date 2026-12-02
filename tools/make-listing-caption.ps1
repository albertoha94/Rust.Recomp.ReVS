# Adds a caption to a screenshot for the store listing / release page, in the style of the title
# screen's "Press any key" (make-title-press.ps1): a mint serif (Palatino Linotype) with wide letter
# spacing, a thin dark edge and a soft teal glow. An optional second, smaller line goes under it.
#   -In / -Out: the screenshot (BMP or PNG) and the PNG to write.
#   -Place Band: in the black band under a split-screen picture (2 players: the window's bars).
#   -Place Overlay: over the picture's foot, on a dark gradient (pictures with no black band).
# Screenshots are made from your own copy of the game: keep them out of the repository (listing/ is
# git-ignored).
param(
    [Parameter(Mandatory)][string]$In,
    [Parameter(Mandatory)][string]$Out,
    [Parameter(Mandatory)][string]$Title,
    [string]$Sub = "",
    [ValidateSet("Band", "Overlay")][string]$Place = "Overlay"
)
Add-Type -AssemblyName System.Drawing
$family = New-Object System.Drawing.FontFamily "Palatino Linotype"
$style = [int][System.Drawing.FontStyle]::Regular

# One line as a path, letter by letter (for the wide spacing), its left edge at 0 and baseline at 0.
function New-LinePath([string]$text, [double]$em, [double]$trackK) {
    $ascent = $em * $family.GetCellAscent($style) / $family.GetEmHeight($style)
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $probe = New-Object System.Drawing.Bitmap 1, 1
    $pg = [System.Drawing.Graphics]::FromImage($probe)
    $font = New-Object System.Drawing.Font $family, $em, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
    $fmt = [System.Drawing.StringFormat]::GenericTypographic
    $fmt.FormatFlags = $fmt.FormatFlags -bor [System.Drawing.StringFormatFlags]::MeasureTrailingSpaces
    $x = 0.0
    foreach ($c in $text.ToCharArray()) {
        $s = [string]$c
        $path.AddString($s, $family, $style, $em, (New-Object System.Drawing.PointF $x, (-$ascent)), $fmt)
        $x += $pg.MeasureString($s, $font, 8000, $fmt).Width + $trackK * $em
    }
    $pg.Dispose(); $probe.Dispose(); $font.Dispose()
    return $path
}

# Draws a line centred on cx with its baseline at y: glow, dark edge, mint gradient fill.
function Draw-Line($g, [string]$text, [double]$em, [double]$cx, [double]$y, [double]$glow, [int]$alpha) {
    $path = New-LinePath $text $em 0.09
    $b = $path.GetBounds()
    $m = New-Object System.Drawing.Drawing2D.Matrix
    $m.Translate($cx - $b.Width / 2 - $b.X, $y)
    $path.Transform($m)
    for ($i = 0; $i -lt 9; $i++) {
        $pw = $glow * 2 * (1 - $i / 9.0)
        $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(15, 50, 175, 150)), $pw
        $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $g.DrawPath($pen, $path)
        $pen.Dispose()
    }
    $edge = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(150, 10, 45, 40)), ([math]::Max(2.0, $em / 28))
    $edge.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawPath($edge, $path)
    $edge.Dispose()
    $top = $y - 0.72 * $em
    $fill = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.PointF 0, ($top - 1)), (New-Object System.Drawing.PointF 0, ($y + 1)), ([System.Drawing.Color]::FromArgb($alpha, 145, 245, 220)), ([System.Drawing.Color]::FromArgb($alpha, 88, 198, 170))
    $g.FillPath($fill, $path)
    $fill.Dispose(); $path.Dispose()
}

$src = [System.Drawing.Image]::FromFile((Resolve-Path $In))
$W = $src.Width; $H = $src.Height
$bmp = New-Object System.Drawing.Bitmap $W, $H, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.DrawImage($src, 0, 0, $W, $H)
$src.Dispose()

$k = $W / 1920.0
$em = 76 * $k; $subEm = 34 * $k
$hasSub = $Sub -ne ""
if ($Place -eq "Band") {
    # The window's black band under the picture: find where the picture ends (last non-black row).
    $bottom = $H
    for ($y = $H - 1; $y -gt $H / 2; $y--) {
        $p = $bmp.GetPixel([int]($W / 4), $y)
        if (($p.R + $p.G + $p.B) -gt 30) { $bottom = $y + 1; break }
    }
    $mid = ($bottom + $H) / 2
} else {
    # A dark gradient over the picture's foot.
    $band = [int]((&{ if ($hasSub) { 300 } else { 220 } }) * $k)
    $rect = New-Object System.Drawing.Rectangle 0, ($H - $band), $W, $band
    $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.PointF 0, ($H - $band - 1)), (New-Object System.Drawing.PointF 0, $H), ([System.Drawing.Color]::FromArgb(0, 0, 8, 8)), ([System.Drawing.Color]::FromArgb(240, 0, 8, 8))
    $g.FillRectangle($grad, $rect)
    $grad.Dispose()
    $mid = $H - $band * 0.42
}
# Baselines: the title (and the line under it) centred on $mid.
if ($hasSub) {
    $titleBase = $mid - 0.05 * $em
    $subBase = $titleBase + 0.78 * $em
} else {
    $titleBase = $mid + 0.3 * $em
}
Draw-Line $g $Title $em ($W / 2) $titleBase (24 * $k) 255
if ($hasSub) {
    Draw-Line $g $Sub $subEm ($W / 2) $subBase (12 * $k) 225
}
$g.Dispose()
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output "$Out ($W x $H)"
