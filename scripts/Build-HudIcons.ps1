$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore,WindowsBase

$repo = Split-Path -Parent $PSScriptRoot
$icons = Get-Content -Raw -LiteralPath (Join-Path $repo 'src/device-icons.json') | ConvertFrom-Json
$size = 64
$stride = $size * 4
$masks = [System.Collections.Generic.List[byte]]::new()
foreach ($kind in 'controller','headset','mouse','keyboard','other','mic','micOff') {
    $path = [Windows.Media.Geometry]::Parse($icons.$kind)
    $visual = [Windows.Media.DrawingVisual]::new()
    $drawing = $visual.RenderOpen()
    $drawing.PushTransform([Windows.Media.ScaleTransform]::new($size / 20, $size / 20))
    $drawing.DrawGeometry([Windows.Media.Brushes]::White, $null, $path)
    $drawing.Close()
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new($size, $size, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $image.Render($visual)
    $pixels = [byte[]]::new($size * $stride)
    $image.CopyPixels($pixels, $stride, 0)
    for ($offset = 3; $offset -lt $pixels.Length; $offset += 4) {
        $masks.Add($pixels[$offset])
    }
}

[IO.File]::WriteAllBytes((Join-Path $repo 'src-tauri/src/hud-icons.alpha'), $masks.ToArray())
