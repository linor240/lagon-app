# Draws the Lagon logo "C" (the little face) at every icon size, as PNGs in $out.
param([string]$out)
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force $out | Out-Null

function RoundRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
  $p = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = 2 * $r
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}

foreach ($s in 16, 20, 24, 32, 40, 48, 64, 128, 256) {
  $bmp = New-Object System.Drawing.Bitmap $s, $s, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'
  $g.PixelOffsetMode = 'HighQuality'
  $g.Clear([System.Drawing.Color]::Transparent)

  # tile: near-black, with a faint light rim so it stays visible on a dark taskbar
  $r = [Math]::Max(3, $s * 0.23)
  $tile = RoundRect 0 0 $s $s $r
  $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 10, 10, 14))), $tile)
  $rimW = [Math]::Max(1, $s / 64)
  $rim = RoundRect ($rimW / 2) ($rimW / 2) ($s - $rimW) ($s - $rimW) ([Math]::Max(2.5, $r - $rimW / 2))
  $g.DrawPath((New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(46, 255, 255, 255)), $rimW), $rim)

  # eyes (snapped to whole pixels at small sizes so they stay sharp)
  $ew = [Math]::Max(2, [Math]::Round($s * 0.135))
  $eh = [Math]::Max(3, [Math]::Round($s * 0.2))
  $ey = [Math]::Round($s * 0.44 - $eh / 2)
  $white = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::White)
  foreach ($cx in 0.345, 0.655) {
    $ex = [Math]::Round($s * $cx - $ew / 2)
    if ($s -le 24) { $g.FillRectangle($white, $ex, $ey, $ew, $eh) }
    else { $g.FillPath($white, (RoundRect $ex $ey $ew $eh ($ew / 2))) }
  }
  # pink cheeks (too small to read under 24 px)
  if ($s -ge 24) {
    $pink = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(230, 237, 147, 177))
    $cw = $s * 0.13; $ch = $s * 0.07; $cy = $s * 0.625 - $ch / 2
    $g.FillEllipse($pink, [float]($s * 0.24 - $cw / 2), [float]$cy, [float]$cw, [float]$ch)
    $g.FillEllipse($pink, [float]($s * 0.76 - $cw / 2), [float]$cy, [float]$cw, [float]$ch)
  }
  $g.Dispose()
  $bmp.Save((Join-Path $out "logo-$s.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

# preview: each size enlarged (nearest neighbour) side by side, on dark and light backgrounds
$sizes = 16, 24, 32, 48, 256
$pv = New-Object System.Drawing.Bitmap 1000, 560
$g = [System.Drawing.Graphics]::FromImage($pv)
$g.InterpolationMode = 'NearestNeighbor'
$g.PixelOffsetMode = 'Half'
$g.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(32, 32, 32))), 0, 0, 1000, 280)
$g.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(243, 243, 243))), 0, 280, 1000, 280)
$x = 10
foreach ($s in $sizes) {
  $img = [System.Drawing.Image]::FromFile((Join-Path $out "logo-$s.png"))
  $z = if ($s -eq 256) { 1 } else { [Math]::Floor(160 / $s) }
  $g.DrawImage($img, $x, 12, $s * $z, $s * $z)
  $g.DrawImage($img, $x, 292, $s * $z, $s * $z)
  $x += $s * $z + 20
  $img.Dispose()
}
$g.Dispose()
$pv.Save((Join-Path $out "preview.png"), [System.Drawing.Imaging.ImageFormat]::Png)
"done"
