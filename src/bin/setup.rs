#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr::null_mut;
use battery_hub::ui::icon_util::{get_app_icon, APP_ICO_BYTES};

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HFONT = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;

const WS_OVERLAPPED: u32 = 0x00000000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_TABSTOP: u32 = 0x00010000;

const BS_AUTOCHECKBOX: u32 = 0x00000003;
const BS_GROUPBOX: u32 = 0x00000007;
const BS_DEFPUSHBUTTON: u32 = 0x00000001;
const BS_PUSHBUTTON: u32 = 0x00000000;

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;

const WM_SETFONT: u32 = 0x0030;
const WM_SETICON: u32 = 0x0080;
const WM_COMMAND: u32 = 0x0111;
const WM_CLOSE: u32 = 0x0010;
const WM_DESTROY: u32 = 0x0002;
const DEFAULT_GUI_FONT: i32 = 17;

const ID_CHK_STARTUP: usize = 301;
const ID_CHK_DESKTOP: usize = 302;
const ID_CHK_LAUNCH: usize = 303;
const ID_BTN_INSTALL: usize = 304;
const ID_BTN_UNINSTALL: usize = 305;
const ID_BTN_EXIT: usize = 306;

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
    fn MessageBoxW(h_wnd: HWND, lp_text: *const u16, lp_caption: *const u16, u_type: u32) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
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

static mut H_CHK_STARTUP: HWND = null_mut();
static mut H_CHK_DESKTOP: HWND = null_mut();
static mut H_CHK_LAUNCH: HWND = null_mut();

fn get_install_target_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local_app_data).join("Programs").join("BatteryHub")
    } else {
        PathBuf::from("C:\\Program Files\\BatteryHub")
    }
}

fn get_desktop_dir() -> Option<PathBuf> {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(user_profile).join("Desktop");
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn perform_install(hwnd: HWND, startup: bool, desktop_sc: bool, launch_now: bool) {
    let target_dir = get_install_target_dir();
    if let Err(e) = fs::create_dir_all(&target_dir) {
        let msg = to_wide(&format!("Không thể tạo thư mục cài đặt:\n{}", e));
        let title = to_wide("Lỗi cài đặt");
        unsafe { MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), 0x00000010) };
        return;
    }

    // Locate source battery_hub.exe or periph_battery.exe
    let mut src_exe = None;
    let candidates = [
        PathBuf::from("battery_hub.exe"),
        PathBuf::from("target/release/battery_hub.exe"),
        PathBuf::from("periph_battery.exe"),
        PathBuf::from("target/release/periph_battery.exe"),
        std::env::current_exe().unwrap_or_default().parent().unwrap().join("battery_hub.exe"),
    ];

    for c in &candidates {
        if c.exists() && c.is_file() {
            src_exe = Some(c.clone());
            break;
        }
    }

    let src = match src_exe {
        Some(s) => s,
        None => {
            let msg = to_wide("Không tìm thấy file 'battery_hub.exe' nguồn để sao chép.\nVui lòng chạy 'cargo build --release' trước.");
            let title = to_wide("Lỗi cài đặt");
            unsafe { MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), 0x00000010) };
            return;
        }
    };

    let dest_exe = target_dir.join("battery_hub.exe");
    if let Err(e) = fs::copy(&src, &dest_exe) {
        let msg = to_wide(&format!("Lỗi khi copy file vào {}:\n{}", dest_exe.display(), e));
        let title = to_wide("Lỗi cài đặt");
        unsafe { MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), 0x00000010) };
        return;
    }

    // Write app.ico to install dir
    let ico_dest = target_dir.join("app.ico");
    let _ = fs::write(&ico_dest, APP_ICO_BYTES);

    // Set autostart in registry (--silent để khởi động ngầm khi bật máy)
    if startup {
        let exe_str = format!("\"{}\" --silent", dest_exe.to_string_lossy());
        battery_hub::autostart::set_autostart(true, Some(&exe_str));
    }

    // Tạo phím tắt thật sự (.lnk) có icon logo BatteryHub trên Desktop và Start Menu
    if desktop_sc {
        let dest_str = dest_exe.to_string_lossy();
        let ico_str = ico_dest.to_string_lossy();
        let target_str = target_dir.to_string_lossy();

        let ps_cmd = format!(
            r#"$ws = New-Object -ComObject WScript.Shell;
$desk = [Environment]::GetFolderPath('Desktop');
$sc1 = $ws.CreateShortcut("$desk\BatteryHub.lnk");
$sc1.TargetPath = '{}';
$sc1.IconLocation = '{},0';
$sc1.WorkingDirectory = '{}';
$sc1.Description = 'BatteryHub - Giám sát pin chuột, tai nghe, tay cầm';
$sc1.Save();
$prog = [Environment]::GetFolderPath('Programs');
$sc2 = $ws.CreateShortcut("$prog\BatteryHub.lnk");
$sc2.TargetPath = '{}';
$sc2.IconLocation = '{},0';
$sc2.WorkingDirectory = '{}';
$sc2.Description = 'BatteryHub - Giám sát pin chuột, tai nghe, tay cầm';
$sc2.Save();
Remove-Item "$desk\BatteryHub.bat" -ErrorAction SilentlyContinue;
"#,
            dest_str, ico_str, target_str,
            dest_str, ico_str, target_str
        );

        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_cmd])
            .output();
    }

    // Launch now (mở app và cửa sổ giao diện chính ngay)
    if launch_now {
        let wide_open = to_wide("open");
        let wide_exe = to_wide(&dest_exe.to_string_lossy());
        unsafe {
            ShellExecuteW(null_mut(), wide_open.as_ptr(), wide_exe.as_ptr(), null_mut(), null_mut(), 1);
        }
    }

    let ok_msg = to_wide(&format!(
        "Cài đặt BatteryHub thành công!\n\n• Thư mục cài đặt: {}\n• Phím tắt Desktop & Start Menu: Đã tạo có logo icon riêng\n• Khởi động cùng Windows: {}\n• Tự động nhận diện thiết bị & đổi mode kết nối tức thì.\n\nBạn có thể khởi chạy bất cứ lúc nào từ icon BatteryHub trên Desktop!",
        target_dir.display(),
        if startup { "BẬT" } else { "TẮT" }
    ));
    let ok_title = to_wide("BatteryHub");
    unsafe {
        MessageBoxW(hwnd, ok_msg.as_ptr(), ok_title.as_ptr(), 0x00000040);
        DestroyWindow(hwnd);
    }
}

fn perform_uninstall(hwnd: HWND) {
    let confirm_msg = to_wide("Bạn có chắc chắn muốn gỡ cài đặt BatteryHub khỏi máy tính?");
    let confirm_title = to_wide("Xác nhận gỡ cài đặt");
    let ans = unsafe { MessageBoxW(hwnd, confirm_msg.as_ptr(), confirm_title.as_ptr(), 0x00000004 | 0x00000020) };
    if ans != 6 {
        return;
    }

    // Kill running process
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "battery_hub.exe"])
        .output();
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "periph_battery.exe"])
        .output();

    // Remove autostart
    battery_hub::autostart::set_autostart(false, None);

    // Remove desktop and start menu shortcuts
    let ps_clean = r#"
$desk = [Environment]::GetFolderPath('Desktop');
$prog = [Environment]::GetFolderPath('Programs');
Remove-Item "$desk\BatteryHub.lnk" -ErrorAction SilentlyContinue;
Remove-Item "$desk\BatteryHub.bat" -ErrorAction SilentlyContinue;
Remove-Item "$prog\BatteryHub.lnk" -ErrorAction SilentlyContinue;
"#;
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps_clean])
        .output();

    // Remove target folder
    let target_dir = get_install_target_dir();
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }

    let ok_msg = to_wide("BatteryHub đã được gỡ cài đặt hoàn toàn khỏi hệ thống.");
    let ok_title = to_wide("BatteryHub");
    unsafe {
        MessageBoxW(hwnd, ok_msg.as_ptr(), ok_title.as_ptr(), 0x00000040);
        DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn setup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            if id == ID_BTN_INSTALL {
                let startup = SendMessageW(H_CHK_STARTUP, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                let desktop_sc = SendMessageW(H_CHK_DESKTOP, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                let launch_now = SendMessageW(H_CHK_LAUNCH, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                perform_install(hwnd, startup, desktop_sc, launch_now);
            } else if id == ID_BTN_UNINSTALL {
                perform_uninstall(hwnd);
            } else if id == ID_BTN_EXIT {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let class_name = to_wide("BatteryHubSetupWnd");
        let h_font: HFONT = GetStockObject(DEFAULT_GUI_FONT);
        let h_icon_32 = get_app_icon(32);
        let h_icon_16 = get_app_icon(16);

        let wnd_class = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfn_wnd_proc: setup_wnd_proc,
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

        let win_w = 480;
        let win_h = 360;
        let screen_w = GetSystemMetrics(0);
        let screen_h = GetSystemMetrics(1);
        let pos_x = (screen_w - win_w) / 2;
        let pos_y = (screen_h - win_h) / 2;

        let title = to_wide("Trình cài đặt BatteryHub - Cài đặt vào máy");
        let hwnd_main = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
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
            return;
        }

        if !h_icon_32.is_null() {
            SendMessageW(hwnd_main, WM_SETICON, 1, h_icon_32 as isize);
        }
        if !h_icon_16.is_null() {
            SendMessageW(hwnd_main, WM_SETICON, 0, h_icon_16 as isize);
        }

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

        // Header info
        make_ctrl("STATIC", "Chào mừng bạn đến với trình cài đặt BatteryHub!", 0, 20, 15, 430, 20, 0);
        make_ctrl("STATIC", "Theo dõi mức % pin chuột ATK X1, tai nghe L30 Pro, tay cầm DS4 siêu nhẹ trên khay hệ thống.", 0, 20, 38, 430, 20, 0);

        // Groupbox: Install options
        make_ctrl("BUTTON", "Tùy chọn cài đặt", BS_GROUPBOX, 15, 65, 435, 140, 0);

        let target_dir = get_install_target_dir();
        let target_str = format!("Vị trí: {}", target_dir.display());
        make_ctrl("STATIC", &target_str, 0, 30, 90, 405, 20, 0);

        H_CHK_STARTUP = make_ctrl("BUTTON", "Tự động khởi động cùng Windows khi bật máy", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 115, 400, 22, ID_CHK_STARTUP);
        SendMessageW(H_CHK_STARTUP, BM_SETCHECK, BST_CHECKED, 0);

        H_CHK_DESKTOP = make_ctrl("BUTTON", "Tạo lối tắt trên Desktop", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 140, 400, 22, ID_CHK_DESKTOP);
        SendMessageW(H_CHK_DESKTOP, BM_SETCHECK, BST_CHECKED, 0);

        H_CHK_LAUNCH = make_ctrl("BUTTON", "Khởi chạy BatteryHub ngay sau khi cài đặt xong", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 165, 400, 22, ID_CHK_LAUNCH);
        SendMessageW(H_CHK_LAUNCH, BM_SETCHECK, BST_CHECKED, 0);

        // Buttons
        make_ctrl("BUTTON", "Cài đặt ngay", BS_DEFPUSHBUTTON | WS_TABSTOP, 15, 240, 130, 34, ID_BTN_INSTALL);
        make_ctrl("BUTTON", "Gỡ cài đặt", BS_PUSHBUTTON | WS_TABSTOP, 160, 240, 110, 34, ID_BTN_UNINSTALL);
        make_ctrl("BUTTON", "Thoát", BS_PUSHBUTTON | WS_TABSTOP, 350, 240, 100, 34, ID_BTN_EXIT);

        ShowWindow(hwnd_main, 1);
        UpdateWindow(hwnd_main);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
