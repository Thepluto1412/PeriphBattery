// device_icon.rs — Tạo icon khay hệ thống hiển thị Logo thiết bị (nửa trên) + Số % pin (nửa dưới)
// Hỗ trợ 4 loại thiết bị: Chuột (ATK X1), Tai nghe over-ear (L30 Pro), Tay cầm (DS4), Bàn phím (dự phòng)
// Thích ứng theme Windows (Sáng / Tối) theo registry SystemUsesLightTheme

use std::ffi::c_void;
use std::ptr::null_mut;

pub type HICON = *mut c_void;
type HBITMAP = *mut c_void;
type HDC = *mut c_void;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Mouse,
    Headset,
    Gamepad,
    Keyboard,
}

impl DeviceKind {
    /// Thứ tự ưu tiên hiển thị: 0. Chuột -> 1. Tai nghe -> 2. Bàn phím -> 3. Tay cầm
    pub fn sort_order(&self) -> usize {
        match self {
            DeviceKind::Mouse => 0,
            DeviceKind::Headset => 1,
            DeviceKind::Keyboard => 2,
            DeviceKind::Gamepad => 3,
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        let upper = s.to_uppercase();
        if upper.contains("MOUSE") || upper.contains("CHUỘT") {
            DeviceKind::Mouse
        } else if upper.contains("HEADSET") || upper.contains("TAI NGHE") || upper.contains("AUDIO") || upper.contains("NOVA") {
            DeviceKind::Headset
        } else if upper.contains("KEYBOARD") || upper.contains("BÀN PHÍM") || upper.contains("PHÍM") {
            DeviceKind::Keyboard
        } else {
            DeviceKind::Gamepad
        }
    }
}

impl std::fmt::Display for DeviceKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeviceKind::Mouse => write!(f, "Chuột (Mouse)"),
            DeviceKind::Headset => write!(f, "Tai nghe (Headset)"),
            DeviceKind::Gamepad => write!(f, "Tay cầm (Gamepad)"),
            DeviceKind::Keyboard => write!(f, "Bàn phím (Keyboard)"),
        }
    }
}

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

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(hkey: *mut c_void, sub: *const u16, opts: u32, access: u32, result: *mut *mut c_void) -> i32;
    fn RegQueryValueExW(hkey: *mut c_void, name: *const u16, reserved: *mut u32, typ: *mut u32, data: *mut u8, sz: *mut u32) -> i32;
    fn RegCloseKey(hkey: *mut c_void) -> i32;
}

const HKEY_CURRENT_USER: *mut c_void = 0x80000001usize as *mut c_void;
const KEY_READ: u32 = 0x20019;

/// Kiểm tra theme hệ thống: Dark theme (0) hay Light theme (1)
pub fn is_dark_theme() -> bool {
    let sub = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
        .encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let val_name = "SystemUsesLightTheme"
        .encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();

    unsafe {
        let mut h_key: *mut c_void = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut h_key) == 0 {
            let mut data = 0u32;
            let mut sz = 4u32;
            let mut typ = 0u32;
            let rc = RegQueryValueExW(h_key, val_name.as_ptr(), null_mut(), &mut typ, &mut data as *mut u32 as *mut u8, &mut sz);
            RegCloseKey(h_key);
            if rc == 0 {
                return data == 0; // 0 = Dark, 1 = Light
            }
        }
    }
    true // Mặc định là Dark nếu không đọc được
}

/// Pixel BGRA
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Px(pub u8, pub u8, pub u8, pub u8); // B, G, R, A

impl Px {
    pub fn transparent() -> Self { Px(0, 0, 0, 0) }
    pub fn rgb(r: u8, g: u8, b: u8) -> Self { Px(b, g, r, 255) }
    pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self { Px(b, g, r, a) }

    pub fn logo_color(dark_theme: bool, connected: bool) -> Self {
        if !connected {
            Px::rgb(110, 110, 110) // Xám mờ khi chưa kết nối
        } else if dark_theme {
            Px::rgb(240, 240, 240) // Trắng ngà trên taskbar tối
        } else {
            Px::rgb(25, 25, 25)    // Gần đen trên taskbar sáng
        }
    }

    pub fn percent_color(pct: Option<u8>, is_charging: bool, is_stale: bool, _dark_theme: bool) -> Self {
        if is_stale {
            Px::rgb(140, 140, 140)   // Xám mờ cho dữ liệu pin cũ khi thiết bị tạm không phản hồi
        } else if is_charging {
            Px::rgb(255, 215, 0)     // Vàng kim khi đang sạc
        } else {
            match pct {
                Some(p) if p >= 60 => Px::rgb(46, 204, 113), // Xanh lá tươi
                Some(p) if p >= 20 => Px::rgb(245, 166, 35), // Vàng cam tươi
                Some(_)            => Px::rgb(255, 71, 87),   // Đỏ tươi cảnh báo
                None               => Px::rgb(120, 120, 120), // Xám khi không có dữ liệu
            }
        }
    }
}

// ─── Font số 3x5 và chữ số hẹp ───────────────────────────────────────────────

/// Font 3x5 chuẩn (mỗi hàng 3 bit)
const DIGITS_3X5: [[u8; 5]; 10] = [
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

/// Chữ số '1' hẹp (1x5)
const DIGIT_ONE_NARROW: [u8; 5] = [1, 1, 1, 1, 1];

fn put_pixel(grid: &mut [Px], w: i32, h: i32, x: i32, y: i32, color: Px) {
    if x >= 0 && x < w && y >= 0 && y < h {
        grid[(y * w + x) as usize] = color;
    }
}

// ─── Thiết kế Pixel Art cho Logo (16x16) ─────────────────────────────────────
// Vùng logo: x từ 1..14, y từ 0..7 (nửa trên ~50-55%)

fn draw_mouse_logo_16(grid: &mut [Px], w: i32, h: i32, col: Px) {
    // Chuột ATK X1: nhìn từ trên xuống, thân chuột thon hai bên, chia nút trái/phải rõ ràng kèm con lăn ở giữa
    // 1. Viền ngoài thân chuột (ergonomic outline)
    let outline = [
        // Chóp nút trái và nút phải (đỉnh tách đôi)
        (4, 0), (5, 0), (6, 0),
        (9, 0), (10, 0), (11, 0),
        // Mép ngoài nút bấm
        (3, 1), (12, 1),
        (3, 2), (12, 2),
        // Eo chuột thon vào trong
        (4, 3), (11, 3),
        // Hông lưng chuột nở rộng đỡ lòng bàn tay
        (3, 4), (12, 4),
        (3, 5), (12, 5),
        // Bo tròn đáy chuột
        (4, 6), (5, 6), (6, 6), (7, 6), (8, 6), (9, 6), (10, 6), (11, 6),
    ];
    for &(x, y) in &outline {
        put_pixel(grid, w, h, x, y, col);
    }

    // 2. Rãnh chia 2 phím bấm trái / phải (khe hở x=7..8, y=0..3)
    // Con lăn ở giữa (Scroll Wheel nổi bật tại x=7..8, y=1..2)
    put_pixel(grid, w, h, 7, 1, col);
    put_pixel(grid, w, h, 8, 1, col);
    put_pixel(grid, w, h, 7, 2, col);
    put_pixel(grid, w, h, 8, 2, col);

    // Đường chỉ rãnh phân tách nút chuột và lưng chuột
    put_pixel(grid, w, h, 5, 3, col);
    put_pixel(grid, w, h, 6, 3, col);
    put_pixel(grid, w, h, 9, 3, col);
    put_pixel(grid, w, h, 10, 3, col);
}

fn draw_headset_logo_16(grid: &mut [Px], w: i32, h: i32, col: Px) {
    // Tai nghe over-ear L30 Pro: vòng đệm đầu (headband) vòng cung cong rõ rệt + 2 củ tai over-ear hình bầu dục
    // 1. Vòng đệm cung đầu (Headband arch)
    let headband = [
        (6, 0), (7, 0), (8, 0), (9, 0),
        (4, 1), (5, 1), (10, 1), (11, 1),
        (3, 2), (12, 2),
    ];
    for &(x, y) in &headband {
        put_pixel(grid, w, h, x, y, col);
    }

    // 2. Củ tai Over-Ear bên trái (khung dày, đệm ôm tai): x=1..4, y=3..7
    for y in 3..=7 {
        put_pixel(grid, w, h, 1, y, col);
        put_pixel(grid, w, h, 4, y, col);
    }
    put_pixel(grid, w, h, 2, 3, col);
    put_pixel(grid, w, h, 3, 3, col);
    put_pixel(grid, w, h, 2, 7, col);
    put_pixel(grid, w, h, 3, 7, col);

    // 3. Củ tai Over-Ear bên phải (khung dày, đệm ôm tai): x=11..14, y=3..7
    for y in 3..=7 {
        put_pixel(grid, w, h, 11, y, col);
        put_pixel(grid, w, h, 14, y, col);
    }
    put_pixel(grid, w, h, 12, 3, col);
    put_pixel(grid, w, h, 13, 3, col);
    put_pixel(grid, w, h, 12, 7, col);
    put_pixel(grid, w, h, 13, 7, col);
}

fn draw_gamepad_logo_16(grid: &mut [Px], w: i32, h: i32, col: Px) {
    // Tay cầm DualShock 4: thân dẹt ngang, touchpad ở giữa, 2 báng cầm dài (grips) chúc chéo xuống 2 bên,
    // d-pad bên trái và cụm nút bên phải
    // 1. Đỉnh thân + Touchpad / Lightbar
    let top_body = [
        (6, 1), (7, 1), (8, 1), (9, 1),
        (4, 2), (5, 2), (10, 2), (11, 2),
    ];
    for &(x, y) in &top_body {
        put_pixel(grid, w, h, x, y, col);
    }

    // 2. Viền Touchpad trung tâm
    put_pixel(grid, w, h, 6, 2, col);
    put_pixel(grid, w, h, 9, 2, col);
    put_pixel(grid, w, h, 6, 3, col);
    put_pixel(grid, w, h, 9, 3, col);
    put_pixel(grid, w, h, 7, 3, col);
    put_pixel(grid, w, h, 8, 3, col);

    // 3. Hai báng cầm (Grips) chúc chéo xuống 2 bên
    // Báng trái
    let left_grip = [
        (2, 3), (3, 3),
        (1, 4), (2, 4),
        (1, 5), (2, 5),
        (1, 6), (2, 6),
    ];
    for &(x, y) in &left_grip {
        put_pixel(grid, w, h, x, y, col);
    }

    // Báng phải
    let right_grip = [
        (12, 3), (13, 3),
        (13, 4), (14, 4),
        (13, 5), (14, 5),
        (13, 6), (14, 6),
    ];
    for &(x, y) in &right_grip {
        put_pixel(grid, w, h, x, y, col);
    }

    // 4. D-Pad bên trái (dấu cộng nhỏ tại x=4, y=3)
    put_pixel(grid, w, h, 4, 3, col);
    put_pixel(grid, w, h, 3, 4, col);
    put_pixel(grid, w, h, 5, 4, col);

    // 5. Cụm nút bấm bên phải (4 nút tại x=11, y=3)
    put_pixel(grid, w, h, 11, 3, col);
    put_pixel(grid, w, h, 10, 4, col);
    put_pixel(grid, w, h, 12, 4, col);
}

fn draw_keyboard_logo_16(grid: &mut [Px], w: i32, h: i32, col: Px) {
    // Bàn phím: layout TKL/75% có các hàng phím ngang
    // 1. Viền khung chữ nhật
    for x in 1..=14 {
        put_pixel(grid, w, h, x, 1, col);
        put_pixel(grid, w, h, x, 6, col);
    }
    for y in 2..=5 {
        put_pixel(grid, w, h, 1, y, col);
        put_pixel(grid, w, h, 14, y, col);
    }

    // 2. Hàng phím chức năng F-row (y=3)
    put_pixel(grid, w, h, 3, 3, col);
    put_pixel(grid, w, h, 5, 3, col);
    put_pixel(grid, w, h, 7, 3, col);
    put_pixel(grid, w, h, 9, 3, col);
    put_pixel(grid, w, h, 11, 3, col);

    // 3. Hàng phím dưới & Spacebar (y=5)
    put_pixel(grid, w, h, 3, 5, col);
    put_pixel(grid, w, h, 12, 5, col);
    // Phím cách dài ở giữa
    for x in 5..=10 {
        put_pixel(grid, w, h, x, 5, col);
    }
}

// ─── Tia sét nhỏ khi sạc (Lightning bolt overlay) ───────────────────────────

fn draw_charge_bolt_16(grid: &mut [Px], w: i32, h: i32) {
    let bolt_col = Px::rgb(255, 230, 0); // Vàng tươi
    let bolt = [
        (13, 0),
        (12, 1), (13, 1),
        (11, 2), (12, 2), (13, 2), (14, 2),
        (12, 3), (13, 3),
        (12, 4),
    ];
    for &(x, y) in &bolt {
        put_pixel(grid, w, h, x, y, bolt_col);
    }
}

/// Vẽ tia sét vàng lớn ở chính giữa nửa dưới khi thiết bị cắm cáp USB trực tiếp (không dùng pin)
fn draw_bottom_charge_bolt_16(grid: &mut [Px], w: i32, h: i32) {
    let bolt_col = Px::rgb(255, 230, 0); // Vàng tia sét rực rỡ
    let bolt = [
        (8, 9),
        (7, 10), (8, 10),
        (6, 11), (7, 11), (8, 11), (9, 11), (10, 11),
        (9, 12), (10, 12),
        (8, 13), (9, 13),
        (8, 14),
        (7, 15),
    ];
    for &(x, y) in &bolt {
        put_pixel(grid, w, h, x, y, bolt_col);
    }
}

// ─── Vẽ số % hoặc "--" (nửa dưới) ──────────────────────────────────────────

fn draw_digit_3x5(grid: &mut [Px], w: i32, h: i32, x0: i32, y0: i32, d: usize, col: Px) {
    if d > 9 { return; }
    for r in 0..5i32 {
        for c in 0..3i32 {
            if (DIGITS_3X5[d][r as usize] & (4u8 >> c)) != 0 {
                put_pixel(grid, w, h, x0 + c, y0 + r, col);
            }
        }
    }
}

fn draw_percent_number_16(grid: &mut [Px], w: i32, h: i32, pct: Option<u8>, col: Px) {
    let y0 = 10; // Hàng bắt đầu của số (từ y=10..14)
    match pct {
        Some(100) => {
            // "100" dùng font hẹp: '1' (1px) + space 1px + '0' (3px) + space 1px + '0' (3px) = 9px rộng
            // Căn giữa tại x = (16 - 9) / 2 = 3 hoặc 4
            let x0 = 3;
            // Số 1 (1px rộng)
            for r in 0..5i32 {
                if DIGIT_ONE_NARROW[r as usize] != 0 {
                    put_pixel(grid, w, h, x0, y0 + r, col);
                }
            }
            // Số 0 đầu
            draw_digit_3x5(grid, w, h, x0 + 2, y0, 0, col);
            // Số 0 thứ hai
            draw_digit_3x5(grid, w, h, x0 + 6, y0, 0, col);
        }
        Some(p) if p >= 10 => {
            // 2 chữ số (mỗi chữ số 3px + 1px khoảng cách = 7px rộng)
            // Căn giữa: x0 = (16 - 7) / 2 = 4 hoặc 5
            let d1 = (p / 10) as usize;
            let d2 = (p % 10) as usize;
            let x0 = 4;
            draw_digit_3x5(grid, w, h, x0, y0, d1, col);
            draw_digit_3x5(grid, w, h, x0 + 5, y0, d2, col);
        }
        Some(p) => {
            // 1 chữ số: căn giữa tại x = (16 - 3) / 2 = 6 hoặc 7
            let d = p as usize;
            draw_digit_3x5(grid, w, h, 6, y0, d, col);
        }
        None => {
            // "--" (2 dấu gạch ngang 3px rộng ở giữa)
            let dash_y = y0 + 2;
            for x in 4..=6 {
                put_pixel(grid, w, h, x, dash_y, col);
            }
            for x in 9..=11 {
                put_pixel(grid, w, h, x, dash_y, col);
            }
        }
    }
}

// ─── Tạo bộ đệm 16x16 pixel chuẩn ──────────────────────────────────────────

pub fn render_device_icon_pixels_16(
    kind: DeviceKind,
    pct: Option<u8>,
    is_charging: bool,
    is_stale: bool,
    dark_theme: bool,
) -> [Px; 256] {
    let mut grid = [Px::transparent(); 256];
    let w = 16;
    let h = 16;

    let is_conn = pct.is_some() || is_charging;
    let logo_col = Px::logo_color(dark_theme, is_conn);
    let pct_col = Px::percent_color(pct, is_charging, is_stale, dark_theme);

    // 1. Vẽ logo thiết bị
    match kind {
        DeviceKind::Mouse    => draw_mouse_logo_16(&mut grid, w, h, logo_col),
        DeviceKind::Headset  => draw_headset_logo_16(&mut grid, w, h, logo_col),
        DeviceKind::Gamepad  => draw_gamepad_logo_16(&mut grid, w, h, logo_col),
        DeviceKind::Keyboard => draw_keyboard_logo_16(&mut grid, w, h, logo_col),
    }

    // 2. Tia sét sạc ở góc trên phải nếu đang sạc (và có mức pin cụ thể)
    if is_charging && pct.is_some() {
        draw_charge_bolt_16(&mut grid, w, h);
    }

    // 3. Nửa dưới: Nếu thiết bị không dùng pin mà cắm cáp USB trực tiếp (pct.is_none() && is_charging)
    // thì vẽ tia sét vàng lớn ở chính giữa nửa dưới!
    if pct.is_none() && is_charging {
        draw_bottom_charge_bolt_16(&mut grid, w, h);
    } else {
        draw_percent_number_16(&mut grid, w, h, pct, pct_col);
    }

    grid
}

// ─── Scale pixel-art cho các kích thước lớn hơn (20, 24, 32) ────────────────

pub fn render_device_icon_pixels(
    kind: DeviceKind,
    pct: Option<u8>,
    is_charging: bool,
    is_stale: bool,
    size: i32,
    dark_theme: bool,
) -> Vec<Px> {
    let base_16 = render_device_icon_pixels_16(kind, pct, is_charging, is_stale, dark_theme);
    if size == 16 {
        return base_16.to_vec();
    }

    let mut out = vec![Px::transparent(); (size * size) as usize];
    // Nearest-neighbor / Box sampling để giữ cạnh pixel art sắc nét tuyệt đối (không bị mờ ClearType)
    for y in 0..size {
        let src_y = (y * 16) / size;
        for x in 0..size {
            let src_x = (x * 16) / size;
            out[(y * size + x) as usize] = base_16[(src_y * 16 + src_x) as usize];
        }
    }
    out
}

// ─── Convert pixel sang Win32 HICON ──────────────────────────────────────────

unsafe fn pixels_to_hicon(pixels: &[Px], size: i32) -> HICON {
    let bmi = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: size,
        bi_height: -size, // top-down DIB
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        bi_size_image: 0,
        bi_x_pels_per_meter: 0,
        bi_y_pels_per_meter: 0,
        bi_clr_used: 0,
        bi_clr_important: 0,
    };

    let hdc = CreateCompatibleDC(null_mut());
    let mut bits_ptr: *mut c_void = null_mut();
    let hbm_color = CreateDIBSection(hdc, &bmi, 0, &mut bits_ptr, null_mut(), 0);

    if !hbm_color.is_null() && !bits_ptr.is_null() {
        let raw_bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.0, p.1, p.2, p.3]).collect();
        std::ptr::copy_nonoverlapping(raw_bytes.as_ptr(), bits_ptr as *mut u8, raw_bytes.len());
    }

    let mask_row_bytes = ((size + 15) / 16 * 2) as usize;
    let mask_data = vec![0u8; mask_row_bytes * size as usize];
    let hbm_mask = CreateBitmap(size, size, 1, 1, mask_data.as_ptr() as *const c_void);

    let icon_info = ICONINFO {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };
    let hicon = CreateIconIndirect(&icon_info);

    if !hbm_color.is_null() { DeleteObject(hbm_color); }
    if !hbm_mask.is_null()  { DeleteObject(hbm_mask);  }
    if !hdc.is_null()        { DeleteDC(hdc);           }

    hicon
}

/// Tạo HICON hoàn chỉnh hiển thị Logo + %
pub fn create_device_icon(
    kind: DeviceKind,
    pct: Option<u8>,
    is_charging: bool,
    is_stale: bool,
    size: i32,
    dark_theme: bool,
) -> HICON {
    let pxs = render_device_icon_pixels(kind, pct, is_charging, is_stale, size, dark_theme);
    unsafe { pixels_to_hicon(&pxs, size) }
}
