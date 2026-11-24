// src/protocols/bt_battery.rs
// Pure Win32 Bluetooth battery reader via SetupAPI DEVPKEY & Bluetooth APIs
// Zero external crates; dynamically loads setupapi.dll and bthprops.cpl / bluetoothapis.dll

use std::ffi::c_void;
use std::ptr::{null, null_mut};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DEVPROPKEY {
    pub fmtid: GUID,
    pub pid: u32,
}

pub const GUID_DEVCLASS_BLUETOOTH: GUID = GUID {
    data1: 0xE0CBF06C,
    data2: 0xCD8B,
    data3: 0x4647,
    data4: [0xBB, 0x8A, 0x26, 0x3B, 0x43, 0xF0, 0xF9, 0x74],
};

// Known Windows battery property: {104EA319-6EE2-4701-BD47-8DDBF425BBE5} pid 2 (Byte, 0-100)
pub const DEVPKEY_DEVICE_BATTERY_LEVEL: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0x104EA319,
        data2: 0x6EE2,
        data3: 0x4701,
        data4: [0xBD, 0x47, 0x8D, 0xDB, 0xF4, 0x25, 0xBB, 0xE5],
    },
    pid: 2,
};

// Connected state property: {83DA6326-97A6-4088-9453-A1923F573B29} pid 15 (Boolean)
pub const DEVPKEY_DEVICE_IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0x83DA6326,
        data2: 0x97A6,
        data3: 0x4088,
        data4: [0x94, 0x53, 0xA1, 0x92, 0x3F, 0x57, 0x3B, 0x29],
    },
    pid: 15,
};

// DevNode Status: {4340A4C5-C768-432A-B67B-7A763D5D0E07} pid 10 (UInt32)
pub const DEVPKEY_DEVICE_DEVNODE_STATUS: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0x4340A4C5,
        data2: 0xC768,
        data3: 0x432A,
        data4: [0xB6, 0x7B, 0x7A, 0x76, 0x3D, 0x5D, 0x0E, 0x07],
    },
    pid: 10,
};

// Parent MAC / Address string: {2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} pid 1
pub const DEVPKEY_BLUETOOTH_PARENT_ADDR: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0x2BD67D8B,
        data2: 0x8BEB,
        data3: 0x48D5,
        data4: [0x87, 0xE0, 0x6C, 0xDA, 0x34, 0x28, 0x04, 0x0A],
    },
    pid: 1,
};

pub const DEVPKEY_DEVICE_FRIENDLY_NAME: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    },
    pid: 14,
};

pub const DEVPKEY_DEVICE_DEVICE_DESC: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    },
    pid: 2,
};

type HANDLE = *mut c_void;
type HDEVINFO = *mut c_void;
type BOOL = i32;
type HMODULE = *mut c_void;
type FARPROC = *mut c_void;

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const DIGCF_PRESENT: u32 = 0x00000002;
const DIGCF_ALLCLASSES: u32 = 0x00000004;

#[repr(C)]
struct SYSTEMTIME {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

#[repr(C)]
struct BLUETOOTH_DEVICE_SEARCH_PARAMS {
    pub dw_size: u32,
    pub f_return_authenticated: BOOL,
    pub f_return_remembered: BOOL,
    pub f_return_unknown: BOOL,
    pub f_return_connected: BOOL,
    pub f_issue_inquiry: BOOL,
    pub c_timeout_multiplier: u8,
    pub h_radio: HANDLE,
}

#[repr(C)]
struct BLUETOOTH_DEVICE_INFO {
    pub dw_size: u32,
    pub address: u64,
    pub ul_class_of_device: u32,
    pub f_connected: BOOL,
    pub f_remembered: BOOL,
    pub f_authenticated: BOOL,
    pub st_last_seen: SYSTEMTIME,
    pub st_last_used: SYSTEMTIME,
    pub sz_name: [u16; 248],
}

#[repr(C)]
struct SP_DEVINFO_DATA {
    pub cb_size: u32,
    pub class_guid: GUID,
    pub dev_inst: u32,
    pub reserved: usize,
}

type FnSetupDiGetClassDevsW = unsafe extern "system" fn(
    class_guid: *const GUID,
    enumerator: *const u16,
    hwnd_parent: *mut c_void,
    flags: u32,
) -> HDEVINFO;

type FnSetupDiEnumDeviceInfo = unsafe extern "system" fn(
    device_info_set: HDEVINFO,
    member_index: u32,
    device_info_data: *mut SP_DEVINFO_DATA,
) -> BOOL;

type FnSetupDiGetDeviceInstanceIdW = unsafe extern "system" fn(
    device_info_set: HDEVINFO,
    device_info_data: *mut SP_DEVINFO_DATA,
    device_instance_id: *mut u16,
    device_instance_id_size: u32,
    required_size: *mut u32,
) -> BOOL;

type FnSetupDiGetDevicePropertyW = unsafe extern "system" fn(
    device_info_set: HDEVINFO,
    device_info_data: *const SP_DEVINFO_DATA,
    property_key: *const DEVPROPKEY,
    property_type: *mut u32,
    property_buffer: *mut u8,
    property_buffer_size: u32,
    required_size: *mut u32,
    flags: u32,
) -> BOOL;

type FnSetupDiDestroyDeviceInfoList = unsafe extern "system" fn(
    device_info_set: HDEVINFO,
) -> BOOL;

type FnBluetoothFindFirstDevice = unsafe extern "system" fn(
    search_params: *const BLUETOOTH_DEVICE_SEARCH_PARAMS,
    device_info: *mut BLUETOOTH_DEVICE_INFO,
) -> HANDLE;

type FnBluetoothFindNextDevice = unsafe extern "system" fn(
    h_find: HANDLE,
    device_info: *mut BLUETOOTH_DEVICE_INFO,
) -> BOOL;

type FnBluetoothFindDeviceClose = unsafe extern "system" fn(h_find: HANDLE) -> BOOL;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const u8) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> FARPROC;
}

struct SetupApi {
    get_class_devs: FnSetupDiGetClassDevsW,
    enum_device_info: FnSetupDiEnumDeviceInfo,
    get_device_instance_id: FnSetupDiGetDeviceInstanceIdW,
    get_device_property: Option<FnSetupDiGetDevicePropertyW>,
    destroy_device_info_list: FnSetupDiDestroyDeviceInfoList,
}

struct BthApi {
    find_first: FnBluetoothFindFirstDevice,
    find_next: FnBluetoothFindNextDevice,
    find_close: FnBluetoothFindDeviceClose,
}

unsafe fn load_setupapi() -> Option<SetupApi> {
    let lib = LoadLibraryA(b"setupapi.dll\0".as_ptr());
    if lib.is_null() {
        return None;
    }
    let p_prop = GetProcAddress(lib, b"SetupDiGetDevicePropertyW\0".as_ptr());
    Some(SetupApi {
        get_class_devs: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetClassDevsW\0".as_ptr())),
        enum_device_info: std::mem::transmute(GetProcAddress(lib, b"SetupDiEnumDeviceInfo\0".as_ptr())),
        get_device_instance_id: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetDeviceInstanceIdW\0".as_ptr())),
        get_device_property: if !p_prop.is_null() { Some(std::mem::transmute(p_prop)) } else { None },
        destroy_device_info_list: std::mem::transmute(GetProcAddress(lib, b"SetupDiDestroyDeviceInfoList\0".as_ptr())),
    })
}

unsafe fn load_bth() -> Option<BthApi> {
    let mut lib = LoadLibraryA(b"bthprops.cpl\0".as_ptr());
    if lib.is_null() {
        lib = LoadLibraryA(b"bluetoothapis.dll\0".as_ptr());
    }
    if lib.is_null() {
        return None;
    }
    let p_first = GetProcAddress(lib, b"BluetoothFindFirstDevice\0".as_ptr());
    let p_next = GetProcAddress(lib, b"BluetoothFindNextDevice\0".as_ptr());
    let p_close = GetProcAddress(lib, b"BluetoothFindDeviceClose\0".as_ptr());
    if p_first.is_null() || p_next.is_null() || p_close.is_null() {
        return None;
    }
    Some(BthApi {
        find_first: std::mem::transmute(p_first),
        find_next: std::mem::transmute(p_next),
        find_close: std::mem::transmute(p_close),
    })
}

fn utf16_slice_to_string(slice: &[u16]) -> String {
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len]).trim().to_string()
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_prop_byte(
    get_prop: &FnSetupDiGetDevicePropertyW,
    dev_info: HDEVINFO,
    devinfo_data: &SP_DEVINFO_DATA,
    prop_key: &DEVPROPKEY,
) -> Option<u8> {
    let mut prop_type = 0u32;
    let mut req_sz = 0u32;
    unsafe {
        get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, null_mut(), 0, &mut req_sz, 0);
    }
    if req_sz == 0 { return None; }
    let mut buf = vec![0u8; req_sz as usize];
    if unsafe { get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 && !buf.is_empty() {
        Some(buf[0])
    } else {
        None
    }
}

fn get_prop_bool(
    get_prop: &FnSetupDiGetDevicePropertyW,
    dev_info: HDEVINFO,
    devinfo_data: &SP_DEVINFO_DATA,
    prop_key: &DEVPROPKEY,
) -> Option<bool> {
    let mut prop_type = 0u32;
    let mut req_sz = 0u32;
    unsafe {
        get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, null_mut(), 0, &mut req_sz, 0);
    }
    if req_sz == 0 { return None; }
    let mut buf = vec![0u8; req_sz as usize];
    if unsafe { get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 && !buf.is_empty() {
        Some(buf[0] != 0)
    } else {
        None
    }
}

fn get_prop_str(
    get_prop: &FnSetupDiGetDevicePropertyW,
    dev_info: HDEVINFO,
    devinfo_data: &SP_DEVINFO_DATA,
    prop_key: &DEVPROPKEY,
) -> Option<String> {
    let mut prop_type = 0u32;
    let mut req_sz = 0u32;
    unsafe {
        get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, null_mut(), 0, &mut req_sz, 0);
    }
    if req_sz == 0 { return None; }
    let mut buf = vec![0u8; req_sz as usize];
    if unsafe { get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 {
        let u16_slice: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let s = utf16_slice_to_string(&u16_slice);
        if !s.is_empty() { Some(s) } else { None }
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct BtDeviceInfo {
    pub name: String,
    pub mac: String,
    pub is_connected: bool,
    pub battery_percent: Option<u8>,
}

/// Quét toàn bộ thiết bị Bluetooth và đọc pin tương ứng từ DevNodes
pub fn scan_bluetooth_devices() -> Vec<BtDeviceInfo> {
    let mut devices = Vec::new();

    // 1. Quét danh sách thiết bị Bluetooth đã kết nối / ghép nối qua BluetoothFindFirstDevice
    if let Some(bth) = unsafe { load_bth() } {
        let search_params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dw_size: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            f_return_authenticated: 1,
            f_return_remembered: 1,
            f_return_unknown: 0,
            f_return_connected: 1,
            f_issue_inquiry: 0,
            c_timeout_multiplier: 1,
            h_radio: null_mut(),
        };

        let mut bth_info: BLUETOOTH_DEVICE_INFO = unsafe { std::mem::zeroed() };
        bth_info.dw_size = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;

        let h_find = unsafe { (bth.find_first)(&search_params, &mut bth_info) };
        if !h_find.is_null() && h_find != INVALID_HANDLE_VALUE {
            loop {
                let name = utf16_slice_to_string(&bth_info.sz_name);
                let raw_addr = bth_info.address;
                let b = raw_addr.to_be_bytes();
                let mac = format!("{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}", b[2], b[3], b[4], b[5], b[6], b[7]);
                let is_connected = bth_info.f_connected != 0;

                devices.push(BtDeviceInfo {
                    name,
                    mac,
                    is_connected,
                    battery_percent: None,
                });

                bth_info = unsafe { std::mem::zeroed() };
                bth_info.dw_size = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
                if unsafe { (bth.find_next)(h_find, &mut bth_info) } == 0 {
                    break;
                }
            }
            unsafe { (bth.find_close)(h_find) };
        }
    }

    // 2. Quét DevNodes thuộc Bluetooth Class và BTHENUM để tìm DEVPKEY_DEVICE_BATTERY_LEVEL
    if let Some(setup) = unsafe { load_setupapi() } {
        if let Some(ref get_prop) = setup.get_device_property {
            // Quét 2 enumerator/class quan trọng
            let targets = [
                (Some(&GUID_DEVCLASS_BLUETOOTH), None::<&str>),
                (None, Some("BTHENUM")),
            ];

            for (class_guid_opt, enum_str_opt) in targets {
                let dev_info = unsafe {
                    if let Some(cg) = class_guid_opt {
                        // Bỏ DIGCF_PRESENT để liệt kê cả các node đã ghép nối / lưu trong DevNode
                        (setup.get_class_devs)(cg, null(), null_mut(), 0)
                    } else if let Some(es) = enum_str_opt {
                        let w_enum = to_wide(es);
                        (setup.get_class_devs)(null(), w_enum.as_ptr(), null_mut(), DIGCF_ALLCLASSES)
                    } else {
                        INVALID_HANDLE_VALUE
                    }
                };

                if dev_info == INVALID_HANDLE_VALUE || dev_info.is_null() {
                    continue;
                }

                let mut index = 0u32;
                loop {
                    let mut devinfo_data = SP_DEVINFO_DATA {
                        cb_size: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                        class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
                        dev_inst: 0,
                        reserved: 0,
                    };

                    if unsafe { (setup.enum_device_info)(dev_info, index, &mut devinfo_data) } == 0 {
                        break;
                    }
                    index += 1;

                    // Kiểm tra xem node có pin không
                    let bat = get_prop_byte(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_BATTERY_LEVEL);
                    if let Some(bat_val) = bat {
                        if bat_val <= 100 {
                            // Lấy thông tin nhận diện node
                            let mut inst_buf = vec![0u16; 512];
                            let mut inst_len = 0u32;
                            unsafe {
                                (setup.get_device_instance_id)(
                                    dev_info,
                                    &mut devinfo_data,
                                    inst_buf.as_mut_ptr(),
                                    inst_buf.len() as u32,
                                    &mut inst_len,
                                )
                            };
                            let instance_id = utf16_slice_to_string(&inst_buf);
                            let friendly_name = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_FRIENDLY_NAME)
                                .unwrap_or_default();
                            let parent_mac = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_BLUETOOTH_PARENT_ADDR)
                                .unwrap_or_default();
                            let is_conn_prop = get_prop_bool(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_IS_CONNECTED);

                            // Tìm trong danh sách `devices` để ghép cặp theo MAC hoặc Name
                            let mut matched = false;
                            for d in devices.iter_mut() {
                                let mac_matches = (!parent_mac.is_empty() && d.mac.eq_ignore_ascii_case(&parent_mac))
                                    || (!instance_id.is_empty() && instance_id.to_uppercase().contains(&d.mac.to_uppercase()));
                                let name_matches = !d.name.is_empty()
                                    && (friendly_name.to_uppercase().contains(&d.name.to_uppercase())
                                        || d.name.to_uppercase().contains(&friendly_name.to_uppercase()));

                                if mac_matches || name_matches {
                                    d.battery_percent = Some(bat_val);
                                    matched = true;
                                    break;
                                }
                            }

                            // Nếu chưa có trong `devices` (ví dụ BluetoothFindFirstDevice không liệt kê được vì quyền sandbox),
                            // nhưng DevNode có pin và đang có mặt (DIGCF_PRESENT)
                            if !matched {
                                let dev_name = if !friendly_name.is_empty() {
                                    friendly_name.clone()
                                } else {
                                    instance_id.clone()
                                };
                                let is_active = is_conn_prop.unwrap_or(false);
                                devices.push(BtDeviceInfo {
                                    name: dev_name,
                                    mac: parent_mac,
                                    is_connected: is_active,
                                    battery_percent: Some(bat_val),
                                });
                            }
                        }
                    }
                }

                unsafe { (setup.destroy_device_info_list)(dev_info) };
            }
        }
    }

    devices
}

/// Tìm kiếm phần trăm pin của thiết bị Bluetooth theo từ khóa tên hoặc MAC
pub fn find_bluetooth_battery(
    devices: &[BtDeviceInfo],
    name_patterns: &[&str],
    mac_filter: Option<&str>,
) -> Option<(u8, bool, String)> {
    for d in devices {
        // Chỉ chấp nhận thiết bị đang kết nối
        if !d.is_connected {
            continue;
        }

        let d_name_upper = d.name.to_uppercase();
        let name_matched = name_patterns.iter().any(|&p| d_name_upper.contains(&p.to_uppercase()));
        let mac_matched = mac_filter.map_or(false, |m| d.mac.eq_ignore_ascii_case(m));

        if name_matched || mac_matched {
            if let Some(pct) = d.battery_percent {
                return Some((pct, false, d.name.clone()));
            }
        }
    }
    None
}

/// Tìm mức pin gần nhất đã lưu trong Windows DevNode (kể cả khi ngắt kết nối Bluetooth)
pub fn find_cached_bluetooth_battery(
    devices: &[BtDeviceInfo],
    name_patterns: &[&str],
    mac_filter: Option<&str>,
) -> Option<u8> {
    for d in devices {
        let d_name_upper = d.name.to_uppercase();
        let name_matched = name_patterns.iter().any(|&p| d_name_upper.contains(&p.to_uppercase()));
        let mac_matched = mac_filter.map_or(false, |m| d.mac.eq_ignore_ascii_case(m));

        if name_matched || mac_matched {
            if let Some(pct) = d.battery_percent {
                return Some(pct);
            }
        }
    }
    None
}
