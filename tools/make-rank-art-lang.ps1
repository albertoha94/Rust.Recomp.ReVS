# Renders tools/revs-run/assets/rank_6_8_<lang>.png: ranks 6-8 for the Total Results rows of 8-player matches
# on the French, Spanish and Chinese rank sheets (2d_cmn_07_fr / _sp / _ch1 / _ch2; the game has 1-5 only).
# The sibling of make-rank-art.ps1 (English "6th".."8th"), drawn the same way: three 46 x 26 tiles at 4x
# (184 x 104 each), one colour per rank (the English 6th-8th's cyan, green, grey) with a soft glow of the
# same colour. Each part of the picture (digit, suffix, Chinese characters) is fitted to the box that part
# has in the game's own 5th picture of that language, so size and placement match it:
#   fr  "6e"  "7e"  "8e"    (the game's small row: "1er" "2e" "3e" "4e" "5e")
#   es  "6º"  "7º"  "8º"    (the game's "1º".."5º", the º drawn as a plain raised ring)
#   zh  "第6名" "第7名" "第8名" (the same characters in the simplified and traditional sheets)
# Digits are Century Gothic like the English art, scaled as the font's "5" fitted to the game's "5", so 6-8
# keep the font's own proportions; the Chinese characters are Microsoft YaHei.
# -Glow: alpha (of 255) of each of the 8 glow strokes; 30 matches the game's glow (make-rank-art.ps1 uses the same).
param([ValidateSet("fr", "es", "zh")][string]$Lang = "fr", [string]$Style = "Regular", [int]$Glow = 30, [double]$Bold = 0.45, [string]$Out = "")
Add-Type -AssemblyName System.Drawing
if ($Out -eq "") { $Out = Join-Path $PSScriptRoot "revs-run\assets\rank_6_8_$Lang.png" }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$k = 4; $tw = 46 * $k; $th = 26 * $k
$ranks = @(
    @{ Digit = "6"; Colour = @(40, 190, 225) },
    @{ Digit = "7"; Colour = @(70, 205, 95) },
    @{ Digit = "8"; Colour = @(180, 180, 190) }
)
# Parts: text ("#" = the rank's digit), the glyph whose bounds are fitted to the box ("5" for digits, so
# 6-8 are scaled like the font's 5), font, and the box: x, y, w, h in game points inside the 46 x 26 tile
# (the core of the game's 5th picture, alpha >= 200).
$latin = "Century Gothic"; $cjk = "Microsoft YaHei"
$parts = @{
    fr = @(
        @{ Text = "#"; Ref = "5"; Font = $latin; Box = @(15, 7, 8, 12) },
        @{ Text = "e"; Ref = "e"; Font = $latin; Box = @(24, 10, 9, 9) }
    )
    es = @(
        @{ Text = "#"; Ref = "5"; Font = $latin; Box = @(16, 7, 7, 12) },
        @{ Text = "ring"; Box = @(24, 6, 6, 5) }
    )
    zh = @(
        @{ Text = [string][char]0x7B2C; Ref = [string][char]0x7B2C; Font = $cjk; Box = @(7, 5, 11, 15) },
        @{ Text = "#"; Ref = "5"; Font = $latin; Box = @(19, 6, 8, 14) },
        @{ Text = [string][char]0x540D; Ref = [string][char]0x540D; Font = $cjk; Box = @(28, 5, 10, 15) }
    )
}[$Lang]
$fs = [System.Drawing.FontStyle]$Style
$fmt = [System.Drawing.StringFormat]::GenericTypographic
function New-TextPath([string]$text, [string]$font) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $fam = New-Object System.Drawing.FontFamily $font
    $p.AddString($text, $fam, [int]$fs, 100.0, (New-Object System.Drawing.PointF 0, 0), $fmt)
    $fam.Dispose()
    return $p
}
$bmp = New-Object System.Drawing.Bitmap ($tw * 3), $th, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.Clear([System.Drawing.Color]::Transparent)
for ($i = 0; $i -lt 3; $i++) {
    $r = $ranks[$i]
    $c = $r.Colour
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath ([System.Drawing.Drawing2D.FillMode]::Winding)
    $ringPen = $null
    foreach ($part in $parts) {
        $bx = $i * $tw + $part.Box[0] * $k; $by = $part.Box[1] * $k
        $bw = $part.Box[2] * $k; $bh = $part.Box[3] * $k
        if ($part.Text -eq "ring") {
            # The Spanish º as the game draws it: a small round ring (5.5 points across, stroke 1.25 points,
            # drawn below), centred in its box.
            $ringPen = 1.25 * $k
            $d = 5.5 * $k - $ringPen
            $path.AddEllipse([single]($bx + ($bw - $d) / 2), [single]($by + ($bh - $d) / 2), [single]$d, [single]$d)
            continue
        }
        $text = $part.Text.Replace("#", $r.Digit)
        $ref = New-TextPath $part.Ref $part.Font
        $b = $ref.GetBounds(); $ref.Dispose()
        $p = New-TextPath $text $part.Font
        $m = New-Object System.Drawing.Drawing2D.Matrix
        $m.Translate($bx, $by)
        $m.Scale($bw / $b.Width, $bh / $b.Height)
        $m.Translate(-$b.X, -$b.Y)
        $p.Transform($m)
        $path.AddPath($p, $false)
        $p.Dispose(); $m.Dispose()
    }
    # The glow: wide faint strokes in the letters' colour, narrowing towards them (as make-rank-art.ps1).
    for ($j = 0; $j -lt 8; $j++) {
        $pw = 4.5 * $k * (1 - $j / 8.0)
        if ($ringPen) { $pw += $ringPen }
        $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb($Glow, $c[0], $c[1], $c[2])), $pw
        $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $g.DrawPath($pen, $path)
        $pen.Dispose()
    }
    $col = [System.Drawing.Color]::FromArgb(255, $c[0], $c[1], $c[2])
    if ($ringPen) {
        # The ring is a stroke, not a filled shape: draw the glyph parts filled and the ring stroked.
        $edge = New-Object System.Drawing.Pen $col, ($Bold * $k + 0.01)
        $edge.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $it = New-Object System.Drawing.Drawing2D.GraphicsPathIterator $path
        $sub = New-Object System.Drawing.Drawing2D.GraphicsPath
        $fill = New-Object System.Drawing.SolidBrush $col
        $closed = $false
        $n = $it.SubpathCount
        for ($s = 0; $s -lt $n; $s++) {
            $sub.Reset()
            [void]$it.NextSubpath($sub, [ref]$closed)
            if ($s -eq $n - 1) {
                $rp = New-Object System.Drawing.Pen $col, $ringPen
                $g.DrawPath($rp, $sub); $rp.Dispose()
            }
        }
        # Fill everything but the last subpath (the ring) as one path, so the digit's counters stay open.
        $digit = New-Object System.Drawing.Drawing2D.GraphicsPath ([System.Drawing.Drawing2D.FillMode]::Winding)
        $it.Rewind()
        for ($s = 0; $s -lt $n - 1; $s++) {
            $sub.Reset()
            [void]$it.NextSubpath($sub, [ref]$closed)
            $digit.AddPath($sub, $false)
        }
        $g.FillPath($fill, $digit)
        $g.DrawPath($edge, $digit)
        $digit.Dispose(); $sub.Dispose(); $it.Dispose(); $fill.Dispose(); $edge.Dispose()
    } else {
        # The letters, a little bolder than the font's regular weight (the game's strokes are ~2 points).
        $fill = New-Object System.Drawing.SolidBrush $col
        $g.FillPath($fill, $path)
        $edge = New-Object System.Drawing.Pen $col, ($Bold * $k + 0.01)
        $edge.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
        $g.DrawPath($edge, $path)
        $fill.Dispose(); $edge.Dispose()
    }
    $path.Dispose()
}
$g.Dispose()
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
Write-Output "$Out ($($tw * 3) x $th)"
