use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Mutex;
use crate::autostart::{is_autostart_enabled, set_autostart};
use crate::config::{get_config_dir, AppConfig, CustomDeviceEntry};
use crate::protocols::{scan_peripherals, DiscoveredPeripheral, ScannedDevice};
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

const BS_AUTOCHECKBOX: u32 = 0x00000003;
const BS_GROUPBOX: u32 = 0x00000007;
const BS_DEFPUSHBUTTON: u32 = 0x00000001;
const BS_PUSHBUTTON: u32 = 0x00000000;

const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;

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
const DEFAULT_GUI_FONT: i32 = 17;

const TIMER_WINDOW_REFRESH: usize = 7001;

const ID_BTN_REFRESH_NOW: usize = 199;
const ID_CHK_AUTOSTART: usize = 201;
const ID_CHK_LOW_BAT: usize = 202;
const ID_CHK_HIDE_DISC: usize = 203;
const ID_COMBO_INTERVAL: usize = 204;
const ID_BTN_SAVE: usize = 205;
const ID_BTN_CLOSE: usize = 206;
const ID_BTN_OPEN_DIR: usize = 207;

// IDs điều khiển hàng chờ hiển thị (Display Queue)
const ID_CHK_DEV_ATK_X1: usize = 301;
const ID_CHK_DEV_L30_PRO: usize = 302;
const ID_CHK_DEV_DS4: usize = 303;
const ID_CHK_DEV_KB: usize = 304;
const ID_BTN_ADD_DEV_1: usize = 311;
const ID_BTN_ADD_DEV_2: usize = 312;
const ID_BTN_REMOVE_CUSTOM: usize = 313;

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

static mut H_CHK_DEV_ATK_X1: HWND = null_mut();
static mut H_CHK_DEV_L30_PRO: HWND = null_mut();
static mut H_CHK_DEV_DS4: HWND = null_mut();
static mut H_CHK_DEV_KB: HWND = null_mut();

static mut H_STATIC_NEW_DEV_1: HWND = null_mut();
static mut H_BTN_ADD_DEV_1: HWND = null_mut();
static mut H_STATIC_NEW_DEV_2: HWND = null_mut();
static mut H_BTN_ADD_DEV_2: HWND = null_mut();

static mut H_STATIC_CUSTOM_DEV: HWND = null_mut();
static mut H_BTN_REMOVE_CUSTOM: HWND = null_mut();

static mut H_CHK_AUTOSTART: HWND = null_mut();
static mut H_CHK_LOW_BAT: HWND = null_mut();
static mut H_CHK_HIDE_DISC: HWND = null_mut();
static mut H_COMBO_INTERVAL: HWND = null_mut();
static mut HWND_ACTIVE_SETTINGS: HWND = null_mut();
static mut STANDALONE_MODE: bool = false;

static DISCOVERED_CACHE: Mutex<Vec<DiscoveredPeripheral>> = Mutex::new(Vec::new());

fn update_device_labels(devices: &[ScannedDevice]) {
    unsafe {
        let cfg = AppConfig::load();

        for d in devices {
            let (target_hwnd, dev_name, prefix) = if d.name.contains("Chuột") {
                (H_CHK_DEV_ATK_X1, "Chuột ATK X1", "🐭 Chuột ATK X1:")
            } else if d.name.contains("Tai nghe") {
                (H_CHK_DEV_L30_PRO, "Tai nghe L30 Pro", "🎧 Tai nghe L30 Pro:")
            } else if d.name.contains("Tay cầm") {
                (H_CHK_DEV_DS4, "Tay cầm DualShock 4", "🎮 Tay cầm DS4:")
            } else if d.name.contains("Bàn phím") {
                (H_CHK_DEV_KB, "Bàn phím", "⌨ Bàn phím:")
            } else {
                (null_mut(), "", "")
            };

            if !target_hwnd.is_null() && IsWindow(target_hwnd) != 0 {
                let status = if !d.is_enabled {
                    " (Đã gỡ khỏi hàng chờ)"
                } else {
                    ""
                };
                let text = format!("{} {}{}", prefix, d.status_text, status);
                let w = to_wide(&text);
                SetWindowTextW(target_hwnd, w.as_ptr());

                let check = if cfg.is_device_enabled(dev_name) { BST_CHECKED } else { BST_UNCHECKED };
                SendMessageW(target_hwnd, BM_SETCHECK, check, 0);
            }
        }

        // Cập nhật danh sách thiết bị mới phát hiện
        let new_devs = crate::protocols::scan_discovered_new_devices();
        {
            let mut cache = DISCOVERED_CACHE.lock().unwrap();
            *cache = new_devs.clone();
        }

        // Thiết bị mới #1
        if !H_STATIC_NEW_DEV_1.is_null() && IsWindow(H_STATIC_NEW_DEV_1) != 0 {
            if let Some(d1) = new_devs.get(0) {
                let text = format!("• {} ({}) - {}", d1.model, d1.vendor, d1.connection);
                SetWindowTextW(H_STATIC_NEW_DEV_1, to_wide(&text).as_ptr());
                ShowWindow(H_STATIC_NEW_DEV_1, 1);
                if !H_BTN_ADD_DEV_1.is_null() && IsWindow(H_BTN_ADD_DEV_1) != 0 {
                    ShowWindow(H_BTN_ADD_DEV_1, 1);
                }
            } else {
                SetWindowTextW(H_STATIC_NEW_DEV_1, to_wide("• Không có thiết bị mới cần ghép nối").as_ptr());
                if !H_BTN_ADD_DEV_1.is_null() && IsWindow(H_BTN_ADD_DEV_1) != 0 {
                    ShowWindow(H_BTN_ADD_DEV_1, 0);
                }
            }
        }

        // Thiết bị mới #2
        if !H_STATIC_NEW_DEV_2.is_null() && IsWindow(H_STATIC_NEW_DEV_2) != 0 {
            if let Some(d2) = new_devs.get(1) {
                let text = format!("• {} ({}) - {}", d2.model, d2.vendor, d2.connection);
                SetWindowTextW(H_STATIC_NEW_DEV_2, to_wide(&text).as_ptr());
                ShowWindow(H_STATIC_NEW_DEV_2, 1);
                if !H_BTN_ADD_DEV_2.is_null() && IsWindow(H_BTN_ADD_DEV_2) != 0 {
                    ShowWindow(H_BTN_ADD_DEV_2, 1);
                }
            } else {
                ShowWindow(H_STATIC_NEW_DEV_2, 0);
                if !H_BTN_ADD_DEV_2.is_null() && IsWindow(H_BTN_ADD_DEV_2) != 0 {
                    ShowWindow(H_BTN_ADD_DEV_2, 0);
                }
            }
        }

        // Cập nhật thiết bị custom đã thêm
        if !H_STATIC_CUSTOM_DEV.is_null() && IsWindow(H_STATIC_CUSTOM_DEV) != 0 {
            if let Some(custom) = cfg.custom_devices.first() {
                let text = format!("✓ Đã thêm: {} [{}]", custom.name, custom.connection);
                SetWindowTextW(H_STATIC_CUSTOM_DEV, to_wide(&text).as_ptr());
                ShowWindow(H_STATIC_CUSTOM_DEV, 1);
                if !H_BTN_REMOVE_CUSTOM.is_null() && IsWindow(H_BTN_REMOVE_CUSTOM) != 0 {
                    ShowWindow(H_BTN_REMOVE_CUSTOM, 1);
                }
            } else {
                ShowWindow(H_STATIC_CUSTOM_DEV, 0);
                if !H_BTN_REMOVE_CUSTOM.is_null() && IsWindow(H_BTN_REMOVE_CUSTOM) != 0 {
                    ShowWindow(H_BTN_REMOVE_CUSTOM, 0);
                }
            }
        }
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;

            // Xử lý bật/tắt (thêm/gỡ) hàng chờ hiển thị cho từng thiết bị
            if id == ID_CHK_DEV_ATK_X1 || id == ID_CHK_DEV_L30_PRO || id == ID_CHK_DEV_DS4 || id == ID_CHK_DEV_KB {
                let (target_hwnd, dev_name) = match id {
                    ID_CHK_DEV_ATK_X1 => (H_CHK_DEV_ATK_X1, "Chuột ATK X1"),
                    ID_CHK_DEV_L30_PRO => (H_CHK_DEV_L30_PRO, "Tai nghe L30 Pro"),
                    ID_CHK_DEV_DS4 => (H_CHK_DEV_DS4, "Tay cầm DualShock 4"),
                    _ => (H_CHK_DEV_KB, "Bàn phím"),
                };
                let is_checked = SendMessageW(target_hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                let mut cfg = AppConfig::load();
                cfg.set_device_enabled(dev_name, is_checked);
                cfg.save();

                // Quét lại ngay để cập nhật tray icon tức thời
                std::thread::spawn(move || {
                    let devs = scan_peripherals();
                    update_device_labels(&devs);
                });
            } else if id == ID_BTN_ADD_DEV_1 || id == ID_BTN_ADD_DEV_2 {
                let idx = if id == ID_BTN_ADD_DEV_1 { 0 } else { 1 };
                let target = {
                    let cache = DISCOVERED_CACHE.lock().unwrap();
                    cache.get(idx).cloned()
                };

                if let Some(dev) = target {
                    let (vid, pid) = dev.vid_pid.unwrap_or((0, 0));
                    let entry = CustomDeviceEntry {
                        id: format!("{:04X}_{:04X}", vid, pid),
                        name: dev.model.clone(),
                        kind: format!("{:?}", dev.kind),
                        vid,
                        pid,
                        connection: format!("{}", dev.connection),
                        enabled: true,
                    };
                    let mut cfg = AppConfig::load();
                    cfg.add_custom_device(entry);
                    cfg.save();

                    let msg_text = to_wide(&format!("Đã thêm thành công '{}' vào hàng chờ hiển thị!\nIcon thiết bị sẽ xuất hiện trên Taskbar.", dev.model));
                    let msg_title = to_wide("BatteryHub - Thêm thiết bị");
                    MessageBoxW(hwnd, msg_text.as_ptr(), msg_title.as_ptr(), 0x00000040);

                    std::thread::spawn(move || {
                        let devs = scan_peripherals();
                        update_device_labels(&devs);
                    });
                }
            } else if id == ID_BTN_REMOVE_CUSTOM {
                let mut cfg = AppConfig::load();
                if let Some(first) = cfg.custom_devices.first().cloned() {
                    cfg.remove_custom_device(&first.id);
                    cfg.save();

                    let msg_text = to_wide(&format!("Đã gỡ thiết bị '{}' xuống khỏi hàng chờ hiển thị.", first.name));
                    let msg_title = to_wide("BatteryHub - Gỡ thiết bị");
                    MessageBoxW(hwnd, msg_text.as_ptr(), msg_title.as_ptr(), 0x00000040);

                    std::thread::spawn(move || {
                        let devs = scan_peripherals();
                        update_device_labels(&devs);
                    });
                }
            } else if id == ID_BTN_REFRESH_NOW {
                std::thread::spawn(move || {
                    let devs = scan_peripherals();
                    update_device_labels(&devs);
                });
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
            H_CHK_DEV_ATK_X1 = null_mut();
            H_CHK_DEV_L30_PRO = null_mut();
            H_CHK_DEV_DS4 = null_mut();
            H_CHK_DEV_KB = null_mut();
            H_STATIC_NEW_DEV_1 = null_mut();
            H_BTN_ADD_DEV_1 = null_mut();
            H_STATIC_NEW_DEV_2 = null_mut();
            H_BTN_ADD_DEV_2 = null_mut();
            H_STATIC_CUSTOM_DEV = null_mut();
            H_BTN_REMOVE_CUSTOM = null_mut();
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

        let win_w = 500;
        let win_h = 560;
        let screen_w = GetSystemMetrics(0);
        let screen_h = GetSystemMetrics(1);
        let pos_x = (screen_w - win_w) / 2;
        let pos_y = (screen_h - win_h) / 2;

        let title = to_wide("BatteryHub - Bảng điều khiển & Hàng chờ hiển thị");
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

        // 1. Groupbox: Hàng chờ hiển thị & Pin ngoại vi
        let h_grp1 = make_ctrl("BUTTON", "Hàng chờ hiển thị & Pin ngoại vi (Tick để hiển thị / Bỏ tick để gỡ)", BS_GROUPBOX, 15, 10, 455, 225, 0);

        H_CHK_DEV_ATK_X1 = make_ctrl("BUTTON", "🐭 Chuột ATK X1: Đang đọc...", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 32, 280, 22, ID_CHK_DEV_ATK_X1);
        H_CHK_DEV_L30_PRO = make_ctrl("BUTTON", "🎧 Tai nghe L30 Pro: Đang đọc...", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 56, 280, 22, ID_CHK_DEV_L30_PRO);
        H_CHK_DEV_DS4 = make_ctrl("BUTTON", "🎮 Tay cầm DS4: Đang đọc...", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 80, 280, 22, ID_CHK_DEV_DS4);
        H_CHK_DEV_KB = make_ctrl("BUTTON", "⌨ Bàn phím: Đang đọc...", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 104, 280, 22, ID_CHK_DEV_KB);

        // Nút Quét lại nằm bên phải
        make_ctrl("BUTTON", "🔄 Quét lại", BS_PUSHBUTTON | WS_TABSTOP, 330, 42, 120, 42, ID_BTN_REFRESH_NOW);

        // Nhãn phân cách & nhận diện thiết bị mới
        make_ctrl("STATIC", "✨ Nhận diện thiết bị mới (Cắm ngoài):", 0, 30, 132, 400, 18, 0);

        H_STATIC_NEW_DEV_1 = make_ctrl("STATIC", "• Đang quét thiết bị mới...", 0, 30, 154, 275, 20, 0);
        H_BTN_ADD_DEV_1 = make_ctrl("BUTTON", "➕ Thêm vào hàng chờ", BS_PUSHBUTTON | WS_TABSTOP, 315, 150, 140, 25, ID_BTN_ADD_DEV_1);

        H_STATIC_NEW_DEV_2 = make_ctrl("STATIC", "• ...", 0, 30, 182, 275, 20, 0);
        H_BTN_ADD_DEV_2 = make_ctrl("BUTTON", "➕ Thêm vào hàng chờ", BS_PUSHBUTTON | WS_TABSTOP, 315, 178, 140, 25, ID_BTN_ADD_DEV_2);

        H_STATIC_CUSTOM_DEV = make_ctrl("STATIC", "✓ Đã thêm thiết bị tùy chỉnh", 0, 30, 204, 300, 20, 0);
        H_BTN_REMOVE_CUSTOM = make_ctrl("BUTTON", "❌ Gỡ xuống", BS_PUSHBUTTON | WS_TABSTOP, 345, 202, 110, 25, ID_BTN_REMOVE_CUSTOM);

        // 2. Groupbox: Tùy chọn hoạt động & khởi động
        let h_grp2 = make_ctrl("BUTTON", "Tùy chọn hoạt động", BS_GROUPBOX, 15, 245, 455, 125, 0);

        H_CHK_AUTOSTART = make_ctrl("BUTTON", "Khởi động cùng Windows (Run on startup)", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 270, 420, 22, ID_CHK_AUTOSTART);
        SendMessageW(H_CHK_AUTOSTART, BM_SETCHECK, if autostart_active { BST_CHECKED } else { BST_UNCHECKED }, 0);

        H_CHK_LOW_BAT = make_ctrl("BUTTON", "Cảnh báo thông báo Toast khi pin < 20%", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 298, 420, 22, ID_CHK_LOW_BAT);
        SendMessageW(H_CHK_LOW_BAT, BM_SETCHECK, if cfg.low_battery_warning { BST_CHECKED } else { BST_UNCHECKED }, 0);

        H_CHK_HIDE_DISC = make_ctrl("BUTTON", "Ẩn icon khay hệ thống khi không có thiết bị kết nối", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 326, 420, 22, ID_CHK_HIDE_DISC);
        SendMessageW(H_CHK_HIDE_DISC, BM_SETCHECK, if cfg.hide_disconnected { BST_CHECKED } else { BST_UNCHECKED }, 0);

        // 3. Chu kỳ quét pin nền
        make_ctrl("STATIC", "Chu kỳ quét pin nền:", 0, 20, 385, 180, 20, 0);
        H_COMBO_INTERVAL = make_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 200, 383, 270, 120, ID_COMBO_INTERVAL);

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
        make_ctrl("BUTTON", "Thư mục cấu hình", BS_PUSHBUTTON | WS_TABSTOP, 15, 435, 140, 32, ID_BTN_OPEN_DIR);
        make_ctrl("BUTTON", "Lưu cài đặt", BS_DEFPUSHBUTTON | WS_TABSTOP, 240, 435, 105, 32, ID_BTN_SAVE);
        make_ctrl("BUTTON", "Đóng (Ẩn)", BS_PUSHBUTTON | WS_TABSTOP, 355, 435, 105, 32, ID_BTN_CLOSE);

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
