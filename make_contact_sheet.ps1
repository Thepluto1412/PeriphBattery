# make_contact_sheet.ps1
# Tạo bảng contact_sheet.png tổng hợp toàn bộ logo và số % pin phóng to 8x
# Ghi nhãn rõ ràng: tên thiết bị, kích thước, theme, trạng thái pin.

Add-Type -AssemblyName System.Drawing

$previewDir = "preview"
$outPng = Join-Path $previewDir "contact_sheet.png"

$devices = @(
    @{ id = "mouse_atk_x1"; name = "Chuột ATK X1 (Nearlink)"; kind = "Mouse" },
    @{ id = "headset_l30_pro"; name = "Tai nghe Over-Ear (L30 Pro)"; kind = "Headset" },
    @{ id = "gamepad_ds4"; name = "Tay cầm DualShock 4 (Sony)"; kind = "Gamepad" },
    @{ id = "keyboard_reserved"; name = "Bàn phím TKL / 75% (Dự phòng)"; kind = "Keyboard" }
)

$states = @(
    @{ id = "100pct"; label = "100% (Đầy pin)" },
    @{ id = "75pct"; label = "75% (Tốt)" },
    @{ id = "35pct"; label = "35% (Trung bình)" },
    @{ id = "15pct_low"; label = "15% (Cảnh báo yếu)" },
    @{ id = "80pct_charging"; label = "80% ⚡ (Đang sạc)" },
    @{ id = "disconnected"; label = "-- (Chưa kết nối)" }
)

[int]$canvasWidth = 1450
[int]$canvasHeight = 2200

$bmp = New-Object System.Drawing.Bitmap($canvasWidth, $canvasHeight)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAlias
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half

# Nền tổng thể: Dark modern theme
$bgBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(26, 27, 30))
$g.FillRectangle($bgBrush, 0, 0, $canvasWidth, $canvasHeight)

$titleFont = New-Object System.Drawing.Font("Segoe UI", 18, [System.Drawing.FontStyle]::Bold)
$devHeaderFont = New-Object System.Drawing.Font("Segoe UI", 14, [System.Drawing.FontStyle]::Bold)
$themeFont = New-Object System.Drawing.Font("Segoe UI", 11, [System.Drawing.FontStyle]::Bold)
$labelFont = New-Object System.Drawing.Font("Segoe UI", 9, [System.Drawing.FontStyle]::Regular)
$colHeaderFont = New-Object System.Drawing.Font("Segoe UI", 10, [System.Drawing.FontStyle]::Bold)

$whiteBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(240, 240, 240))
$grayBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(160, 160, 160))
$goldBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 215, 0))
$cyanBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(64, 196, 255))
$gridPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(55, 58, 65), 1)

# Tiêu đề bảng
$g.DrawString("BATTERYHUB — BẢNG DUYỆT THIẾT KẾ ICON NGOẠI VI (8X PIXEL ART CONTACT SHEET)", $titleFont, $goldBrush, 40, 25)
$g.DrawString("Độ phóng đại: 8x Nearest-Neighbor | Kiểm duyệt Logo thiết bị (nửa trên) + Số % pin (nửa dưới) trên Taskbar", $labelFont, $grayBrush, 42, 60)

# Cột tiêu đề các trạng thái
[int]$startX = 260
[int]$colWidth = 190
for ($col = 0; $col -lt $states.Count; $col++) {
    $x = $startX + ($col * $colWidth)
    $st = $states[$col]
    $g.DrawString($st.label, $colHeaderFont, $cyanBrush, $x + 10, 95)
}
$g.DrawLine($gridPen, 40, 125, $canvasWidth - 40, 125)

[int]$curY = 140

foreach ($dev in $devices) {
    # Khung card cho mỗi thiết bị
    [int]$cardW = $canvasWidth - 70
    $cardBg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(32, 34, 38))
    $g.FillRectangle($cardBg, 35, $curY, $cardW, 480)
    $g.DrawRectangle($gridPen, 35, $curY, $cardW, 480)

    # Tiêu đề thiết bị
    $g.DrawString($dev.name, $devHeaderFont, $goldBrush, 50, $curY + 15)

    # 1. Hàng Dark Theme (16x16 @ 8x)
    $rowDarkY = $curY + 55
    $g.DrawString("Dark Theme", $themeFont, $whiteBrush, 55, $rowDarkY + 30)
    $g.DrawString("(Taskbar Tối 16x16)", $labelFont, $grayBrush, 55, $rowDarkY + 55)

    for ($col = 0; $col -lt $states.Count; $col++) {
        $x = $startX + ($col * $colWidth)
        $st = $states[$col]
        $file = Join-Path $previewDir "$($dev.id)_16px_dark_$($st.id).bmp"
        if (Test-Path $file) {
            $iconImg = [System.Drawing.Image]::FromFile($file)
            # Khung nền taskbar tối xung quanh icon
            $slotRect = New-Object System.Drawing.Rectangle($x, $rowDarkY, 140, 140)
            $darkSlot = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(18, 18, 20))
            $g.FillRectangle($darkSlot, $slotRect)
            $g.DrawRectangle($gridPen, $slotRect)

            $g.DrawImage($iconImg, $x + 6, $rowDarkY + 6, 128, 128)
            $iconImg.Dispose()
        }
    }

    # 2. Hàng Light Theme (16x16 @ 8x)
    $rowLightY = $curY + 210
    $g.DrawString("Light Theme", $themeFont, $whiteBrush, 55, $rowLightY + 30)
    $g.DrawString("(Taskbar Sáng 16x16)", $labelFont, $grayBrush, 55, $rowLightY + 55)

    for ($col = 0; $col -lt $states.Count; $col++) {
        $x = $startX + ($col * $colWidth)
        $st = $states[$col]
        $file = Join-Path $previewDir "$($dev.id)_16px_light_$($st.id).bmp"
        if (Test-Path $file) {
            $iconImg = [System.Drawing.Image]::FromFile($file)
            # Khung nền taskbar sáng xung quanh icon
            $slotRect = New-Object System.Drawing.Rectangle($x, $rowLightY, 140, 140)
            $lightSlot = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(240, 242, 245))
            $g.FillRectangle($lightSlot, $slotRect)
            $g.DrawRectangle($gridPen, $slotRect)

            $g.DrawImage($iconImg, $x + 6, $rowLightY + 6, 128, 128)
            $iconImg.Dispose()
        }
    }

    # 3. Hàng kích thước lớn (20px, 24px, 32px cho màn hình DPI cao 125%-200%)
    $rowScaleY = $curY + 365
    $g.DrawString("Đa kích thước DPI:", $labelFont, $whiteBrush, 55, $rowScaleY + 20)
    $g.DrawString("(125% - 200% scaling)", $labelFont, $grayBrush, 55, $rowScaleY + 40)

    # Hiển thị 20px, 24px, 32px cho trạng thái 75% pin
    $multiSizes = @(
        @{ sz = 20; label = "20x20 px (125% DPI)" },
        @{ sz = 24; label = "24x24 px (150% DPI)" },
        @{ sz = 32; label = "32x32 px (200% DPI)" }
    )
    $scaleX = $startX
    foreach ($ms in $multiSizes) {
        $file = Join-Path $previewDir "$($dev.id)_$($ms.sz)px_dark_75pct.bmp"
        if (Test-Path $file) {
            $iconImg = [System.Drawing.Image]::FromFile($file)
            $slotRect = New-Object System.Drawing.Rectangle($scaleX, $rowScaleY, 95, 95)
            $darkSlot = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(18, 18, 20))
            $g.FillRectangle($darkSlot, $slotRect)
            $g.DrawRectangle($gridPen, $slotRect)

            $g.DrawImage($iconImg, $scaleX + 5, $rowScaleY + 5, 85, 85)
            $iconImg.Dispose()
        }
        $g.DrawString($ms.label, $labelFont, $grayBrush, $scaleX, $rowScaleY + 100)
        $scaleX += 180
    }

    $curY += 500
}

# Ghi chú chân trang
$g.DrawString("• Tỷ lệ pixel art chuẩn Win32: Logo ở nửa trên, % ở nửa dưới • Tự động đổi màu theme sáng/tối • Tia sét vàng kim khi đang sạc", $labelFont, $grayBrush, 50, $curY + 10)

$g.Dispose()
$bmp.Save($outPng, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

Write-Host ">> Successfully generated $outPng"
Get-Item $outPng | Select-Object Name, Length, LastWriteTime
