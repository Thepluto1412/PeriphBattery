use std::ffi::c_void;
use std::ptr::null_mut;

type HKEY = *mut c_void;
type LSTATUS = i32;

const HKEY_CURRENT_USER: HKEY = 0x80000001usize as HKEY;
const KEY_READ: u32 = 0x20019;
const KEY_WRITE: u32 = 0x20006;
const REG_SZ: u32 = 1;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        h_key: HKEY,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut HKEY,
    ) -> LSTATUS;

    fn RegSetValueExW(
        h_key: HKEY,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> LSTATUS;

    fn RegDeleteValueW(h_key: HKEY, lp_value_name: *const u16) -> LSTATUS;

    fn RegQueryValueExW(
        h_key: HKEY,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> LSTATUS;

    fn RegCloseKey(h_key: HKEY) -> LSTATUS;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VALUE_NAME: &str = "BatteryHub";

pub fn is_autostart_enabled() -> bool {
    let wide_key = to_wide(RUN_KEY_PATH);
    let wide_val = to_wide(APP_VALUE_NAME);

    let mut h_key: HKEY = null_mut();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide_key.as_ptr(),
            0,
            KEY_READ,
            &mut h_key,
        )
    };

    if res != 0 || h_key.is_null() {
        return false;
    }

    let mut val_type = 0u32;
    let mut data_size = 0u32;
    let query_res = unsafe {
        RegQueryValueExW(
            h_key,
            wide_val.as_ptr(),
            null_mut(),
            &mut val_type,
            null_mut(),
            &mut data_size,
        )
    };

    unsafe { RegCloseKey(h_key) };
    query_res == 0 && data_size > 0
}

pub fn set_autostart(enable: bool, exe_path: Option<&str>) -> bool {
    let wide_key = to_wide(RUN_KEY_PATH);
    let wide_val = to_wide(APP_VALUE_NAME);

    let mut h_key: HKEY = null_mut();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide_key.as_ptr(),
            0,
            KEY_WRITE,
            &mut h_key,
        )
    };

    if res != 0 || h_key.is_null() {
        return false;
    }

    let success = if enable {
        let path = match exe_path {
            Some(p) => p.to_string(),
            None => match std::env::current_exe() {
                Ok(p) => format!("\"{}\"", p.to_string_lossy()),
                Err(_) => return false,
            },
        };
        let wide_data = to_wide(&path);
        let byte_len = (wide_data.len() * 2) as u32;
        let set_res = unsafe {
            RegSetValueExW(
                h_key,
                wide_val.as_ptr(),
                0,
                REG_SZ,
                wide_data.as_ptr() as *const u8,
                byte_len,
            )
        };
        set_res == 0
    } else {
        let del_res = unsafe { RegDeleteValueW(h_key, wide_val.as_ptr()) };
        del_res == 0 || del_res == 2
    };

    unsafe { RegCloseKey(h_key) };
    success
}
