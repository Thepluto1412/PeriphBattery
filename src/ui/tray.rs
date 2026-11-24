// tray.rs — Tray icon manager cho BatteryHub
// Phase 1: NIF_GUID + 3 icon riêng biệt + menu ghim + registry promotion (tùy chọn)
// Phase 3: NOTIFYICON_VERSION_4 + tooltip phong phú + popup window

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::AppConfig;
use crate::protocols::{format_summary, scan_peripherals, ScannedDevice};
use crate::types::ConnectionType;
use crate::ui::device_icon::{create_device_icon, DeviceKind, is_dark_theme, DestroyIcon};
use crate::ui::icon_util::get_app_icon;
use crate::ui::settings::open_settings_window;

type HWND    = *mut c_void;
type HINSTANCE = *mut c_void;
type HMENU   = *mut c_void;
type HICON   = *mut c_void;
type LRESULT = isize;
type WPARAM  = usize;
type LPARAM  = isize;

// Window messages
const WM_USER:          u32 = 0x0400;
const WM_TRAYICON:      u32 = WM_USER + 100;
const WM_SCAN_DONE:     u32 = WM_USER + 101; // lparam = *mut Vec<ScannedDevice>
const WM_DESTROY:       u32 = 0x0002;
const WM_COMMAND:       u32 = 0x0111;
const WM_TIMER:         u32 = 0x0113;
const WM_NULL:          u32 = 0x0000;
const WM_DEVICECHANGE:  u32 = 0x0219;
const WM_SETTINGCHANGE: u32 = 0x001A; // dark/light theme thay đổi
const WM_LBUTTONUP:     u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP:     u32 = 0x0205;
const WM_CONTEXTMENU:   u32 = 0x007B;

// NIN_POPUPOPEN / NIN_POPUPCLOSE (NOTIFYICON_VERSION_4)
const NIN_POPUPOPEN:  u32 = 0x0406;
const NIN_POPUPCLOSE: u32 = 0x0407;

// Shell_NotifyIconW commands
const NIM_ADD:        u32 = 0x00000000;
const NIM_MODIFY:     u32 = 0x00000001;
const NIM_DELETE:     u32 = 0x00000002;
const NIM_SETVERSION: u32 = 0x00000004;

// NIF flags
const NIF_MESSAGE:  u32 = 0x00000001;
const NIF_ICON:     u32 = 0x00000002;
const NIF_TIP:      u32 = 0x00000004;
const NIF_INFO:     u32 = 0x00000010;
const NIF_GUID:     u32 = 0x00000020;
const NIF_SHOWTIP:  u32 = 0x00000080;

// NOTIFYICON_VERSION_4 → Windows Vista+ richer events
const NOTIFYICON_VERSION_4: u32 = 4;

// NIIF flags
const NIIF_INFO:    u32 = 0x00000001;
const NIIF_WARNING: u32 = 0x00000002;

// Menu flags
const MF_STRING:    u32 = 0x00000000;
const MF_GRAYED:    u32 = 0x00000001;
const MF_DISABLED:  u32 = 0x00000002;
const MF_CHECKED:   u32 = 0x00000008;
const MF_UNCHECKED: u32 = 0x00000000;
const MF_SEPARATOR: u32 = 0x00000800;

// TrackPopupMenu flags
const TPM_BOTTOMALIGN: u32 = 0x0020;
const TPM_LEFTALIGN:   u32 = 0x0000;
const TPM_RIGHTBUTTON: u32 = 0x0002;

// SetWindowLongPtr index
const GWLP_USERDATA: i32 = -21;

// Timer IDs
const TIMER_POLL_ID:     usize = 9001;
const TIMER_DEBOUNCE_ID: usize = 9002;
const DEBOUNCE_MS:       u32   = 1500;

// Menu command IDs
const ID_MENU_SETTINGS:  usize = 2001;
const ID_MENU_REFRESH:   usize = 2002;
const ID_MENU_AUTOSTART: usize = 2003;
const ID_MENU_EXIT:      usize = 2004;
const ID_MENU_PIN:       usize = 2005; // Ghim icon lên taskbar

// Scan state atomics
static SCANNING:        AtomicBool = AtomicBool::new(false);
static RESCAN_PENDING:  AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

// GUIDs cố định — mỗi thiết bị một GUID → Windows nhớ trạng thái show/hide
// {B1A2C3D4-0001-0001-0001-000000000001} — ATK X1 Mouse
// {B1A2C3D4-0002-0002-0002-000000000002} — L30 Pro Headset
// {B1A2C3D4-0003-0003-0003-000000000003} — DualShock 4
const GUID_ATK_X1: [u8; 16] = [
    0xD4, 0xC3, 0xA2, 0xB1,  // Data1 (little-endian)
    0x01, 0x00,               // Data2
    0x01, 0x00,               // Data3
    0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
];
const GUID_L30_PRO: [u8; 16] = [
    0xD4, 0xC3, 0xA2, 0xB1,
    0x02, 0x00,
    0x02, 0x00,
    0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02,
];
const GUID_DS4: [u8; 16] = [
    0xD4, 0xC3, 0xA2, 0xB1,
    0x03, 0x00,
    0x03, 0x00,
    0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
];
const GUID_KEYBOARD: [u8; 16] = [
    0xD4, 0xC3, 0xA2, 0xB1,
    0x04, 0x00,
    0x04, 0x00,
    0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04,
];

// ─── Win32 structs ───────────────────────────────────────────────────────────

#[repr(C)]
struct WNDCLASSEXW {
    cb_size:         u32,
    style:           u32,
    lpfn_wnd_proc:   unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cb_cls_extra:    i32,
    cb_wnd_extra:    i32,
    h_instance:      HINSTANCE,
    h_icon:          *mut c_void,
    h_cursor:        *mut c_void,
    h_br_background: *mut c_void,
    lpsz_menu_name:  *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm:       *mut c_void,
}

#[repr(C)]
struct MSG {
    hwnd:    HWND,
    message: u32,
    wparam:  WPARAM,
    lparam:  LPARAM,
    time:    u32,
    pt_x:    i32,
    pt_y:    i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct POINT { x: i32, y: i32 }

#[repr(C)]
#[derive(Clone, Copy)]
struct RECT { left: i32, top: i32, right: i32, bottom: i32 }

/// NOTIFYICONDATAW — 976 bytes (Windows Vista+, cbSize = this)
/// Phải dùng struct đúng kích thước để NIF_GUID và NIM_SETVERSION hoạt động.
#[repr(C)]
struct NOTIFYICONDATAW {
    pub cb_size:              u32,
    pub hwnd:                 HWND,
    pub u_id:                 u32,
    pub u_flags:              u32,
    pub u_callback_message:   u32,
    pub h_icon:               HICON,
    pub sz_tip:               [u16; 128],
    pub dw_state:             u32,
    pub dw_state_mask:        u32,
    pub sz_info:              [u16; 256],
    pub u_timeout_or_version: u32,
    pub sz_info_title:        [u16; 64],
    pub dw_info_flags:        u32,
    pub guid_item:            [u8; 16],
    pub h_balloon_icon:       HICON,
}

/// Thông tin popup window (layered window khi hover icon)
struct PopupWnd {
    hwnd: HWND,
    #[allow(dead_code)]
    device_idx: usize,
}

/// Mỗi thiết bị có một TrayEntry riêng với GUID cố định
struct TrayEntry {
    nid:          NOTIFYICONDATAW,
    icon:         HICON,
    added:        bool,
    use_guid:     bool,
    last_pct:     Option<u8>,
    last_charging:bool,
    last_stale:   bool,
    last_dark:    bool,
    last_tip:     String,
    warn_level:   u8, // 0=chưa, 1=≤20%, 2=≤10%
    kind:         DeviceKind,
    #[allow(dead_code)]
    guid:         [u8; 16],
}

struct TrayAppState {
    hwnd:         HWND,
    entries:      Vec<TrayEntry>,
    last_devices: Vec<ScannedDevice>,
    interval_secs:u32,
    welcomed:     bool,
    popup:        Option<PopupWnd>,
    pin_tip_shown:bool, // đã từng hiện bong bóng hướng dẫn ghim chưa
}

// ─── Win32 FFI ───────────────────────────────────────────────────────────────

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lp: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(dw_ex_style: u32, lp_class: *const u16, lp_name: *const u16,
        dw_style: u32, x: i32, y: i32, nw: i32, nh: i32,
        parent: HWND, menu: *mut c_void, inst: HINSTANCE, param: *mut c_void) -> HWND;
    fn DefWindowProcW(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    fn DestroyWindow(h: HWND) -> i32;
    fn PostQuitMessage(n: i32);
    fn GetMessageW(lp: *mut MSG, h: HWND, min: u32, max: u32) -> i32;
    fn TranslateMessage(lp: *const MSG) -> i32;
    fn DispatchMessageW(lp: *const MSG) -> LRESULT;
    fn SetTimer(h: HWND, id: usize, ms: u32, func: *mut c_void) -> usize;
    fn KillTimer(h: HWND, id: usize) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(h: HMENU, flags: u32, id: usize, item: *const u16) -> i32;
    fn DestroyMenu(h: HMENU) -> i32;
    fn TrackPopupMenu(h: HMENU, flags: u32, x: i32, y: i32, reserved: i32, hwnd: HWND, rect: *const c_void) -> i32;
    fn SetForegroundWindow(h: HWND) -> i32;
    fn PostMessageW(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> i32;
    fn FindWindowW(cls: *const u16, name: *const u16) -> HWND;
    fn GetCursorPos(pt: *mut POINT) -> i32;
    fn GetWindowLongPtrW(h: HWND, idx: i32) -> isize;
    fn SetWindowLongPtrW(h: HWND, idx: i32, val: isize) -> isize;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn GetSystemMetrics(n: i32) -> i32;
    fn SetLayeredWindowAttributes(h: HWND, key: u32, alpha: u8, flags: u32) -> i32;
    fn UpdateWindow(h: HWND) -> i32;
    fn BeginPaint(h: HWND, ps: *mut PAINTSTRUCT) -> *mut c_void; // HDC
    fn EndPaint(h: HWND, ps: *const PAINTSTRUCT) -> i32;
    fn DrawTextW(hdc: *mut c_void, text: *const u16, n: i32, rect: *mut RECT, format: u32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn GetClientRect(h: HWND, rect: *mut RECT) -> i32;
    fn FillRect(hdc: *mut c_void, rect: *const RECT, brush: *mut c_void) -> i32;
    fn CreateSolidBrush(color: u32) -> *mut c_void;
    fn DeleteObject(h: *mut c_void) -> i32;
    fn GetStockObject(n: i32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc:         *mut c_void,
    f_erase:     i32,
    rc_paint:    RECT,
    f_restore:   i32,
    f_inc_update:i32,
    rgb_reserved:[u8; 32],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: *mut c_void, owner: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
    fn SetLastError(dw_err_code: u32);
    fn GetModuleFileNameW(h: *mut c_void, buf: *mut u16, n: u32) -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(cmd: u32, data: *mut NOTIFYICONDATAW) -> i32;
    fn ShellExecuteW(hwnd: HWND, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> HINSTANCE;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(hkey: *mut c_void, sub: *const u16, opts: u32, access: u32, result: *mut *mut c_void) -> i32;
    fn RegQueryInfoKeyW(hkey: *mut c_void, cls: *mut u16, cls_sz: *mut u32, reserved: *mut u32,
        sub_keys: *mut u32, max_sub_key: *mut u32, max_cls: *mut u32,
        values: *mut u32, max_val_name: *mut u32, max_val_data: *mut u32,
        sec_desc: *mut u32, ft: *mut u64) -> i32;
    fn RegEnumKeyExW(hkey: *mut c_void, idx: u32, name: *mut u16, name_len: *mut u32,
        reserved: *mut u32, cls: *mut u16, cls_len: *mut u32, ft: *mut u64) -> i32;
    fn RegQueryValueExW(hkey: *mut c_void, name: *const u16, reserved: *mut u32,
        typ: *mut u32, data: *mut u8, data_sz: *mut u32) -> i32;
    fn RegSetValueExW(hkey: *mut c_void, name: *const u16, reserved: u32,
        typ: u32, data: *const u8, data_sz: u32) -> i32;
    fn RegCloseKey(hkey: *mut c_void) -> i32;
}

const HKEY_CURRENT_USER: *mut c_void = 0x80000001usize as *mut c_void;
const KEY_READ:  u32 = 0x20019;
const KEY_ALL_ACCESS: u32 = 0xF003F;
const REG_DWORD: u32 = 4;
const REG_SZ:    u32 = 1;

// GetStockObject
const DEFAULT_GUI_FONT: i32 = 17;
const TRANSPARENT: i32 = 1;

// DrawText flags
const DT_LEFT:      u32 = 0x00000000;
const DT_TOP:       u32 = 0x00000000;
const DT_WORDBREAK: u32 = 0x00000010;
const DT_NOPREFIX:  u32 = 0x00000800;

// WS / WS_EX flags for popup window
const WS_POPUP:       u32 = 0x80000000;
const WS_VISIBLE:     u32 = 0x10000000;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const WS_EX_TOPMOST:    u32 = 0x00000008;
const WS_EX_NOACTIVATE: u32 = 0x08000000;
const WS_EX_LAYERED:    u32 = 0x00080000;

const SM_CXSMICON: i32 = 49;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;

// LWA_COLORKEY | LWA_ALPHA
const LWA_ALPHA: u32 = 0x00000002;

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_to_wide_buf(dest: &mut [u16], s: &str) {
    let wide: Vec<u16> = s.encode_utf16().collect();
    let max = dest.len().saturating_sub(1);
    let n = wide.len().min(max);
    dest[..n].copy_from_slice(&wide[..n]);
    dest[n] = 0;
}

/// Lấy đường dẫn exe hiện tại
fn current_exe_path() -> String {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let len = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32);
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

// ─── NIF_GUID entry constructor ───────────────────────────────────────────────

unsafe fn new_entry(hwnd: HWND, uid: u32, guid: [u8; 16], kind: DeviceKind) -> TrayEntry {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cb_size            = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hwnd               = hwnd;
    nid.u_id               = uid;
    nid.u_flags            = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_GUID | NIF_SHOWTIP;
    nid.u_callback_message = WM_TRAYICON;
    nid.guid_item          = guid;
    TrayEntry {
        nid,
        icon: null_mut(),
        added: false,
        use_guid: true,
        last_pct: None,
        last_charging: false,
        last_stale: false,
        last_dark: true,
        last_tip: String::new(),
        warn_level: 0,
        kind,
        guid,
    }
}

// ─── Balloon ─────────────────────────────────────────────────────────────────

unsafe fn notify_balloon(entry: &mut TrayEntry, title: &str, msg: &str, flags: u32) {
    let mut info_flags = NIF_INFO;
    if entry.use_guid {
        info_flags |= NIF_GUID;
    }
    entry.nid.u_flags = info_flags;
    copy_to_wide_buf(&mut entry.nid.sz_info_title, title);
    copy_to_wide_buf(&mut entry.nid.sz_info, msg);
    entry.nid.dw_info_flags = flags;
    Shell_NotifyIconW(NIM_MODIFY, &mut entry.nid);

    // Xóa cờ NIF_INFO sau khi hiện → không lặp lại
    let mut normal_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    if entry.use_guid {
        normal_flags |= NIF_GUID;
    }
    entry.nid.u_flags = normal_flags;
    entry.nid.sz_info[0] = 0;
    entry.nid.sz_info_title[0] = 0;
}

// ─── Tooltip builder (tối đa 127 ký tự, tính bằng UTF-16 code units) ─────────

fn build_tooltip(dev: &ScannedDevice) -> String {
    if !dev.is_connected {
        return format!("{}\nChưa kết nối", dev.name);
    }

    let pct_str = match dev.percentage {
        Some(p) => format!("Pin: {}%", p),
        None if dev.connection_type == Some(ConnectionType::Wired) => "Nguồn: Cáp USB trực tiếp ⚡".into(),
        None    => "Pin: N/A".into(),
    };
    let charge_str = if dev.is_charging { " (Đang sạc ⚡)" } else { "" };
    let conn_str = match dev.connection_type {
        Some(c) => format!("Chế độ: {}", c),
        None    => "".into(),
    };
    let time_str = if !dev.last_updated.is_empty() {
        format!("Cập nhật: {}", dev.last_updated)
    } else {
        "".into()
    };

    let tip = if !conn_str.is_empty() && !time_str.is_empty() {
        format!("{}\n{}{}\n{}\n{}", dev.name, pct_str, charge_str, conn_str, time_str)
    } else {
        format!("{}\n{}{}\n{}", dev.name, pct_str, charge_str, dev.status_text)
    };

    // Cắt bớt cho vừa 127 ký tự (Windows truncates at 128 UTF-16 units incl. null)
    if tip.encode_utf16().count() > 126 {
        let mut out = String::new();
        for ch in tip.chars() {
            if out.encode_utf16().count() + ch.len_utf16() > 126 {
                break;
            }
            out.push(ch);
        }
        out
    } else {
        tip
    }
}

// ─── apply_devices — áp kết quả quét lên 3 icon tray ────────────────────────

unsafe fn apply_devices(state: &mut TrayAppState, devices: Vec<ScannedDevice>) {
    let cfg  = AppConfig::load();
    let hwnd = state.hwnd;
    let dark = is_dark_theme();
    let icon_sz = GetSystemMetrics(SM_CXSMICON).max(16);

    state.last_devices = devices.clone();

    // Đảm bảo đủ các entry (4 mặc định + các thiết bị mới được thêm)
    if state.entries.is_empty() {
        state.entries.push(new_entry(hwnd, 1, GUID_ATK_X1, DeviceKind::Mouse));
        state.entries.push(new_entry(hwnd, 2, GUID_L30_PRO, DeviceKind::Headset));
        state.entries.push(new_entry(hwnd, 3, GUID_DS4,     DeviceKind::Gamepad));
        state.entries.push(new_entry(hwnd, 4, GUID_KEYBOARD,DeviceKind::Keyboard));
    }

    // Nếu có thêm thiết bị mới trong danh sách hiển thị
    while state.entries.len() < devices.len() {
        let k = state.entries.len();
        let d = &devices[k];
        let (vid, pid) = d.vid_pid.unwrap_or((0x1038, k as u16));
        let guid: [u8; 16] = [
            0xD4, 0xC3, 0xA2, 0xB1,
            (vid & 0xFF) as u8, ((vid >> 8) & 0xFF) as u8,
            (pid & 0xFF) as u8, ((pid >> 8) & 0xFF) as u8,
            0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, (k + 1) as u8,
        ];
        let kind = if d.name.contains("Tai nghe") || d.name.contains("Nova") || d.name.contains("Arctis") || d.name.contains("Headset") {
            DeviceKind::Headset
        } else if d.name.contains("Chuột") || d.name.contains("Mouse") {
            DeviceKind::Mouse
        } else if d.name.contains("Tay cầm") || d.name.contains("Gamepad") || d.name.contains("Controller") {
            DeviceKind::Gamepad
        } else {
            DeviceKind::Keyboard
        };
        state.entries.push(new_entry(hwnd, (k + 1) as u32, guid, kind));
    }

    for (i, d) in devices.iter().enumerate() {
        if i >= state.entries.len() { break; }
        let entry = &mut state.entries[i];

        // 1. Nếu thiết bị bị gỡ khỏi hàng chờ hiển thị (!d.is_enabled)
        if !d.is_enabled {
            if entry.added {
                Shell_NotifyIconW(NIM_DELETE, &mut entry.nid);
                entry.added = false;
            }
            entry.warn_level = 0;
            continue;
        }

        // 2. Ẩn icon thiết bị không kết nối nếu tùy chọn bật
        if cfg.hide_disconnected && !d.is_connected {
            if entry.added {
                Shell_NotifyIconW(NIM_DELETE, &mut entry.nid);
                entry.added = false;
            }
            entry.warn_level = 0;
            continue;
        }

        let pct      = if d.is_connected { d.percentage } else { None };
        let is_wired_direct = d.is_connected && d.percentage.is_none() && d.connection_type == Some(ConnectionType::Wired);
        let charging = d.is_connected && (d.is_charging || is_wired_direct);
        let is_stale = d.is_connected && d.is_stale;
        let tip      = build_tooltip(d);

        let changed_icon = entry.icon.is_null()
            || entry.last_pct      != pct
            || entry.last_charging != charging
            || entry.last_stale    != is_stale
            || entry.last_dark     != dark;
        let changed_tip = entry.last_tip != tip;

        let mut old_icon: HICON = null_mut();
        if changed_icon {
            old_icon      = entry.icon;
            entry.icon    = create_device_icon(entry.kind, pct, charging, is_stale, icon_sz, dark);
            entry.last_pct      = pct;
            entry.last_charging = charging;
            entry.last_stale    = is_stale;
            entry.last_dark     = dark;
        }

        if changed_icon || changed_tip || !entry.added {
            entry.nid.h_icon  = entry.icon;
            
            // Trên NIM_ADD: NIF_MESSAGE | NIF_ICON | NIF_TIP (và NIF_GUID nếu bật)
            let mut flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            if entry.use_guid {
                flags |= NIF_GUID;
            }
            entry.nid.u_flags = flags;
            copy_to_wide_buf(&mut entry.nid.sz_tip, &tip);
            entry.last_tip = tip;
            if entry.added {
                Shell_NotifyIconW(NIM_MODIFY, &mut entry.nid);
            } else {
                let mut res = Shell_NotifyIconW(NIM_ADD, &mut entry.nid);
                if res == 0 && entry.use_guid {
                    entry.use_guid = false;
                    entry.nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                    entry.nid.guid_item = [0; 16];
                    res = Shell_NotifyIconW(NIM_ADD, &mut entry.nid);
                }
                if res != 0 {
                    // Sau khi ADD thành công, nâng cấp version lên NOTIFYICON_VERSION_4
                    entry.nid.u_timeout_or_version = NOTIFYICON_VERSION_4;
                    Shell_NotifyIconW(NIM_SETVERSION, &mut entry.nid);
                    entry.added = true;
                }
            }
        }

        if !old_icon.is_null() { DestroyIcon(old_icon); }

        // Cảnh báo pin yếu riêng từng thiết bị
        if d.is_connected && d.is_charging {
            entry.warn_level = 0;
        } else if cfg.low_battery_warning && d.is_connected && entry.added {
            if let Some(p) = pct {
                let level: u8 = if p <= 10 { 2 } else if p <= 20 { 1 } else { 0 };
                if level > entry.warn_level {
                    entry.warn_level = level;
                    let msg = format!("Pin {} chỉ còn {}%! Vui lòng cắm sạc.", d.name, p);
                    notify_balloon(entry, "BatteryHub - Cảnh báo pin yếu", &msg, NIIF_WARNING);
                } else if p > 25 {
                    entry.warn_level = 0;
                }
            }
        }
    }

    // Thông báo chào mừng lần đầu
    if !state.welcomed {
        if let Some(e) = state.entries.iter_mut().find(|e| e.added) {
            notify_balloon(e, "BatteryHub",
                "BatteryHub đang chạy ngầm. Rê chuột vào icon để xem chi tiết pin.", NIIF_INFO);
            state.welcomed = true;
        }
    }

    // Cập nhật chu kỳ quét nếu người dùng vừa thay đổi trong Cài đặt
    let secs = cfg.poll_interval_secs.clamp(10, 600);
    if secs != state.interval_secs {
        state.interval_secs = secs;
        SetTimer(hwnd, TIMER_POLL_ID, secs * 1000, null_mut());
    }
}

// ─── Redraw icons khi theme thay đổi ─────────────────────────────────────────

unsafe fn redraw_all_icons(state: &mut TrayAppState) {
    let dark    = is_dark_theme();
    let icon_sz = GetSystemMetrics(SM_CXSMICON).max(16);
    for (i, entry) in state.entries.iter_mut().enumerate() {
        if !entry.added { continue; }
        let pct      = if i < state.last_devices.len() { state.last_devices[i].percentage } else { None };
        let charging = i < state.last_devices.len() && state.last_devices[i].is_charging;
        let old      = entry.icon;
        let stale    = i < state.last_devices.len() && state.last_devices[i].is_stale;
        entry.icon   = create_device_icon(entry.kind, pct, charging, stale, icon_sz, dark);
        entry.last_dark = dark;
        entry.nid.h_icon  = entry.icon;
        entry.nid.u_flags = NIF_ICON | NIF_GUID;
        Shell_NotifyIconW(NIM_MODIFY, &mut entry.nid);
        entry.nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_GUID | NIF_SHOWTIP;
        if !old.is_null() { DestroyIcon(old); }
    }
}

// ─── Re-add all icons sau khi Explorer restart ───────────────────────────────

unsafe fn readd_all_icons(state: &mut TrayAppState) {
    let icon_sz = GetSystemMetrics(SM_CXSMICON).max(16);
    let dark    = is_dark_theme();
    for entry in state.entries.iter_mut() {
        entry.added = false;
        if entry.icon.is_null() {
            entry.icon = create_device_icon(entry.kind, entry.last_pct, entry.last_charging, entry.last_stale, icon_sz, dark);
        }
        entry.nid.h_icon  = entry.icon;
        entry.nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_GUID | NIF_SHOWTIP;
        if Shell_NotifyIconW(NIM_ADD, &mut entry.nid) != 0 {
            entry.nid.u_timeout_or_version = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &mut entry.nid);
            entry.added = true;
        }
    }
}

// ─── Scan background thread ───────────────────────────────────────────────────

fn start_scan(hwnd: HWND) {
    if SCANNING.swap(true, Ordering::SeqCst) {
        RESCAN_PENDING.store(true, Ordering::SeqCst);
        return;
    }
    let hwnd_val = hwnd as usize;
    std::thread::spawn(move || {
        let devs = Box::new(scan_peripherals());
        let raw  = Box::into_raw(devs);
        let ok   = unsafe { PostMessageW(hwnd_val as HWND, WM_SCAN_DONE, 0, raw as isize) };
        if ok == 0 {
            unsafe { drop(Box::from_raw(raw)); }
            SCANNING.store(false, Ordering::SeqCst);
        }
    });
}

// ─── Menu "Ghim icon" + registry promotion ───────────────────────────────────

unsafe fn open_pin_settings(_hwnd: HWND) {
    // Mở trang Settings > Taskbar
    ShellExecuteW(null_mut(),
        to_wide("open").as_ptr(),
        to_wide("ms-settings:taskbar").as_ptr(),
        null_mut(), null_mut(), 1);
}

/// Thử đặt IsPromoted=1 cho các khóa NotifyIconSettings trùng đường dẫn exe.
/// Chỉ sửa khóa của chính app này. Ghi log nếu thất bại.
/// ĐÂY LÀ CƠ CHẾ KHÔNG CHÍNH THỨC — có thể không hoạt động trên mọi bản Windows.
unsafe fn try_promote_registry(exe_path: &str) {
    let sub_key = to_wide("Control Panel\\NotifyIconSettings");
    let mut h_settings: *mut c_void = null_mut();
    let rc = RegOpenKeyExW(HKEY_CURRENT_USER, sub_key.as_ptr(), 0, KEY_READ, &mut h_settings);
    if rc != 0 { return; }

    // Đếm số subkey
    let mut num_subkeys: u32 = 0;
    RegQueryInfoKeyW(h_settings, null_mut(), null_mut(), null_mut(),
        &mut num_subkeys, null_mut(), null_mut(), null_mut(), null_mut(), null_mut(), null_mut(), null_mut());

    for i in 0..num_subkeys {
        let mut name_buf = vec![0u16; 512];
        let mut name_len = 512u32;
        if RegEnumKeyExW(h_settings, i, name_buf.as_mut_ptr(), &mut name_len,
            null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
            continue;
        }
        let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let full_path_w = to_wide(&format!("Control Panel\\NotifyIconSettings\\{}", sub_name));
        let mut h_entry: *mut c_void = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, full_path_w.as_ptr(), 0, KEY_ALL_ACCESS, &mut h_entry) != 0 {
            continue;
        }

        // Đọc ExecutablePath
        let val_name = to_wide("ExecutablePath");
        let mut data_buf = vec![0u8; 1024];
        let mut data_sz  = data_buf.len() as u32;
        let mut typ: u32 = 0;
        if RegQueryValueExW(h_entry, val_name.as_ptr(), null_mut(), &mut typ,
            data_buf.as_mut_ptr(), &mut data_sz) == 0 && typ == REG_SZ
        {
            let path_u16: Vec<u16> = data_buf[..data_sz as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let stored = String::from_utf16_lossy(&path_u16)
                .trim_matches('\0')
                .to_lowercase();
            if stored == exe_path.to_lowercase() {
                // Đặt IsPromoted = 1
                let promoted: u32 = 1;
                let promo_name = to_wide("IsPromoted");
                let rc2 = RegSetValueExW(h_entry, promo_name.as_ptr(), 0, REG_DWORD,
                    promoted.to_le_bytes().as_ptr(), 4);
                let _ = rc2; // ghi log nếu cần
            }
        }
        RegCloseKey(h_entry);
    }
    RegCloseKey(h_settings);
}

// ─── Popup window (rich hover card) ──────────────────────────────────────────

const POPUP_CLASS: &str = "BatteryHubPopupWndClass";
const POPUP_W: i32 = 260;
const POPUP_H: i32 = 110;

unsafe extern "system" fn popup_wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        0x000F /* WM_PAINT */ => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            // Lấy thông tin thiết bị từ text window
            let mut buf = vec![0u16; 1024];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let dev_text = if len > 0 {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                "Không có dữ liệu".to_string()
            };

            // Màu nền: theo theme
            let dark  = is_dark_theme();
            let bg    = if dark { 0x00282828u32 } else { 0x00F0F0F0u32 };
            let fg    = if dark { 0x00E8E8E8u32 } else { 0x00202020u32 };

            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);

            // Vẽ nền
            let hbr = CreateSolidBrush(bg);
            FillRect(hdc, &rc, hbr);
            DeleteObject(hbr);

            // Vẽ văn bản
            SetTextColor(hdc, fg);
            SetBkMode(hdc, TRANSPARENT);
            let font = GetStockObject(DEFAULT_GUI_FONT);
            SelectObject(hdc, font);

            let text_w: Vec<u16> = dev_text.encode_utf16().chain(std::iter::once(0)).collect();
            let mut text_rc = RECT { left: 10, top: 10, right: rc.right - 10, bottom: rc.bottom - 10 };
            DrawTextW(hdc, text_w.as_ptr(), -1, &mut text_rc,
                DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX);

            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            // Giải phóng idx_ptr nếu có
            let idx_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut usize;
            if !idx_ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(idx_ptr));
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

extern "system" {
    fn GetWindowTextW(h: HWND, buf: *mut u16, n: i32) -> i32;
}

unsafe fn register_popup_class() {
    let cls_name = to_wide(POPUP_CLASS);
    let wc = WNDCLASSEXW {
        cb_size:         std::mem::size_of::<WNDCLASSEXW>() as u32,
        style:           0x0020, // CS_DROPSHADOW
        lpfn_wnd_proc:   popup_wnd_proc,
        cb_cls_extra:    0,
        cb_wnd_extra:    0,
        h_instance:      null_mut(),
        h_icon:          null_mut(),
        h_cursor:        null_mut(),
        h_br_background: null_mut(),
        lpsz_menu_name:  null_mut(),
        lpsz_class_name: cls_name.as_ptr(),
        h_icon_sm:       null_mut(),
    };
    RegisterClassExW(&wc);
}

/// Tạo popup window cho thiết bị thứ `dev_idx`
unsafe fn create_popup(state: &mut TrayAppState, dev_idx: usize) {
    // Chỉ có tối đa 1 popup cùng lúc
    if let Some(p) = &state.popup {
        DestroyWindow(p.hwnd);
    }
    state.popup = None;

    if dev_idx >= state.last_devices.len() { return; }
    let dev = &state.last_devices[dev_idx];

    // Tạo nội dung text
    let pct_str = match dev.percentage {
        Some(p) => format!("{}%", p),
        None    => "--".into(),
    };
    let charge_str  = if dev.is_charging { " ⚡ Đang sạc" } else { "" };
    let detail_text = format!(
        "{}\nPin: {}{}\n{}\n",
        dev.name, pct_str, charge_str, dev.status_text
    );

    // Vị trí: gần con trỏ, không ra ngoài màn hình
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let x  = (pt.x - POPUP_W / 2).max(0).min(sw - POPUP_W);
    let y  = (pt.y - POPUP_H - 8).max(0).min(sh - POPUP_H);

    let cls_name = to_wide(POPUP_CLASS);
    let hwnd_popup = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        cls_name.as_ptr(),
        to_wide(&detail_text).as_ptr(),
        WS_POPUP | WS_VISIBLE,
        x, y, POPUP_W, POPUP_H,
        null_mut(), null_mut(), null_mut(), null_mut(),
    );

    if hwnd_popup.is_null() { return; }

    // Alpha = 230/255 (~90% mờ)
    SetLayeredWindowAttributes(hwnd_popup, 0, 230, LWA_ALPHA);
    UpdateWindow(hwnd_popup);

    state.popup = Some(PopupWnd { hwnd: hwnd_popup, device_idx: dev_idx });
}

unsafe fn close_popup(state: &mut TrayAppState) {
    if let Some(p) = state.popup.take() {
        DestroyWindow(p.hwnd);
    }
}

// ─── Mở settings từ state ────────────────────────────────────────────────────

unsafe fn open_settings_from_state(state_ptr: *mut TrayAppState) {
    let summary = if state_ptr.is_null() {
        String::new()
    } else {
        format_summary(&(*state_ptr).last_devices)
    };
    open_settings_window(Some(&summary));
}

// ─── Tray window procedure ────────────────────────────────────────────────────

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayAppState;

    // Explorer restart → thêm lại icon
    let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
    if tb_msg != 0 && msg == tb_msg {
        if !state_ptr.is_null() {
            readd_all_icons(&mut *state_ptr);
        }
        return 0;
    }

    // Theme/DPI thay đổi
    if msg == WM_SETTINGCHANGE || msg == 0x02E0 /* WM_DPICHANGED */ {
        if !state_ptr.is_null() {
            redraw_all_icons(&mut *state_ptr);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    match msg {
        WM_TRAYICON => {
            // Với NOTIFYICON_VERSION_4:
            //   LOWORD(lparam) = sự kiện chuột
            //   HIWORD(lparam) = icon uid (1-based)
            let event   = (lparam & 0xFFFF) as u32;
            let icon_id = ((lparam >> 16) & 0xFFFF) as usize; // 1-based
            let dev_idx = if icon_id > 0 { icon_id - 1 } else { 0 };

            match event {
                e if e == WM_LBUTTONUP || e == WM_LBUTTONDBLCLK => {
                    close_popup(if state_ptr.is_null() { return 0; } else { &mut *state_ptr });
                    open_settings_from_state(state_ptr);
                }
                e if e == WM_RBUTTONUP || e == WM_CONTEXTMENU => {
                    close_popup(if state_ptr.is_null() { return 0; } else { &mut *state_ptr });
                    let devs: Vec<ScannedDevice> = if state_ptr.is_null() {
                        Vec::new()
                    } else {
                        (*state_ptr).last_devices.clone()
                    };
                    show_tray_context_menu(hwnd, &devs);
                }
                NIN_POPUPOPEN => {
                    if !state_ptr.is_null() {
                        create_popup(&mut *state_ptr, dev_idx);
                    }
                }
                NIN_POPUPCLOSE => {
                    if !state_ptr.is_null() {
                        close_popup(&mut *state_ptr);
                    }
                }
                _ => {}
            }
            0
        }
        WM_SCAN_DONE => {
            SCANNING.store(false, Ordering::SeqCst);
            let devs: Vec<ScannedDevice> = *Box::from_raw(lparam as *mut Vec<ScannedDevice>);
            if !state_ptr.is_null() {
                apply_devices(&mut *state_ptr, devs);
            }
            if RESCAN_PENDING.swap(false, Ordering::SeqCst) {
                start_scan(hwnd);
            }
            0
        }
        WM_COMMAND => {
            let cmd_id = (wparam & 0xFFFF) as usize;
            match cmd_id {
                ID_MENU_SETTINGS => { open_settings_from_state(state_ptr); }
                ID_MENU_REFRESH  => { start_scan(hwnd); }
                ID_MENU_AUTOSTART => {
                    let current   = is_autostart_enabled();
                    let new_state = !current;
                    let path_str  = format!("\"{}\"", current_exe_path());
                    set_autostart(new_state, Some(&path_str));
                    let mut cfg    = AppConfig::load();
                    cfg.autostart  = new_state;
                    cfg.save();
                }
                ID_MENU_PIN => {
                    open_pin_settings(hwnd);
                    // Hiện bong bóng hướng dẫn 1 lần
                    if !state_ptr.is_null() && !(*state_ptr).pin_tip_shown {
                        (*state_ptr).pin_tip_shown = true;
                        if let Some(e) = (*state_ptr).entries.iter_mut().find(|e| e.added) {
                            notify_balloon(e,
                                "Ghim icon lên taskbar",
                                "Trong Settings > Taskbar > Other system tray icons,\nbật công tắc cho battery_hub.exe",
                                NIIF_INFO);
                        }
                    }
                    // Thử registry promotion (không chính thức)
                    let cfg = AppConfig::load();
                    if cfg.promote_registry {
                        try_promote_registry(&current_exe_path());
                    }
                }
                ID_MENU_EXIT => { DestroyWindow(hwnd); }
                _ => {}
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_POLL_ID {
                start_scan(hwnd);
            } else if wparam == TIMER_DEBOUNCE_ID {
                KillTimer(hwnd, TIMER_DEBOUNCE_ID);
                start_scan(hwnd);
            }
            0
        }
        WM_DEVICECHANGE => {
            SetTimer(hwnd, TIMER_DEBOUNCE_ID, DEBOUNCE_MS, null_mut());
            1
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_POLL_ID);
            KillTimer(hwnd, TIMER_DEBOUNCE_ID);
            if !state_ptr.is_null() {
                let mut state = Box::from_raw(state_ptr);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                // Đóng popup nếu có
                if let Some(p) = state.popup.take() {
                    DestroyWindow(p.hwnd);
                }
                for e in state.entries.iter_mut() {
                    if e.added {
                        Shell_NotifyIconW(NIM_DELETE, &mut e.nid);
                        e.added = false;
                    }
                    if !e.icon.is_null() {
                        DestroyIcon(e.icon);
                        e.icon = null_mut();
                    }
                }
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ─── Context menu ─────────────────────────────────────────────────────────────

unsafe fn show_tray_context_menu(hwnd: HWND, devices: &[ScannedDevice]) {
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);

    let h_menu = CreatePopupMenu();
    if h_menu.is_null() { return; }

    AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0,
        to_wide("★ BATTERYHUB - NGOẠI VI").as_ptr());
    AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());

    if devices.is_empty() {
        AppendMenuW(h_menu, MF_STRING | MF_DISABLED, 100,
            to_wide("Đang quét thiết bị...").as_ptr());
    }
    for (i, dev) in devices.iter().enumerate() {
        let prefix = if dev.name.contains("Chuột") { "🖱" }
            else if dev.name.contains("Tai nghe") { "🎧" }
            else if dev.name.contains("Tay cầm") { "🎮" }
            else { "⌨" };
        let line = format!("{} {}: {}", prefix, dev.name, dev.status_text);
        AppendMenuW(h_menu, MF_STRING | MF_DISABLED, 100 + i,
            to_wide(&line).as_ptr());
    }

    AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(h_menu, MF_STRING, ID_MENU_SETTINGS,
        to_wide("⚙  Cài đặt (Settings)...").as_ptr());
    AppendMenuW(h_menu, MF_STRING, ID_MENU_REFRESH,
        to_wide("🔄 Quét lại thiết bị").as_ptr());
    AppendMenuW(h_menu, MF_STRING, ID_MENU_PIN,
        to_wide("📌 Ghim icon lên taskbar...").as_ptr());

    let af = if is_autostart_enabled() { MF_CHECKED } else { MF_UNCHECKED };
    AppendMenuW(h_menu, MF_STRING | af, ID_MENU_AUTOSTART,
        to_wide("✔  Khởi động cùng Windows").as_ptr());

    AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(h_menu, MF_STRING, ID_MENU_EXIT,
        to_wide("❌ Thoát BatteryHub").as_ptr());

    TrackPopupMenu(h_menu, TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RIGHTBUTTON,
        pt.x, pt.y, 0, hwnd, null_mut());
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(h_menu);
}

// ─── Entry point ─────────────────────────────────────────────────────────────

pub fn run_tray_app(open_window_on_start: bool) {
    unsafe {
        // Single instance guard
        SetLastError(0);
        let mutex_name = to_wide("BatteryHub_SingleInstance_Mutex_2026");
        let h_mutex   = CreateMutexW(null_mut(), 1, mutex_name.as_ptr());
        let err = GetLastError();
        crate::debug_log::log_debug(&format!("run_tray_app: h_mutex={:?} err={}", h_mutex, err));
        if err == 183 {
            let class_name   = to_wide("BatteryHubTrayWndClass");
            let hwnd_existing = FindWindowW(class_name.as_ptr(), null_mut());
            crate::debug_log::log_debug(&format!("run_tray_app: mutex exists, hwnd_existing={:?}", hwnd_existing));
            if !hwnd_existing.is_null() {
                PostMessageW(hwnd_existing, WM_COMMAND, ID_MENU_SETTINGS, 0);
            }
            return;
        }

        // Đăng ký lớp popup trước
        register_popup_class();

        let class_name = to_wide("BatteryHubTrayWndClass");
        let h_icon_16  = get_app_icon(16);
        let h_icon_32  = get_app_icon(32);

        let wnd_class = WNDCLASSEXW {
            cb_size:         std::mem::size_of::<WNDCLASSEXW>() as u32,
            style:           0,
            lpfn_wnd_proc:   tray_wnd_proc,
            cb_cls_extra:    0,
            cb_wnd_extra:    0,
            h_instance:      null_mut(),
            h_icon:          h_icon_32,
            h_cursor:        null_mut(),
            h_br_background: null_mut(),
            lpsz_menu_name:  null_mut(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm:       h_icon_16,
        };
        let reg = RegisterClassExW(&wnd_class);

        let hwnd_tray = CreateWindowExW(
            0, class_name.as_ptr(), to_wide("BatteryHubTrayMessageWnd").as_ptr(),
            0, 0, 0, 0, 0,
            null_mut(), null_mut(), null_mut(), null_mut(),
        );
        crate::debug_log::log_debug(&format!("run_tray_app: reg={} hwnd_tray={:?} err={}", reg, hwnd_tray, GetLastError()));
        if hwnd_tray.is_null() { return; }

        TASKBAR_CREATED_MSG.store(
            RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );

        let cfg           = AppConfig::load();
        let interval_secs = cfg.poll_interval_secs.clamp(10, 600);

        // Thử promote registry nếu tùy chọn được bật
        if cfg.promote_registry {
            try_promote_registry(&current_exe_path());
        }

        let state = Box::new(TrayAppState {
            hwnd: hwnd_tray,
            entries: Vec::new(),
            last_devices: Vec::new(),
            interval_secs,
            welcomed: !open_window_on_start,
            popup: None,
            pin_tip_shown: false,
        });
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd_tray, GWLP_USERDATA, state_ptr as isize);

        start_scan(hwnd_tray);
        SetTimer(hwnd_tray, TIMER_POLL_ID, interval_secs * 1000, null_mut());

        if open_window_on_start {
            open_settings_window(Some(""));
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
