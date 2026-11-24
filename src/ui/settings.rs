use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Mutex;
use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::{get_config_dir, AppConfig};
use crate::protocols::{scan_peripherals, ScannedDevice};
use crate::ui::device_icon::DeviceKind;
use crate::ui::icon_util::get_app_icon;

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HFONT = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;

const WS_OVERLAPPED: u32 = 0x00000000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_MINIMIZEBOX: u32 = 0x00020000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_TABSTOP: u32 = 0x00010000;
const WS_BORDER: u32 = 0x00800000;

const BS_AUTOCHECKBOX: u32 = 0x00000003;
const BS_GROUPBOX: u32 = 0x00000007;
const BS_DEFPUSHBUTTON: u32 = 0x00000001;
const BS_PUSHBUTTON: u32 = 0x00000000;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CB_RESETCONTENT: u32 = 0x014B;

const ES_AUTOHSCROLL: u32 = 0x0080;

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;

const WM_SETFONT: u32 = 0x0030;
const WM_SETICON: u32 = 0x0080;
const WM_COMMAND: u32 = 0x0111;
const WM_CLOSE: u32 = 0x0010;
const WM_DESTROY: u32 = 0x0002;
const WM_TIMER: u32 = 0x0113;
const WM_GETTEXT: u32 = 0x000D;
const WM_SETTEXT: u32 = 0x000C;
const DEFAULT_GUI_FONT: i32 = 17;

const TIMER_WINDOW_REFRESH: usize = 7001;

const ID_BTN_REFRESH_NOW: usize = 199;
const ID_BTN_EDIT_DEVICE: usize = 200;
const ID_CHK_AUTOSTART: usize = 201;
const ID_CHK_LOW_BAT: usize = 202;
const ID_CHK_HIDE_DISC: usize = 203;
const ID_COMBO_INTERVAL: usize = 204;
const ID_BTN_SAVE: usize = 205;
const ID_BTN_CLOSE: usize = 206;
const ID_BTN_OPEN_DIR: usize = 207;

const ID_CHK_DEV_BASE: usize = 400; // 400..407 cho các slot thiết bị hàng chờ

// Edit Dialog IDs
const ID_EDIT_COMBO_SELECT: usize = 501;
const ID_EDIT_TXT_NAME: usize = 502;
const ID_EDIT_COMBO_KIND: usize = 503;
const ID_EDIT_COMBO_CONN: usize = 504;
const ID_EDIT_BTN_SAVE: usize = 505;
const ID_EDIT_BTN_CANCEL: usize = 506;

const HWND_BOTTOM: HWND = 1 as HWND;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOSIZE: u32 = 0x0001;

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: *mut c_void,
    h_cursor: *mut c_void,
    h_br_background: *mut c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: *mut c_void,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lp_wnd_class: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: HWND,
        h_menu: *mut c_void,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(h_wnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> i32;
    fn UpdateWindow(h_wnd: HWND) -> i32;
    fn GetMessageW(lp_msg: *mut MSG, h_wnd: HWND, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const MSG) -> i32;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(n_exit_code: i32);
    fn DestroyWindow(h_wnd: HWND) -> i32;
    fn SendMessageW(h_wnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn SetWindowTextW(h_wnd: HWND, lp_string: *const u16) -> i32;
    fn MessageBoxW(h_wnd: HWND, lp_text: *const u16, lp_caption: *const u16, u_type: u32) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn IsWindow(h_wnd: HWND) -> i32;
    fn SetForegroundWindow(h_wnd: HWND) -> i32;
    fn SetWindowPos(h_wnd: HWND, h_wnd_insert_after: HWND, x: i32, y: i32, cx: i32, cy: i32, u_flags: u32) -> i32;
    fn SetTimer(h_wnd: HWND, n_id_event: usize, u_elapse: u32, lp_timer_func: *mut c_void) -> usize;
    fn KillTimer(h_wnd: HWND, n_id_event: usize) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(i: i32) -> *mut c_void;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> HINSTANCE;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const MAX_QUEUE_SLOTS: usize = 8;
static mut H_CHK_QUEUE: [HWND; MAX_QUEUE_SLOTS] = [null_mut(); MAX_QUEUE_SLOTS];

static mut H_CHK_AUTOSTART: HWND = null_mut();
static mut H_CHK_LOW_BAT: HWND = null_mut();
static mut H_CHK_HIDE_DISC: HWND = null_mut();
static mut H_COMBO_INTERVAL: HWND = null_mut();
static mut HWND_ACTIVE_SETTINGS: HWND = null_mut();
static mut HWND_EDIT_WINDOW: HWND = null_mut();
static mut STANDALONE_MODE: bool = false;

static QUEUE_DEVICES_CACHE: Mutex<Vec<ScannedDevice>> = Mutex::new(Vec::new());

fn update_device_labels(devices: &[ScannedDevice]) {
    unsafe {
        {
            let mut cache = QUEUE_DEVICES_CACHE.lock().unwrap();
            *cache = devices.to_vec();
        }

        let cfg = AppConfig::load();

        for i in 0..MAX_QUEUE_SLOTS {
            let hwnd_chk = H_CHK_QUEUE[i];
            if hwnd_chk.is_null() || IsWindow(hwnd_chk) == 0 {
                continue;
            }

            if let Some(d) = devices.get(i) {
                let icon_str = match d.kind {
                    DeviceKind::Mouse => "🐭",
                    DeviceKind::Headset => "🎧",
                    DeviceKind::Keyboard => "⌨",
                    DeviceKind::Gamepad => "🎮",
                };
                let status = if !d.is_enabled {
                    " [Chờ - Chưa hiển thị Taskbar]"
                } else {
                    ""
                };
                let text = format!("{} {}: {}{}", icon_str, d.name, d.status_text, status);
                SetWindowTextW(hwnd_chk, to_wide(&text).as_ptr());

                let check = if cfg.is_device_enabled(&d.id) {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                };
                SendMessageW(hwnd_chk, BM_SETCHECK, check, 0);
                ShowWindow(hwnd_chk, 1);
            } else {
                // Ẩn slot trống
                ShowWindow(hwnd_chk, 0);
            }
        }
    }
}

// ─── Cửa sổ con Sửa thông tin thiết bị (Edit Device Window) ───────────────────

static mut H_EDIT_COMBO_SEL: HWND = null_mut();
static mut H_EDIT_TXT_NAME: HWND = null_mut();
static mut H_EDIT_COMBO_KIND: HWND = null_mut();
static mut H_EDIT_COMBO_CONN: HWND = null_mut();

unsafe extern "system" fn edit_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            let code = ((wparam >> 16) & 0xFFFF) as u32;

            if id == ID_EDIT_COMBO_SELECT && code == 1 /* CBN_SELCHANGE */ {
                let cur_sel = SendMessageW(H_EDIT_COMBO_SEL, CB_GETCURSEL, 0, 0) as usize;
                let cache = QUEUE_DEVICES_CACHE.lock().unwrap();
                if let Some(dev) = cache.get(cur_sel) {
                    SetWindowTextW(H_EDIT_TXT_NAME, to_wide(&dev.name).as_ptr());
                    let kind_idx = match dev.kind {
                        DeviceKind::Mouse => 0,
                        DeviceKind::Headset => 1,
                        DeviceKind::Keyboard => 2,
                        DeviceKind::Gamepad => 3,
                    };
                    SendMessageW(H_EDIT_COMBO_KIND, CB_SETCURSEL, kind_idx, 0);

                    let conn_idx = match dev.connection_type {
                        Some(crate::types::ConnectionType::Wired) => 0,
                        Some(crate::types::ConnectionType::Dongle24G) => 1,
                        Some(crate::types::ConnectionType::Bluetooth) => 2,
                        None => 1,
                    };
                    SendMessageW(H_EDIT_COMBO_CONN, CB_SETCURSEL, conn_idx, 0);
                }
            } else if id == ID_EDIT_BTN_SAVE {
                let cur_sel = SendMessageW(H_EDIT_COMBO_SEL, CB_GETCURSEL, 0, 0) as usize;
                let target_id = {
                    let cache = QUEUE_DEVICES_CACHE.lock().unwrap();
                    cache.get(cur_sel).map(|d| d.id.clone())
                };

                if let Some(id_str) = target_id {
                    let mut buf = vec![0u16; 256];
                    let len = SendMessageW(H_EDIT_TXT_NAME, WM_GETTEXT, 256, buf.as_mut_ptr() as isize);
                    let new_name = if len > 0 {
                        String::from_utf16_lossy(&buf[..len as usize]).trim().to_string()
                    } else {
                        "".to_string()
                    };

                    let kind_sel = SendMessageW(H_EDIT_COMBO_KIND, CB_GETCURSEL, 0, 0);
                    let new_kind = match kind_sel {
                        0 => "mouse",
                        1 => "headset",
                        2 => "keyboard",
                        3 => "gamepad",
                        _ => "mouse",
                    };

                    let conn_sel = SendMessageW(H_EDIT_COMBO_CONN, CB_GETCURSEL, 0, 0);
                    let new_conn = match conn_sel {
                        0 => "Cáp USB (Wired)",
                        1 => "Dongle 2.4G",
                        2 => "Bluetooth",
                        _ => "Dongle 2.4G",
                    };

                    let mut cfg = AppConfig::load();
                    cfg.update_device_info(
                        &id_str,
                        if new_name.is_empty() { None } else { Some(new_name.clone()) },
                        Some(new_kind.to_string()),
                        Some(new_conn.to_string()),
                        None,
                    );
                    cfg.save();

                    let msg_text = to_wide(&format!("Đã cập nhật thông tin thiết bị '{}' thành công!\nHàng chờ và Taskbar sẽ làm mới ngay.", new_name));
                    let msg_title = to_wide("BatteryHub - Sửa thông tin");
                    MessageBoxW(hwnd, msg_text.as_ptr(), msg_title.as_ptr(), 0x00000040);

                    // Làm mới toàn bộ hàng chờ
                    std::thread::spawn(move || {
                        let devs = scan_peripherals();
                        update_device_labels(&devs);
                    });

                    DestroyWindow(hwnd);
                }
            } else if id == ID_EDIT_BTN_CANCEL {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            HWND_EDIT_WINDOW = null_mut();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn open_edit_device_window(h_parent: HWND) {
    unsafe {
        if !HWND_EDIT_WINDOW.is_null() && IsWindow(HWND_EDIT_WINDOW) != 0 {
            ShowWindow(HWND_EDIT_WINDOW, 9);
            SetForegroundWindow(HWND_EDIT_WINDOW);
            return;
        }

        let class_name = to_wide("BatteryHubEditWndClass");
        let h_font: HFONT = GetStockObject(DEFAULT_GUI_FONT);

        let wnd_class = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfn_wnd_proc: edit_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: null_mut(),
            h_icon: null_mut(),
            h_cursor: null_mut(),
            h_br_background: 16 as *mut c_void, // COLOR_BTNFACE + 1
            lpsz_menu_name: null_mut(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wnd_class);

        let win_w = 420;
        let win_h = 310;
        let screen_w = GetSystemMetrics(0);
        let screen_h = GetSystemMetrics(1);
        let pos_x = (screen_w - win_w) / 2;
        let pos_y = (screen_h - win_h) / 2;

        let title = to_wide("BatteryHub - Sửa thông tin thiết bị ngoại vi");
        let hwnd_edit = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            pos_x,
            pos_y,
            win_w,
            win_h,
            h_parent,
            null_mut(),
            null_mut(),
            null_mut(),
        );

        if hwnd_edit.is_null() {
            return;
        }
        HWND_EDIT_WINDOW = hwnd_edit;

        let make_ctrl = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: usize| -> HWND {
            let w_class = to_wide(class);
            let w_text = to_wide(text);
            let h_ctrl = CreateWindowExW(
                0,
                w_class.as_ptr(),
                w_text.as_ptr(),
                WS_VISIBLE | WS_CHILD | style,
                x,
                y,
                w,
                h,
                hwnd_edit,
                id as *mut c_void,
                null_mut(),
                null_mut(),
            );
            if !h_font.is_null() {
                SendMessageW(h_ctrl, WM_SETFONT, h_font as usize, 1);
            }
            h_ctrl
        };

        make_ctrl("STATIC", "Chọn thiết bị cần sửa:", 0, 20, 20, 150, 20, 0);
        H_EDIT_COMBO_SEL = make_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 170, 18, 215, 140, ID_EDIT_COMBO_SELECT);

        make_ctrl("STATIC", "Tên hiển thị tùy chỉnh:", 0, 20, 65, 150, 20, 0);
        H_EDIT_TXT_NAME = make_ctrl("EDIT", "", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL, 170, 63, 215, 24, ID_EDIT_TXT_NAME);

        make_ctrl("STATIC", "Phân loại ngoại vi:", 0, 20, 110, 150, 20, 0);
        H_EDIT_COMBO_KIND = make_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 170, 108, 215, 140, ID_EDIT_COMBO_KIND);
        SendMessageW(H_EDIT_COMBO_KIND, CB_ADDSTRING, 0, to_wide("Chuột (Mouse)").as_ptr() as isize);
        SendMessageW(H_EDIT_COMBO_KIND, CB_ADDSTRING, 0, to_wide("Tai nghe (Headset)").as_ptr() as isize);
        SendMessageW(H_EDIT_COMBO_KIND, CB_ADDSTRING, 0, to_wide("Bàn phím (Keyboard)").as_ptr() as isize);
        SendMessageW(H_EDIT_COMBO_KIND, CB_ADDSTRING, 0, to_wide("Tay cầm (Gamepad)").as_ptr() as isize);

        make_ctrl("STATIC", "Kiểu kết nối:", 0, 20, 155, 150, 20, 0);
        H_EDIT_COMBO_CONN = make_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 170, 153, 215, 140, ID_EDIT_COMBO_CONN);
        SendMessageW(H_EDIT_COMBO_CONN, CB_ADDSTRING, 0, to_wide("Có dây (USB)").as_ptr() as isize);
        SendMessageW(H_EDIT_COMBO_CONN, CB_ADDSTRING, 0, to_wide("Dongle 2.4G").as_ptr() as isize);
        SendMessageW(H_EDIT_COMBO_CONN, CB_ADDSTRING, 0, to_wide("Bluetooth").as_ptr() as isize);

        make_ctrl("BUTTON", "Lưu thông tin", BS_DEFPUSHBUTTON | WS_TABSTOP, 170, 215, 110, 32, ID_EDIT_BTN_SAVE);
        make_ctrl("BUTTON", "Đóng", BS_PUSHBUTTON | WS_TABSTOP, 290, 215, 95, 32, ID_EDIT_BTN_CANCEL);

        // Nạp danh sách thiết bị vào Combobox
        let cache = QUEUE_DEVICES_CACHE.lock().unwrap();
        SendMessageW(H_EDIT_COMBO_SEL, CB_RESETCONTENT, 0, 0);
        for dev in cache.iter() {
            let label = format!("{} [{}]", dev.name, dev.id);
            SendMessageW(H_EDIT_COMBO_SEL, CB_ADDSTRING, 0, to_wide(&label).as_ptr() as isize);
        }

        if !cache.is_empty() {
            SendMessageW(H_EDIT_COMBO_SEL, CB_SETCURSEL, 0, 0);
            let first = &cache[0];
            SetWindowTextW(H_EDIT_TXT_NAME, to_wide(&first.name).as_ptr());
            let kind_idx = match first.kind {
                DeviceKind::Mouse => 0,
                DeviceKind::Headset => 1,
                DeviceKind::Keyboard => 2,
                DeviceKind::Gamepad => 3,
            };
            SendMessageW(H_EDIT_COMBO_KIND, CB_SETCURSEL, kind_idx, 0);
            let conn_idx = match first.connection_type {
                Some(crate::types::ConnectionType::Wired) => 0,
                Some(crate::types::ConnectionType::Dongle24G) => 1,
                Some(crate::types::ConnectionType::Bluetooth) => 2,
                None => 1,
            };
            SendMessageW(H_EDIT_COMBO_CONN, CB_SETCURSEL, conn_idx, 0);
        }

        ShowWindow(hwnd_edit, 1);
        UpdateWindow(hwnd_edit);
        SetForegroundWindow(hwnd_edit);
    }
}

// ─── Main Settings Window Procedure ──────────────────────────────────────────

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;

            // Xử lý bật/tắt (thêm/gỡ) hàng chờ hiển thị cho từng slot thiết bị
            if id >= ID_CHK_DEV_BASE && id < ID_CHK_DEV_BASE + MAX_QUEUE_SLOTS {
                let slot = id - ID_CHK_DEV_BASE;
                let hwnd_chk = H_CHK_QUEUE[slot];
                let is_checked = SendMessageW(hwnd_chk, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;

                let target_id = {
                    let cache = QUEUE_DEVICES_CACHE.lock().unwrap();
                    cache.get(slot).map(|d| d.id.clone())
                };

                if let Some(dev_id) = target_id {
                    let mut cfg = AppConfig::load();
                    cfg.set_device_enabled(&dev_id, is_checked);
                    cfg.save();

                    // Quét lại ngay lập tức để cập nhật icon Taskbar tức thời
                    std::thread::spawn(move || {
                        let devs = scan_peripherals();
                        update_device_labels(&devs);
                    });
                }
            } else if id == ID_BTN_REFRESH_NOW {
                // Tích hợp quét nhận diện thiết bị mới và làm mới toàn bộ hàng chờ
                std::thread::spawn(move || {
                    let devs = scan_peripherals();
                    update_device_labels(&devs);
                });
            } else if id == ID_BTN_EDIT_DEVICE {
                open_edit_device_window(hwnd);
            } else if id == ID_BTN_SAVE {
                let autostart = SendMessageW(H_CHK_AUTOSTART, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                let low_bat = SendMessageW(H_CHK_LOW_BAT, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                let hide_disc = SendMessageW(H_CHK_HIDE_DISC, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;

                let cur_sel = SendMessageW(H_COMBO_INTERVAL, CB_GETCURSEL, 0, 0);
                let poll_interval = match cur_sel {
                    0 => 15,
                    1 => 30,
                    2 => 60,
                    3 => 300,
                    _ => 60,
                };

                let mut cfg = AppConfig::load();
                cfg.autostart = autostart;
                cfg.low_battery_warning = low_bat;
                cfg.hide_disconnected = hide_disc;
                cfg.poll_interval_secs = poll_interval;
                cfg.save();

                set_autostart(autostart, None);

                let msg_text = to_wide("Cài đặt BatteryHub đã được lưu thành công!\nCác thay đổi sẽ được áp dụng ngay lập tức.");
                let msg_title = to_wide("BatteryHub");
                MessageBoxW(hwnd, msg_text.as_ptr(), msg_title.as_ptr(), 0x00000040);
                DestroyWindow(hwnd);
            } else if id == ID_BTN_CLOSE {
                DestroyWindow(hwnd);
            } else if id == ID_BTN_OPEN_DIR {
                let dir = get_config_dir();
                let wide_dir = to_wide(&dir.to_string_lossy());
                let wide_explore = to_wide("explore");
                ShellExecuteW(hwnd, wide_explore.as_ptr(), wide_dir.as_ptr(), null_mut(), null_mut(), 1);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_WINDOW_REFRESH {
                std::thread::spawn(move || {
                    let devs = scan_peripherals();
                    update_device_labels(&devs);
                });
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_WINDOW_REFRESH);
            HWND_ACTIVE_SETTINGS = null_mut();
            for i in 0..MAX_QUEUE_SLOTS {
                H_CHK_QUEUE[i] = null_mut();
            }
            if STANDALONE_MODE {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn open_settings_window(_device_status_summary: Option<&str>) -> HWND {
    unsafe {
        if !HWND_ACTIVE_SETTINGS.is_null() && IsWindow(HWND_ACTIVE_SETTINGS) != 0 {
            std::thread::spawn(move || {
                let devs = scan_peripherals();
                update_device_labels(&devs);
            });
            ShowWindow(HWND_ACTIVE_SETTINGS, 9); // SW_RESTORE
            SetForegroundWindow(HWND_ACTIVE_SETTINGS);
            return HWND_ACTIVE_SETTINGS;
        }

        let class_name = to_wide("BatteryHubSettingsWnd");
        let h_font: HFONT = GetStockObject(DEFAULT_GUI_FONT);
        let h_icon_32 = get_app_icon(32);
        let h_icon_16 = get_app_icon(16);

        let wnd_class = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfn_wnd_proc: settings_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: null_mut(),
            h_icon: h_icon_32,
            h_cursor: null_mut(),
            h_br_background: 16 as *mut c_void, // COLOR_BTNFACE + 1
            lpsz_menu_name: null_mut(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: h_icon_16,
        };

        RegisterClassExW(&wnd_class);

        let win_w = 520;
        let win_h = 600;
        let screen_w = GetSystemMetrics(0);
        let screen_h = GetSystemMetrics(1);
        let pos_x = (screen_w - win_w) / 2;
        let pos_y = (screen_h - win_h) / 2;

        let title = to_wide("BatteryHub - Hàng chờ hiển thị & Quản lý ngoại vi");
        let hwnd_main = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            pos_x,
            pos_y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );

        if hwnd_main.is_null() {
            return null_mut();
        }

        HWND_ACTIVE_SETTINGS = hwnd_main;

        if !h_icon_32.is_null() {
            SendMessageW(hwnd_main, WM_SETICON, 1, h_icon_32 as isize);
        }
        if !h_icon_16.is_null() {
            SendMessageW(hwnd_main, WM_SETICON, 0, h_icon_16 as isize);
        }

        let cfg = AppConfig::load();
        let autostart_active = is_autostart_enabled() || cfg.autostart;

        let make_ctrl = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: usize| -> HWND {
            let w_class = to_wide(class);
            let w_text = to_wide(text);
            let h_ctrl = CreateWindowExW(
                0,
                w_class.as_ptr(),
                w_text.as_ptr(),
                WS_VISIBLE | WS_CHILD | style,
                x,
                y,
                w,
                h,
                hwnd_main,
                id as *mut c_void,
                null_mut(),
                null_mut(),
            );
            if !h_font.is_null() {
                SendMessageW(h_ctrl, WM_SETFONT, h_font as usize, 1);
            }
            h_ctrl
        };

        // 1. Groupbox: Hàng chờ hiển thị (Display Queue)
        let h_grp1 = make_ctrl("BUTTON", "Hàng chờ hiển thị ngoại vi (Tick để hiển thị trên Taskbar / Bỏ tick để gỡ)", BS_GROUPBOX, 15, 10, 475, 270, 0);

        // Tạo sẵn các slot checkbox hàng chờ (Chuột -> Tai nghe -> Bàn phím -> Tay cầm)
        for i in 0..MAX_QUEUE_SLOTS {
            let y = 32 + (i as i32 * 28);
            H_CHK_QUEUE[i] = make_ctrl("BUTTON", "Đang quét thiết bị...", BS_AUTOCHECKBOX | WS_TABSTOP, 28, y, 315, 24, ID_CHK_DEV_BASE + i);
            ShowWindow(H_CHK_QUEUE[i], 0);
        }

        // Nút Quét lại nằm ở góc trên bên phải
        make_ctrl("BUTTON", "🔄 Quét lại", BS_PUSHBUTTON | WS_TABSTOP, 350, 32, 125, 42, ID_BTN_REFRESH_NOW);

        // Nút Sửa thông tin thiết bị (Yêu cầu 5)
        make_ctrl("BUTTON", "✏ Sửa thông tin", BS_PUSHBUTTON | WS_TABSTOP, 350, 82, 125, 34, ID_BTN_EDIT_DEVICE);

        // 2. Groupbox: Tùy chọn hoạt động
        let h_grp2 = make_ctrl("BUTTON", "Tùy chọn hoạt động", BS_GROUPBOX, 15, 290, 475, 125, 0);

        H_CHK_AUTOSTART = make_ctrl("BUTTON", "Khởi động cùng Windows (Run on startup)", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 315, 440, 22, ID_CHK_AUTOSTART);
        SendMessageW(H_CHK_AUTOSTART, BM_SETCHECK, if autostart_active { BST_CHECKED } else { BST_UNCHECKED }, 0);

        H_CHK_LOW_BAT = make_ctrl("BUTTON", "Cảnh báo thông báo Toast khi pin < 20%", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 343, 440, 22, ID_CHK_LOW_BAT);
        SendMessageW(H_CHK_LOW_BAT, BM_SETCHECK, if cfg.low_battery_warning { BST_CHECKED } else { BST_UNCHECKED }, 0);

        H_CHK_HIDE_DISC = make_ctrl("BUTTON", "Ẩn icon khay hệ thống khi không có thiết bị kết nối", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 371, 440, 22, ID_CHK_HIDE_DISC);
        SendMessageW(H_CHK_HIDE_DISC, BM_SETCHECK, if cfg.hide_disconnected { BST_CHECKED } else { BST_UNCHECKED }, 0);

        // 3. Chu kỳ quét pin nền
        make_ctrl("STATIC", "Chu kỳ quét pin nền:", 0, 20, 430, 180, 20, 0);
        H_COMBO_INTERVAL = make_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 200, 428, 290, 120, ID_COMBO_INTERVAL);

        let opt1 = to_wide("15 giây (Nhanh)");
        let opt2 = to_wide("30 giây");
        let opt3 = to_wide("60 giây (Khuyên dùng - tiết kiệm RAM/CPU)");
        let opt4 = to_wide("5 phút (Tiết kiệm nhất)");
        SendMessageW(H_COMBO_INTERVAL, CB_ADDSTRING, 0, opt1.as_ptr() as isize);
        SendMessageW(H_COMBO_INTERVAL, CB_ADDSTRING, 0, opt2.as_ptr() as isize);
        SendMessageW(H_COMBO_INTERVAL, CB_ADDSTRING, 0, opt3.as_ptr() as isize);
        SendMessageW(H_COMBO_INTERVAL, CB_ADDSTRING, 0, opt4.as_ptr() as isize);

        let sel_idx = match cfg.poll_interval_secs {
            0..=15 => 0,
            16..=30 => 1,
            31..=60 => 2,
            _ => 3,
        };
        SendMessageW(H_COMBO_INTERVAL, CB_SETCURSEL, sel_idx, 0);

        // 4. Buttons ở dưới
        make_ctrl("BUTTON", "Thư mục cấu hình", BS_PUSHBUTTON | WS_TABSTOP, 15, 480, 140, 32, ID_BTN_OPEN_DIR);
        make_ctrl("BUTTON", "Lưu cài đặt", BS_DEFPUSHBUTTON | WS_TABSTOP, 260, 480, 105, 32, ID_BTN_SAVE);
        make_ctrl("BUTTON", "Đóng (Ẩn)", BS_PUSHBUTTON | WS_TABSTOP, 375, 480, 105, 32, ID_BTN_CLOSE);

        SetWindowPos(h_grp1, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        SetWindowPos(h_grp2, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);

        std::thread::spawn(move || {
            let devs = scan_peripherals();
            update_device_labels(&devs);
        });

        SetTimer(hwnd_main, TIMER_WINDOW_REFRESH, 4000, null_mut());

        ShowWindow(hwnd_main, 1);
        UpdateWindow(hwnd_main);
        SetForegroundWindow(hwnd_main);

        hwnd_main
    }
}

pub fn show_settings_window(device_status_summary: Option<&str>) {
    unsafe {
        STANDALONE_MODE = true;
        let hwnd_main = open_settings_window(device_status_summary);
        if hwnd_main.is_null() {
            return;
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
