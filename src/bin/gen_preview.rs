// gen_preview.rs — Xuất file BMP phóng to 8x cho các icon vào thư mục preview/
// Giúp người dùng kiểm tra bằng mắt logo và số % ở các kích thước và theme

use std::fs;
use std::path::Path;
use battery_hub::ui::device_icon::{render_device_icon_pixels, DeviceKind, Px};

fn write_bmp(path: &Path, pixels: &[Px], width: i32, height: i32, scale: i32) -> std::io::Result<()> {
    let out_w = width * scale;
    let out_h = height * scale;
    let row_bytes = ((out_w * 3 + 3) / 4) * 4; // 24bpp BMP row aligned to 4 bytes
    let image_size = (row_bytes * out_h) as u32;
    let file_size = 54 + image_size;

    let mut buf = Vec::with_capacity(file_size as usize);

    // BITMAPFILEHEADER (14 bytes)
    buf.extend_from_slice(b"BM");
    buf.extend_from_slice(&file_size.to_le_bytes());
    buf.extend_from_slice(&[0, 0, 0, 0]); // reserved
    buf.extend_from_slice(&54u32.to_le_bytes()); // offset to pixel data

    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&out_w.to_le_bytes());
    buf.extend_from_slice(&out_h.to_le_bytes()); // positive = bottom-up
    buf.extend_from_slice(&1u16.to_le_bytes());  // planes
    buf.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel (24bpp BGR)
    buf.extend_from_slice(&0u32.to_le_bytes());  // compression BI_RGB
    buf.extend_from_slice(&image_size.to_le_bytes());
    buf.extend_from_slice(&2835u32.to_le_bytes()); // ~72 DPI
    buf.extend_from_slice(&2835u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    // Nền kiểm cờ (checkerboard) cho các pixel trong suốt để dễ nhìn
    let checker_dark = (35u8, 35u8, 35u8);
    let checker_light = (45u8, 45u8, 45u8);

    // Bottom-up rows
    for out_y in (0..out_h).rev() {
        let src_y = out_y / scale;
        let mut row_written = 0;
        for out_x in 0..out_w {
            let src_x = out_x / scale;
            let px = pixels[(src_y * width + src_x) as usize];

            let (b, g, r) = if px.3 == 0 {
                // Trong suốt: hiển thị pattern nền
                let tile = ((out_x / 8) + (out_y / 8)) % 2 == 0;
                if tile { checker_dark } else { checker_light }
            } else {
                (px.0, px.1, px.2)
            };

            buf.push(b);
            buf.push(g);
            buf.push(r);
            row_written += 3;
        }
        // Pad row to 4-byte boundary
        while row_written % 4 != 0 {
            buf.push(0);
            row_written += 1;
        }
    }

    fs::write(path, buf)
}

fn main() {
    let preview_dir = Path::new("preview");
    let _ = fs::create_dir_all(preview_dir);

    let devices = [
        (DeviceKind::Mouse, "mouse_atk_x1"),
        (DeviceKind::Headset, "headset_l30_pro"),
        (DeviceKind::Gamepad, "gamepad_ds4"),
        (DeviceKind::Keyboard, "keyboard_reserved"),
    ];

    let sizes = [16, 20, 24, 32];
    let states: &[(Option<u8>, bool, &str)] = &[
        (Some(100), false, "100pct"),
        (Some(75), false, "75pct"),
        (Some(35), false, "35pct"),
        (Some(15), false, "15pct_low"),
        (Some(80), true, "80pct_charging"),
        (None, false, "disconnected"),
    ];

    let themes = [(true, "dark"), (false, "light")];

    println!("Bắt đầu tạo ảnh preview phóng to 8x vào thư mục preview/...");

    let mut count = 0;
    for (dev_kind, dev_name) in &devices {
        for &sz in &sizes {
            for (dark, theme_name) in &themes {
                for (pct, charging, state_name) in states {
                    let pixels = render_device_icon_pixels(*dev_kind, *pct, *charging, false, sz, *dark);
                    let filename = format!("{}_{}px_{}_{}.bmp", dev_name, sz, theme_name, state_name);
                    let path = preview_dir.join(filename);
                    if let Err(e) = write_bmp(&path, &pixels, sz, sz, 8) {
                        eprintln!("Lỗi ghi {}: {}", path.display(), e);
                    } else {
                        count += 1;
                    }
                }
            }
        }
    }

    println!("Đã tạo thành công {} ảnh preview (phóng to 8x) trong thư mục preview/!", count);
}
