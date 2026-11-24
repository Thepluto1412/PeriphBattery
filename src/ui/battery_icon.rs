// Dynamic battery icon generator for system tray
// Creates 16x16 HICON at runtime showing battery fill level + color coding
// Colors: green (≥60%), yellow (20–59%), red (<20%), yellow-gold (charging)

use std::ffi::c_void;
use std::ptr::null_mut;

type HICON = *mut c_void;
type HBITMAP = *mut c_void;
type HDC = *mut c_void;

#[repr(C)]
struct BITMAPINFOHEADER {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct ICONINFO {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: HBITMAP,
    hbm_color: HBITMAP,
}

#[link(name = "user32")]
extern "system" {
    pub fn DestroyIcon(h_icon: HICON) -> i32;
    fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(h_dc: HDC) -> HDC;
    fn DeleteDC(h_dc: HDC) -> i32;
    fn CreateDIBSection(
        h_dc: HDC,
        pbmi: *const BITMAPINFOHEADER,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> HBITMAP;
    fn CreateBitmap(
        n_width: i32,
        n_height: i32,
        n_planes: u32,
        n_bit_count: u32,
        lp_bits: *const c_void,
    ) -> HBITMAP;
    fn DeleteObject(h_gdi_obj: *mut c_void) -> i32;
}

/// BGRA pixel (blue at lowest address, matches Win32 DIB byte order)
#[derive(Clone, Copy)]
struct Px(u8, u8, u8, u8); // B, G, R, A

impl Px {
    fn transparent()  -> Self { Px(0,   0,   0,   0) }
    fn border()       -> Self { Px(230, 230, 230, 255) } // crisp light border visible on dark & light taskbar
    fn bg_empty()     -> Self { Px(40,  40,  40,  255) } // dark background inside empty slot
    fn green()        -> Self { Px(60,  220, 40,  255) } // vivid bright green
    fn yellow()       -> Self { Px(30,  190, 250, 255) } // vivid amber/yellow
    fn red()          -> Self { Px(50,  50,  240, 255) } // vivid red
    fn charging_gold()-> Self { Px(40,  215, 255, 255) } // bright gold/yellow for charging fill
    fn bolt_white()   -> Self { Px(255, 255, 255, 255) } // crisp white for lightning bolt
    fn disconnected() -> Self { Px(90,  90,  90,  255) }
}

/// Horizontal Battery Layout (16×16, top-down):
///
///   col: 0  1  2  3  4  5  6  7  8  9 10 11 12 13 14 15
/// row 3:  B  B  B  B  B  B  B  B  B  B  B  B  B  B  .  .   ← top border
/// row 4:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  .  .   ← inner fill
/// row 5:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  .  .
/// row 6:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  N  N   ← nub
/// row 7:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  N  N   ← nub
/// row 8:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  N  N   ← nub
/// row 9:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  N  N   ← nub
/// row10:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  .  .
/// row11:  B  F  F  F  F  F  F  F  F  F  F  F  F  B  .  .
/// row12:  B  B  B  B  B  B  B  B  B  B  B  B  B  B  .  .   ← bottom border
///
/// Body: cols 0..=13, rows 3..=12 (14 wide × 10 tall)
/// Inner: cols 1..=12, rows 4..=11 (12 wide × 8 tall)
/// Nub: cols 14..=15, rows 6..=9 (2 wide × 4 tall)

const W: i32 = 16;
const H: i32 = 16;

/// Generate a 16×16 HICON representing the battery state.
///
/// * `percentage` – `Some(0..=100)` or `None` (disconnected/unknown)
/// * `is_charging` – show charging bolt overlay and charging tint
pub fn create_battery_icon(percentage: Option<u8>, is_charging: bool) -> HICON {
    let mut grid = [Px::transparent(); (W * H) as usize];

    let set = |grid: &mut [Px; (W * H) as usize], col: i32, row: i32, px: Px| {
        if col >= 0 && col < W && row >= 0 && row < H {
            grid[(row * W + col) as usize] = px;
        }
    };

    // ── 1. Color determination ───────────────────────────────────────────
    let fill_color = if is_charging {
        Px::charging_gold()
    } else {
        match percentage {
            Some(p) if p >= 60 => Px::green(),
            Some(p) if p >= 20 => Px::yellow(),
            Some(_) => Px::red(),
            None => Px::disconnected(),
        }
    };

    // ── 2. Battery body border & inside background ───────────────────────
    for row in 3..=12i32 {
        for col in 0..=13i32 {
            let is_border = row == 3 || row == 12 || col == 0 || col == 13;
            set(&mut grid, col, row, if is_border { Px::border() } else { Px::bg_empty() });
        }
    }

    // ── 3. Terminal nub (cols 14..=15, rows 6..=9) ───────────────────────
    for row in 6..=9i32 {
        for col in 14..=15i32 {
            set(&mut grid, col, row, Px::border());
        }
    }

    // ── 4. Fill level (cols 1..=12, rows 4..=11, left-to-right) ──────────
    if percentage.is_some() || is_charging {
        let pct = percentage.unwrap_or(100);
        let fill_cols = if pct == 0 {
            0i32
        } else {
            ((pct as i32 * 12 + 99) / 100).min(12).max(1)
        };

        for col in 1..=(fill_cols) {
            for row in 4..=11i32 {
                set(&mut grid, col, row, fill_color);
            }
        }
    }

    // ── 5. Charging bolt overlay (⚡) ─────────────────────────────────────
    if is_charging {
        let bolt_pixels: &[(i32, i32)] = &[
            (7, 4),
            (6, 5), (7, 5),
            (5, 6), (6, 6), (7, 6), (8, 6),
            (4, 7), (5, 7), (6, 7), (7, 7),
                    (6, 8), (7, 8),
                    (6, 9),
                    (5, 10),
        ];
        for &(c, r) in bolt_pixels {
            set(&mut grid, c, r, Px::bolt_white());
        }
    }

    // ── Build HICON from pixel data ──────────────────────────────────────
    let bytes: Vec<u8> = grid.iter().flat_map(|p| [p.0, p.1, p.2, p.3]).collect();
    unsafe { pixels_to_hicon(&bytes, W, H) }
}

unsafe fn pixels_to_hicon(pixels: &[u8], w: i32, h: i32) -> HICON {
    let bmi = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: w,
        bi_height: -h, // negative = top-down DIB
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0, // BI_RGB
        bi_size_image: 0,
        bi_x_pels_per_meter: 0,
        bi_y_pels_per_meter: 0,
        bi_clr_used: 0,
        bi_clr_important: 0,
    };

    // Color bitmap (32bpp BGRA)
    let hdc = CreateCompatibleDC(null_mut());
    let mut bits_ptr: *mut c_void = null_mut();
    let hbm_color = CreateDIBSection(hdc, &bmi, 0 /*DIB_RGB_COLORS*/, &mut bits_ptr, null_mut(), 0);

    if !hbm_color.is_null() && !bits_ptr.is_null() {
        let len = (w * h * 4) as usize;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits_ptr as *mut u8, len.min(pixels.len()));
    }

    // Mask bitmap (1bpp, all zeros → all pixels fully visible)
    let mask_row_bytes = ((w + 15) / 16 * 2) as usize;
    let mask_data = vec![0u8; mask_row_bytes * h as usize];
    let hbm_mask = CreateBitmap(w, h, 1, 1, mask_data.as_ptr() as *const c_void);

    let icon_info = ICONINFO { f_icon: 1, x_hotspot: 0, y_hotspot: 0, hbm_mask, hbm_color };
    let hicon = CreateIconIndirect(&icon_info);

    if !hbm_color.is_null() { DeleteObject(hbm_color); }
    if !hbm_mask.is_null()  { DeleteObject(hbm_mask);  }
    if !hdc.is_null()        { DeleteDC(hdc);           }

    hicon
}

// ─────────────────────────────────────────────────────────────────────────────
// Icon hiển thị SỐ % — mỗi thiết bị một icon tray riêng
// Nền tối bo góc + chữ số màu theo mức pin + 3 ô nhỏ ở đáy cho biết thiết bị nào:
//   1 ô sáng = chuột, 2 ô sáng = tai nghe, 3 ô sáng = tay cầm
// ─────────────────────────────────────────────────────────────────────────────

/// Font 3x5: mỗi hàng là 3 bit (bit cao nhất = cột trái)
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7], // 0
    [2, 6, 2, 2, 7], // 1
    [7, 1, 7, 4, 7], // 2
    [7, 1, 7, 1, 7], // 3
    [5, 5, 7, 1, 1], // 4
    [7, 4, 7, 1, 7], // 5
    [7, 4, 7, 5, 7], // 6
    [7, 1, 1, 1, 1], // 7
    [7, 5, 7, 5, 7], // 8
    [7, 5, 7, 1, 7], // 9
];

fn put_px(grid: &mut [Px; (W * H) as usize], col: i32, row: i32, px: Px) {
    if col >= 0 && col < W && row >= 0 && row < H {
        grid[(row * W + col) as usize] = px;
    }
}

fn draw_digit(
    grid: &mut [Px; (W * H) as usize],
    digit: usize,
    x0: i32,
    y0: i32,
    sx: i32,
    sy: i32,
    color: Px,
) {
    for r in 0..5i32 {
        for c in 0..3i32 {
            if DIGITS[digit][r as usize] & (4u8 >> c) != 0 {
                for dy in 0..sy {
                    for dx in 0..sx {
                        put_px(grid, x0 + c * sx + dx, y0 + r * sy + dy, color);
                    }
                }
            }
        }
    }
}

/// Tạo icon 16×16 hiển thị số phần trăm pin.
///
/// * `device_index` – 0 = chuột, 1 = tai nghe, 2 = tay cầm (quyết định số ô sáng ở đáy icon)
/// * `percentage` – `Some(0..=100)` hoặc `None` (không kết nối / chưa đọc được → hiện "--")
/// * `is_charging` – đang sạc → chữ số màu vàng kim
pub fn create_percent_icon(device_index: usize, percentage: Option<u8>, is_charging: bool) -> HICON {
    let mut grid = [Px::transparent(); (W * H) as usize];

    // Nền tối bo góc (đọc được trên cả taskbar sáng lẫn tối)
    for row in 0..H {
        for col in 0..W {
            put_px(&mut grid, col, row, Px::bg_empty());
        }
    }
    for &(c, r) in &[(0i32, 0i32), (15, 0), (0, 15), (15, 15)] {
        put_px(&mut grid, c, r, Px::transparent());
    }

    let color = if is_charging {
        Px::charging_gold()
    } else {
        match percentage {
            Some(p) if p >= 60 => Px::green(),
            Some(p) if p >= 20 => Px::yellow(),
            Some(_) => Px::red(),
            None => Px::disconnected(),
        }
    };

    match percentage {
        Some(p) => {
            let p = p.min(100);
            if p >= 100 {
                // "100": 3 chữ số hẹp (rộng 1px/nét, cao 2px/nét)
                draw_digit(&mut grid, 1, 2, 1, 1, 2, color);
                draw_digit(&mut grid, 0, 6, 1, 1, 2, color);
                draw_digit(&mut grid, 0, 10, 1, 1, 2, color);
            } else if p >= 10 {
                draw_digit(&mut grid, (p / 10) as usize, 2, 1, 2, 2, color);
                draw_digit(&mut grid, (p % 10) as usize, 9, 1, 2, 2, color);
            } else {
                draw_digit(&mut grid, p as usize, 5, 1, 2, 2, color);
            }
        }
        None => {
            // "--"
            for row in 5..=6i32 {
                for col in 3..=6i32 {
                    put_px(&mut grid, col, row, color);
                }
                for col in 9..=12i32 {
                    put_px(&mut grid, col, row, color);
                }
            }
        }
    }

    // 4 ô định danh thiết bị ở đáy icon (1: Chuột, 2: Tai nghe, 3: Tay cầm, 4: Bàn phím)
    let lit = device_index.min(3) + 1;
    for slot in 0..4usize {
        let slot_color = if slot < lit { Px::border() } else { Px(75, 75, 75, 255) };
        let x0 = 1 + (slot as i32) * 4;
        for row in 13..=14i32 {
            for col in x0..(x0 + 2) {
                put_px(&mut grid, col, row, slot_color);
            }
        }
    }

    let bytes: Vec<u8> = grid.iter().flat_map(|p| [p.0, p.1, p.2, p.3]).collect();
    unsafe { pixels_to_hicon(&bytes, W, H) }
}
