use std::env;
use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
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

// Bluetooth Class GUID: {E0CBF06C-CD8B-4647-BB8A-263B43F0F974}
pub const GUID_DEVCLASS_BLUETOOTH: GUID = GUID {
    data1: 0xE0CBF06C,
    data2: 0xCD8B,
    data3: 0x4647,
    data4: [0xBB, 0x8A, 0x26, 0x3B, 0x43, 0xF0, 0xF9, 0x74],
};

// Known battery property: {104EA319-6EE2-4701-BD47-8DDBF425BBE5} pid 2 (Byte, 0-100)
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

// DevNodeStatus: {4340A4C5-C768-432A-B67B-7A763D5D0E07} pid 10 (UInt32)
pub const DEVPKEY_DEVICE_DEVNODE_STATUS: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0x4340A4C5,
        data2: 0xC768,
        data3: 0x432A,
        data4: [0xB6, 0x7B, 0x7A, 0x76, 0x3D, 0x5D, 0x0E, 0x07],
    },
    pid: 10,
};

// Standard device properties
pub const DEVPKEY_DEVICE_DEVICE_DESC: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    },
    pid: 2,
};

pub const DEVPKEY_DEVICE_HARDWARE_IDS: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    },
    pid: 3,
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

pub const DEVPKEY_DEVICE_MANUFACTURER: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID {
        data1: 0xA45C254E,
        data2: 0xDF1C,
        data3: 0x4EFD,
        data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
    },
    pid: 13,
};

#[repr(C)]
struct HIDD_ATTRIBUTES {
    pub size: u32,
    pub vendor_id: u16,
    pub product_id: u16,
    pub version_number: u16,
}

#[repr(C)]
struct HIDP_CAPS {
    pub usage: u16,
    pub usage_page: u16,
    pub input_report_byte_length: u16,
    pub output_report_byte_length: u16,
    pub feature_report_byte_length: u16,
    pub reserved: [u16; 17],
    pub number_link_collection_nodes: u16,
    pub number_input_button_caps: u16,
    pub number_input_value_caps: u16,
    pub number_input_data_indices: u16,
    pub number_output_button_caps: u16,
    pub number_output_value_caps: u16,
    pub number_output_data_indices: u16,
    pub number_feature_button_caps: u16,
    pub number_feature_value_caps: u16,
    pub number_feature_data_indices: u16,
}

#[repr(C)]
struct SP_DEVICE_INTERFACE_DATA {
    pub cb_size: u32,
    pub interface_class_guid: GUID,
    pub flags: u32,
    pub reserved: usize,
}

#[repr(C)]
struct SP_DEVINFO_DATA {
    pub cb_size: u32,
    pub class_guid: GUID,
    pub dev_inst: u32,
    pub reserved: usize,
}

#[repr(C)]
struct BLUETOOTH_DEVICE_SEARCH_PARAMS {
    pub dw_size: u32,
    pub f_return_authenticated: i32,
    pub f_return_remembered: i32,
    pub f_return_unknown: i32,
    pub f_return_connected: i32,
    pub f_issue_inquiry: i32,
    pub c_timeout_multiplier: u8,
    pub h_radio: *mut c_void,
}

#[repr(C)]
struct SYSTEMTIME {
    pub w_year: u16,
    pub w_month: u16,
    pub w_day_of_week: u16,
    pub w_day: u16,
    pub w_hour: u16,
    pub w_minute: u16,
    pub w_second: u16,
    pub w_milliseconds: u16,
}

#[repr(C)]
struct BLUETOOTH_DEVICE_INFO {
    pub dw_size: u32,
    pub address: u64,
    pub ul_class_of_device: u32,
    pub f_connected: i32,
    pub f_remembered: i32,
    pub f_authenticated: i32,
    pub st_last_seen: SYSTEMTIME,
    pub st_last_used: SYSTEMTIME,
    pub sz_name: [u16; 248],
}

type HANDLE = *mut c_void;
type HDEVINFO = *mut c_void;
type HMODULE = *mut c_void;
type FARPROC = *mut c_void;
type BOOL = i32;
type NTSTATUS = i32;

#[repr(C)]
struct OVERLAPPED {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    h_event: HANDLE,
}

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const DIGCF_PRESENT: u32 = 0x00000002;
const DIGCF_ALLCLASSES: u32 = 0x00000004;
const DIGCF_DEVICEINTERFACE: u32 = 0x00000010;
const GENERIC_READ: u32 = 0x80000000;
const GENERIC_WRITE: u32 = 0x40000000;
const FILE_SHARE_READ: u32 = 0x00000001;
const FILE_SHARE_WRITE: u32 = 0x00000002;
const OPEN_EXISTING: u32 = 3;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const u8) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> FARPROC;
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: *mut c_void,
    ) -> HANDLE;
    fn CloseHandle(handle: HANDLE) -> BOOL;
    fn GetLastError() -> u32;
    fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    fn WriteFile(
        file: HANDLE,
        buffer: *const u8,
        number_of_bytes_to_write: u32,
        number_of_bytes_written: *mut u32,
        overlapped: *mut OVERLAPPED,
    ) -> BOOL;
    fn ReadFile(
        file: HANDLE,
        buffer: *mut u8,
        number_of_bytes_to_read: u32,
        number_of_bytes_read: *mut u32,
        overlapped: *mut OVERLAPPED,
    ) -> BOOL;
    fn CreateEventW(
        security_attributes: *mut c_void,
        manual_reset: BOOL,
        initial_state: BOOL,
        name: *const u16,
    ) -> HANDLE;
    fn WaitForSingleObject(handle: HANDLE, milliseconds: u32) -> u32;
    fn GetOverlappedResult(
        file: HANDLE,
        overlapped: *mut OVERLAPPED,
        number_of_bytes_transferred: *mut u32,
        wait: BOOL,
    ) -> BOOL;
    fn CancelIo(file: HANDLE) -> BOOL;
}

// Dynamic function pointers
type FnHidD_GetHidGuid = unsafe extern "system" fn(guid: *mut GUID);
type FnHidD_GetAttributes = unsafe extern "system" fn(hid_device_object: HANDLE, attributes: *mut HIDD_ATTRIBUTES) -> u8;
type FnHidD_GetPreparsedData = unsafe extern "system" fn(hid_device_object: HANDLE, preparsed_data: *mut *mut c_void) -> u8;
type FnHidD_FreePreparsedData = unsafe extern "system" fn(preparsed_data: *mut c_void) -> u8;
type FnHidP_GetCaps = unsafe extern "system" fn(preparsed_data: *mut c_void, capabilities: *mut HIDP_CAPS) -> NTSTATUS;
type FnHidD_GetProductString = unsafe extern "system" fn(hid_device_object: HANDLE, buffer: *mut u16, buffer_length: u32) -> u8;
type FnHidD_GetManufacturerString = unsafe extern "system" fn(hid_device_object: HANDLE, buffer: *mut u16, buffer_length: u32) -> u8;
type FnHidD_GetSerialNumberString = unsafe extern "system" fn(hid_device_object: HANDLE, buffer: *mut u16, buffer_length: u32) -> u8;

type FnSetupDiGetClassDevsW = unsafe extern "system" fn(class_guid: *const GUID, enumerator: *const u16, hwnd_parent: *mut c_void, flags: u32) -> HDEVINFO;
type FnSetupDiEnumDeviceInterfaces = unsafe extern "system" fn(device_info_set: HDEVINFO, device_info_data: *mut SP_DEVINFO_DATA, interface_class_guid: *const GUID, member_index: u32, device_interface_data: *mut SP_DEVICE_INTERFACE_DATA) -> BOOL;
type FnSetupDiGetDeviceInterfaceDetailW = unsafe extern "system" fn(device_info_set: HDEVINFO, device_interface_data: *mut SP_DEVICE_INTERFACE_DATA, device_interface_detail_data: *mut u8, device_interface_detail_data_size: u32, required_size: *mut u32, device_info_data: *mut SP_DEVINFO_DATA) -> BOOL;
type FnSetupDiEnumDeviceInfo = unsafe extern "system" fn(device_info_set: HDEVINFO, member_index: u32, device_info_data: *mut SP_DEVINFO_DATA) -> BOOL;
type FnSetupDiGetDeviceInstanceIdW = unsafe extern "system" fn(device_info_set: HDEVINFO, device_info_data: *mut SP_DEVINFO_DATA, device_instance_id: *mut u16, device_instance_id_size: u32, required_size: *mut u32) -> BOOL;
type FnSetupDiGetDevicePropertyW = unsafe extern "system" fn(device_info_set: HDEVINFO, device_info_data: *const SP_DEVINFO_DATA, property_key: *const DEVPROPKEY, property_type: *mut u32, property_buffer: *mut u8, property_buffer_size: u32, required_size: *mut u32, flags: u32) -> BOOL;
type FnSetupDiGetDevicePropertyKeys = unsafe extern "system" fn(device_info_set: HDEVINFO, device_info_data: *const SP_DEVINFO_DATA, property_key_array: *mut DEVPROPKEY, property_key_count: u32, required_property_key_count: *mut u32, flags: u32) -> BOOL;
type FnSetupDiDestroyDeviceInfoList = unsafe extern "system" fn(device_info_set: HDEVINFO) -> BOOL;

type FnBluetoothFindFirstDevice = unsafe extern "system" fn(search_params: *const BLUETOOTH_DEVICE_SEARCH_PARAMS, device_info: *mut BLUETOOTH_DEVICE_INFO) -> HANDLE;
type FnBluetoothFindNextDevice = unsafe extern "system" fn(h_find: HANDLE, device_info: *mut BLUETOOTH_DEVICE_INFO) -> BOOL;
type FnBluetoothFindDeviceClose = unsafe extern "system" fn(h_find: HANDLE) -> BOOL;

struct HidApi {
    get_hid_guid: FnHidD_GetHidGuid,
    get_attributes: FnHidD_GetAttributes,
    get_preparsed_data: FnHidD_GetPreparsedData,
    free_preparsed_data: FnHidD_FreePreparsedData,
    get_caps: FnHidP_GetCaps,
    get_product_string: FnHidD_GetProductString,
    get_manufacturer_string: FnHidD_GetManufacturerString,
    get_serial_number_string: FnHidD_GetSerialNumberString,
}

struct SetupApi {
    get_class_devs: FnSetupDiGetClassDevsW,
    enum_device_interfaces: FnSetupDiEnumDeviceInterfaces,
    get_device_interface_detail: FnSetupDiGetDeviceInterfaceDetailW,
    enum_device_info: FnSetupDiEnumDeviceInfo,
    get_device_instance_id: FnSetupDiGetDeviceInstanceIdW,
    get_device_property: Option<FnSetupDiGetDevicePropertyW>,
    get_device_property_keys: Option<FnSetupDiGetDevicePropertyKeys>,
    destroy_device_info_list: FnSetupDiDestroyDeviceInfoList,
}

struct BthApi {
    find_first: FnBluetoothFindFirstDevice,
    find_next: FnBluetoothFindNextDevice,
    find_close: FnBluetoothFindDeviceClose,
}

unsafe fn load_hid() -> Option<HidApi> {
    let lib = LoadLibraryA(b"hid.dll\0".as_ptr());
    if lib.is_null() {
        return None;
    }
    Some(HidApi {
        get_hid_guid: std::mem::transmute(GetProcAddress(lib, b"HidD_GetHidGuid\0".as_ptr())),
        get_attributes: std::mem::transmute(GetProcAddress(lib, b"HidD_GetAttributes\0".as_ptr())),
        get_preparsed_data: std::mem::transmute(GetProcAddress(lib, b"HidD_GetPreparsedData\0".as_ptr())),
        free_preparsed_data: std::mem::transmute(GetProcAddress(lib, b"HidD_FreePreparsedData\0".as_ptr())),
        get_caps: std::mem::transmute(GetProcAddress(lib, b"HidP_GetCaps\0".as_ptr())),
        get_product_string: std::mem::transmute(GetProcAddress(lib, b"HidD_GetProductString\0".as_ptr())),
        get_manufacturer_string: std::mem::transmute(GetProcAddress(lib, b"HidD_GetManufacturerString\0".as_ptr())),
        get_serial_number_string: std::mem::transmute(GetProcAddress(lib, b"HidD_GetSerialNumberString\0".as_ptr())),
    })
}

unsafe fn load_setupapi() -> Option<SetupApi> {
    let lib = LoadLibraryA(b"setupapi.dll\0".as_ptr());
    if lib.is_null() {
        return None;
    }
    let p_prop = GetProcAddress(lib, b"SetupDiGetDevicePropertyW\0".as_ptr());
    let p_keys = GetProcAddress(lib, b"SetupDiGetDevicePropertyKeys\0".as_ptr());
    Some(SetupApi {
        get_class_devs: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetClassDevsW\0".as_ptr())),
        enum_device_interfaces: std::mem::transmute(GetProcAddress(lib, b"SetupDiEnumDeviceInterfaces\0".as_ptr())),
        get_device_interface_detail: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetDeviceInterfaceDetailW\0".as_ptr())),
        enum_device_info: std::mem::transmute(GetProcAddress(lib, b"SetupDiEnumDeviceInfo\0".as_ptr())),
        get_device_instance_id: std::mem::transmute(GetProcAddress(lib, b"SetupDiGetDeviceInstanceIdW\0".as_ptr())),
        get_device_property: if !p_prop.is_null() { Some(std::mem::transmute(p_prop)) } else { None },
        get_device_property_keys: if !p_keys.is_null() { Some(std::mem::transmute(p_keys)) } else { None },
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

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1, g.data2, g.data3,
        g.data4[0], g.data4[1],
        g.data4[2], g.data4[3], g.data4[4], g.data4[5], g.data4[6], g.data4[7]
    )
}

fn format_prop_value(prop_type: u32, buf: &[u8]) -> String {
    match prop_type {
        // DEVPROP_TYPE_BYTE (0x03)
        0x03 if !buf.is_empty() => format!("Byte: {} (0x{:02X})", buf[0], buf[0]),
        // DEVPROP_TYPE_BOOLEAN (0x11)
        0x11 if !buf.is_empty() => format!("Boolean: {}", if buf[0] != 0 { "TRUE" } else { "FALSE" }),
        // DEVPROP_TYPE_UINT32 (0x07)
        0x07 if buf.len() >= 4 => {
            let val = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
            format!("UInt32: {} (0x{:08X})", val, val)
        }
        // DEVPROP_TYPE_INT32 (0x06)
        0x06 if buf.len() >= 4 => {
            let val = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
            format!("Int32: {}", val)
        }
        // DEVPROP_TYPE_STRING (0x12)
        0x12 => {
            let u16_slice: Vec<u16> = buf
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            format!("String: \"{}\"", utf16_slice_to_string(&u16_slice))
        }
        // DEVPROP_TYPE_STRING_LIST (0x2012)
        0x2012 => {
            let u16_slice: Vec<u16> = buf
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let mut list = Vec::new();
            let mut start = 0;
            for i in 0..u16_slice.len() {
                if u16_slice[i] == 0 {
                    if i > start {
                        list.push(String::from_utf16_lossy(&u16_slice[start..i]));
                    }
                    start = i + 1;
                }
            }
            format!("StringList: {:?}", list)
        }
        // DEVPROP_TYPE_GUID (0x0D)
        0x0D if buf.len() >= 16 => {
            let g = unsafe { *(buf.as_ptr() as *const GUID) };
            format!("GUID: {}", format_guid(&g))
        }
        _ => {
            let hex: Vec<String> = buf.iter().map(|b| format!("{:02X}", b)).collect();
            format!("Type 0x{:04X} [{} bytes]: {}", prop_type, buf.len(), hex.join(" "))
        }
    }
}

fn chrono_like_now() -> String {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        st.w_year, st.w_month, st.w_day, st.w_hour, st.w_minute, st.w_second, st.w_milliseconds
    )
}

// ─── HIDMON subcommand ────────────────────────────────────────────────────────
// Dùng: probe.exe hidmon --vid <VID_HEX> --pid <PID_HEX> [--col <COL>] [--seconds <N>] [--label <LABEL>]
// Ví dụ: probe.exe hidmon --vid 373B --pid 10C9 --col col05 --seconds 10 --label x1_dongle
//
// Chức năng:
//   1) Thử HidD_SetOutputReport với byte [08 04 00...00 49] (17 byte)
//   2) Thử WriteFile với 3 timeout: 80ms, 300ms, 1000ms
//   3) Thử HidD_GetFeature với report ID 0..=32
//   4) Nghe thụ động input reports trong <seconds> giây, in hex kèm ms timestamp
//   5) Thử trên mọi col hoặc col cụ thể nếu --col được chỉ định
//   6) Lưu kết quả vào probe_hidmon_<label>.txt

fn run_hidmon(args: &[String]) {
    // Parse args
    let mut vid: u16 = 0;
    let mut pid: u16 = 0;
    let mut col_filter: Option<String> = None;
    let mut seconds: u64 = 5;
    let mut label = "hidmon".to_string();
    let mut watch = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--vid" if i + 1 < args.len() => {
                vid = u16::from_str_radix(&args[i+1], 16).unwrap_or(0); i += 2;
            }
            "--pid" if i + 1 < args.len() => {
                pid = u16::from_str_radix(&args[i+1], 16).unwrap_or(0); i += 2;
            }
            "--col" if i + 1 < args.len() => {
                col_filter = Some(args[i+1].clone()); i += 2;
            }
            "--seconds" if i + 1 < args.len() => {
                seconds = args[i+1].parse().unwrap_or(5); i += 2;
            }
            "--label" if i + 1 < args.len() => {
                label = args[i+1].clone(); i += 2;
            }
            "--watch" => {
                watch = true; i += 1;
            }
            _ => { i += 1; }
        }
    }

    println!("=== HIDMON VID={:04X} PID={:04X} col={:?} seconds={} ===", vid, pid, col_filter, seconds);
    if vid == 0 || pid == 0 {
        eprintln!("ERROR: --vid và --pid là bắt buộc (hex, không có 0x)");
        return;
    }

    let mut out_str = String::new();
    macro_rules! log {
        ($s:expr) => {{
            println!("{}", $s);
            out_str.push_str(&format!("{}\n", $s));
        }};
        ($fmt:literal, $($arg:expr),*) => {{
            let s = format!($fmt, $($arg),*);
            println!("{}", s);
            out_str.push_str(&format!("{}\n", s));
        }};
    }

    log!("HIDMON VID={:04X} PID={:04X} col={:?} duration={}s label={}",
        vid, pid, col_filter, seconds, label);
    log!("Timestamp: {}", chrono_like_now());
    log!("");

    // Kiểm tra tiến trình ATK Hub / phần mềm hãng
    let atk_running = check_process_running("ATK");
    log!("ATK Hub/software running: {}", if atk_running { "YES (có thể giữ exclusive access)" } else { "NO" });
    log!("");

    // Load hid.dll
    let hid = unsafe { load_hid() };
    if hid.is_none() {
        log!("ERROR: Không load được hid.dll");
        return;
    }
    let hid = hid.unwrap();

    // Load setupapi để enumerate
    let setup = unsafe { load_setupapi() };
    if setup.is_none() {
        log!("ERROR: Không load được setupapi.dll");
        return;
    }
    let setup = setup.unwrap();

    // Enumerate HID để tìm các col của VID/PID
    let mut hid_guid = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
    unsafe { (hid.get_hid_guid)(&mut hid_guid) };

    let dev_info = unsafe {
        (setup.get_class_devs)(&hid_guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    };
    if dev_info == INVALID_HANDLE_VALUE {
        log!("ERROR: SetupDiGetClassDevsW failed: {}", unsafe { GetLastError() });
        return;
    }

    // Tìm tất cả path của VID/PID
    struct ColInfo {
        path: String,
        path_u16: Vec<u16>,
        usage_page: u16,
        usage: u16,
        in_len: u16,
        out_len: u16,
        feat_len: u16,
    }

    let mut cols: Vec<ColInfo> = Vec::new();
    let mut idx = 0u32;
    loop {
        let mut if_data = SP_DEVICE_INTERFACE_DATA {
            cb_size: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            interface_class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            flags: 0, reserved: 0,
        };
        if unsafe { (setup.enum_device_interfaces)(dev_info, null_mut(), &hid_guid, idx, &mut if_data) } == 0 { break; }
        idx += 1;

        let mut req = 0u32;
        let mut di_data = SP_DEVINFO_DATA {
            cb_size: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            dev_inst: 0, reserved: 0,
        };
        unsafe { (setup.get_device_interface_detail)(dev_info, &mut if_data, null_mut(), 0, &mut req, &mut di_data) };
        if req == 0 { continue; }

        let mut buf = vec![0u8; req as usize];
        let header_sz: u32 = if std::mem::size_of::<usize>() == 8 { 8 } else { 5 };
        unsafe { *(buf.as_mut_ptr() as *mut u32) = header_sz; }
        if unsafe { (setup.get_device_interface_detail)(dev_info, &mut if_data, buf.as_mut_ptr(), req, null_mut(), &mut di_data) } == 0 { continue; }

        let path_ptr = unsafe { buf.as_ptr().offset(4) as *const u16 };
        let mut pu16 = Vec::new();
        let mut off = 0;
        loop {
            let ch = unsafe { *path_ptr.offset(off) };
            if ch == 0 { break; }
            pu16.push(ch);
            off += 1;
        }
        let path_str = String::from_utf16_lossy(&pu16);
        pu16.push(0);

        let upper = path_str.to_uppercase();
        let v = upper.find("VID_").and_then(|p| u16::from_str_radix(&upper[p+4..p+8], 16).ok());
        let p = upper.find("PID_").and_then(|p| u16::from_str_radix(&upper[p+4..p+8], 16).ok());
        if v != Some(vid) || p != Some(pid) { continue; }

        // Kiểm tra col filter
        if let Some(ref cf) = col_filter {
            if !upper.contains(&cf.to_uppercase()) { continue; }
        }

        // Mở handle để lấy caps
        let h = unsafe {
            CreateFileW(pu16.as_ptr(), GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE, null_mut(), OPEN_EXISTING, 0, null_mut())
        };
        let (usage_page, usage, in_len, out_len, feat_len) = if h != INVALID_HANDLE_VALUE {
            let mut preparsed: *mut c_void = null_mut();
            let (up, us, il, ol, fl) = if unsafe { (hid.get_preparsed_data)(h, &mut preparsed) } != 0 {
                let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
                if unsafe { (hid.get_caps)(preparsed, &mut caps) } >= 0 {
                    let r = (caps.usage_page, caps.usage,
                             caps.input_report_byte_length,
                             caps.output_report_byte_length,
                             caps.feature_report_byte_length);
                    unsafe { (hid.free_preparsed_data)(preparsed) };
                    r
                } else { (0,0,0,0,0) }
            } else { (0,0,0,0,0) };
            unsafe { CloseHandle(h) };
            (up, us, il, ol, fl)
        } else { (0,0,0,0,0) };

        cols.push(ColInfo { path: path_str, path_u16: pu16, usage_page, usage, in_len, out_len, feat_len });
    }
    unsafe { (setup.destroy_device_info_list)(dev_info) };

    if cols.is_empty() {
        log!("ERROR: Không tìm thấy thiết bị VID={:04X} PID={:04X} (col={:?})", vid, pid, col_filter);
        return;
    }

    log!("Tìm thấy {} interface(s) cho {:04X}:{:04X}", cols.len(), vid, pid);
    log!("");

    // Lệnh pin ATK X1: [08 04 00 00 00 00 00 00 00 00 00 00 00 00 00 00 49]
    const CMD_LEN: usize = 17;
    let mut cmd = [0u8; CMD_LEN];
    cmd[0] = 0x08;
    cmd[1] = 0x04;
    cmd[CMD_LEN - 1] = 0x4Du8.wrapping_sub(0x04); // checksum = 0x49

    for col in &cols {
        log!("━━━ Interface: {} ━━━", col.path);
        log!("  UsagePage=0x{:04X} Usage=0x{:04X} In={}B Out={}B Feat={}B",
            col.usage_page, col.usage, col.in_len, col.out_len, col.feat_len);

        // Mở overlapped handle
        let h = unsafe {
            CreateFileW(col.path_u16.as_ptr(), GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE, null_mut(), OPEN_EXISTING,
                0x40000000, // FILE_FLAG_OVERLAPPED
                null_mut())
        };
        if h == INVALID_HANDLE_VALUE {
            log!("  Open FAILED: Win32={}", unsafe { GetLastError() });
            continue;
        }

        // --- A) HidD_SetOutputReport ---
        log!("  [A] HidD_SetOutputReport cmd={:02X?}", &cmd[..4]);
        let proc_sor = unsafe { GetProcAddress(
            LoadLibraryA(b"hid.dll\0".as_ptr()), b"HidD_SetOutputReport\0".as_ptr()
        ) };
        if proc_sor.is_null() {
            log!("  [A] hid.dll/HidD_SetOutputReport không có");
        } else {
            type FnSOR = unsafe extern "system" fn(*mut c_void, *const c_void, u32) -> u8;
            let f_sor: FnSOR = unsafe { std::mem::transmute(proc_sor) };
            let ok = unsafe { f_sor(h, cmd.as_ptr() as *const c_void, cmd.len() as u32) };
            let err = unsafe { GetLastError() };
            log!("  [A] SetOutputReport -> {} (Win32={})", if ok != 0 { "OK" } else { "FAILED" }, err);
        }

        // --- B) Thử các Report ID từ 0x00 đến 0x20 với buffer khớp out_len ---
        let write_len = if col.out_len > 0 { col.out_len as usize } else { CMD_LEN };
        for rid in 0u8..=16 {
            let mut test_buf = vec![0u8; write_len];
            test_buf[0] = rid;
            let mut written = 0u32;
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            let h_ev = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
            ov.h_event = h_ev;
            let res = unsafe { WriteFile(h, test_buf.as_ptr(), test_buf.len() as u32, &mut written, &mut ov) };
            let err = unsafe { GetLastError() };
            if res != 0 {
                log!("  [B] WriteFile RID=0x{:02X} SUCCESS immediate! ({} bytes)", rid, written);
            } else if err == 997 {
                let wait = unsafe { WaitForSingleObject(h_ev, 100) };
                if wait == 0 {
                    let mut xfer = 0u32;
                    let ok = unsafe { GetOverlappedResult(h, &mut ov, &mut xfer, 0) };
                    log!("  [B] WriteFile RID=0x{:02X} SUCCESS pending! ok={} xfer={}", rid, ok, xfer);
                } else {
                    unsafe { CancelIo(h) };
                }
            } else if err != 87 && err != 1 {
                log!("  [B] WriteFile RID=0x{:02X} error={}", rid, err);
            }
            unsafe { CloseHandle(h_ev) };
        }

        // --- C) Thử HidD_SetFeature cho các RID từ 0x00 đến 0x16 ---
        let proc_sf = unsafe { GetProcAddress(
            LoadLibraryA(b"hid.dll\0".as_ptr()), b"HidD_SetFeature\0".as_ptr()
        ) };
        if !proc_sf.is_null() && col.feat_len > 0 {
            type FnSF = unsafe extern "system" fn(*mut c_void, *const c_void, u32) -> u8;
            let f_sf: FnSF = unsafe { std::mem::transmute(proc_sf) };
            for rid in 0u8..=16 {
                let mut feat_buf = vec![0u8; col.feat_len as usize];
                feat_buf[0] = rid;
                let ok = unsafe { f_sf(h, feat_buf.as_ptr() as *const c_void, feat_buf.len() as u32) };
                let err = unsafe { GetLastError() };
                if ok != 0 {
                    log!("  [C] SetFeature RID=0x{:02X} SUCCESS!", rid);
                } else if err != 87 && err != 1 && err != 31 {
                    log!("  [C] SetFeature RID=0x{:02X} error={}", rid, err);
                }
            }
        }

        // --- C) HidD_GetFeature cho report ID 0..=32 ---
        log!("  [C] Thử HidD_GetFeature ID 0..=32...");
        let proc_gf = unsafe { GetProcAddress(
            LoadLibraryA(b"hid.dll\0".as_ptr()), b"HidD_GetFeature\0".as_ptr()
        ) };
        if !proc_gf.is_null() {
            type FnGF = unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> u8;
            let f_gf: FnGF = unsafe { std::mem::transmute(proc_gf) };
            let feat_size = if col.feat_len > 0 { col.feat_len as usize } else { 64 };
            for rid in 0u8..=32 {
                let mut fbuf = vec![0u8; feat_size];
                fbuf[0] = rid;
                let ok = unsafe { f_gf(h, fbuf.as_mut_ptr() as *mut c_void, fbuf.len() as u32) };
                let err = unsafe { GetLastError() };
                if ok != 0 {
                    let non_zero: Vec<String> = fbuf.iter().map(|b| format!("{:02X}", b)).collect();
                    log!("  [C] GetFeature ID=0x{:02X} OK (sz={}) -> [{}]", rid, fbuf.len(), non_zero.join(" "));
                } else if err != 1 && err != 87 && err != 31 {
                    log!("  [C] GetFeature ID=0x{:02X} FAILED Win32={}", rid, err);
                }
            }
        }

        // --- C2) HidD_GetInputReport cho report ID 0..=16 ---
        let proc_gir = unsafe { GetProcAddress(
            LoadLibraryA(b"hid.dll\0".as_ptr()), b"HidD_GetInputReport\0".as_ptr()
        ) };
        if !proc_gir.is_null() && col.in_len > 0 {
            type FnGIR = unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> u8;
            let f_gir: FnGIR = unsafe { std::mem::transmute(proc_gir) };
            for rid in 0u8..=16 {
                let mut ibuf = vec![0u8; col.in_len as usize];
                ibuf[0] = rid;
                let ok = unsafe { f_gir(h, ibuf.as_mut_ptr() as *mut c_void, ibuf.len() as u32) };
                let err = unsafe { GetLastError() };
                if ok != 0 {
                    let hex: Vec<String> = ibuf.iter().map(|b| format!("{:02X}", b)).collect();
                    log!("  [C2] GetInputReport ID=0x{:02X} OK -> [{}]", rid, hex.join(" "));
                } else if err != 1 && err != 87 && err != 31 {
                    log!("  [C2] GetInputReport ID=0x{:02X} FAILED Win32={}", rid, err);
                }
            }
        }

        // --- D) Lắng nghe thụ động input reports trong <seconds> giây ---
        log!("  [D] Passive listen {}s...", seconds);
        let t0 = std::time::Instant::now();
        let buf_size = col.in_len.max(17) as usize;
        let mut rbuf = vec![0u8; buf_size];
        let deadline = std::time::Duration::from_secs(seconds);
        let mut report_count = 0usize;
        loop {
            let elapsed = t0.elapsed();
            if elapsed >= deadline { break; }
            let remain_ms = ((deadline - elapsed).as_millis() as u32).min(300);

            let h_ev = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            ov.h_event = h_ev;
            let mut bytes_read = 0u32;
            let res = unsafe { ReadFile(h, rbuf.as_mut_ptr(), rbuf.len() as u32, &mut bytes_read, &mut ov) };
            let got = if res != 0 {
                Some(bytes_read as usize)
            } else {
                let err = unsafe { GetLastError() };
                if err == 997 {
                    let wait = unsafe { WaitForSingleObject(h_ev, remain_ms) };
                    if wait == 0 {
                        let mut xfer = 0u32;
                        if unsafe { GetOverlappedResult(h, &mut ov, &mut xfer, 0) } != 0 {
                            Some(xfer as usize)
                        } else { None }
                    } else {
                        unsafe { CancelIo(h) };
                        None
                    }
                } else { None }
            };
            unsafe { CloseHandle(h_ev) };

            if let Some(n) = got {
                if n > 0 {
                    report_count += 1;
                    let ms = t0.elapsed().as_millis();
                    let valid = n.min(rbuf.len());
                    log!("  [D] +{}ms report#{} n={} hex={:02X?}",
                        ms, report_count, n,
                        &rbuf[..valid.min(32)]);
                }
            }
        }
        log!("  [D] Tổng report nhận được: {}", report_count);
        log!("");

        if watch {
            log!("  [E] Chế độ --watch: lặp gửi [08 04 ... 49] mỗi 1s trong {}s và in byte thay đổi:", seconds);
            let mut prev_resp: Option<Vec<u8>> = None;
            let watch_t0 = std::time::Instant::now();
            let out_len = (col.out_len as usize).max(17);
            let mut cmd = vec![0u8; out_len];
            if out_len >= 17 {
                cmd[0] = 0x08;
                cmd[1] = 0x04;
                cmd[16] = 0x49;
            }
            for step in 0..seconds {
                // Gửi lệnh qua WriteFile hoặc HidD_SetOutputReport
                let h_ev_w = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
                let mut ov_w: OVERLAPPED = unsafe { std::mem::zeroed() };
                ov_w.h_event = h_ev_w;
                let mut bw = 0u32;
                let wr = unsafe { WriteFile(h, cmd.as_ptr(), cmd.len() as u32, &mut bw, &mut ov_w) };
                if wr == 0 && unsafe { GetLastError() } == 997 {
                    let _ = unsafe { WaitForSingleObject(h_ev_w, 200) };
                }
                unsafe { CloseHandle(h_ev_w) };

                // Đọc phản hồi tối đa 400ms
                let mut rbuf_w = vec![0u8; (col.in_len as usize).max(64)];
                let h_ev_r = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
                let mut ov_r: OVERLAPPED = unsafe { std::mem::zeroed() };
                ov_r.h_event = h_ev_r;
                let mut br = 0u32;
                let rr = unsafe { ReadFile(h, rbuf_w.as_mut_ptr(), rbuf_w.len() as u32, &mut br, &mut ov_r) };
                let got_w = if rr != 0 {
                    Some(br as usize)
                } else if unsafe { GetLastError() } == 997 {
                    if unsafe { WaitForSingleObject(h_ev_r, 400) } == 0 {
                        let mut xfer = 0u32;
                        if unsafe { GetOverlappedResult(h, &mut ov_r, &mut xfer, 0) } != 0 { Some(xfer as usize) } else { None }
                    } else {
                        unsafe { CancelIo(h) };
                        None
                    }
                } else { None };
                unsafe { CloseHandle(h_ev_r) };

                let ms = watch_t0.elapsed().as_millis();
                if let Some(n) = got_w {
                    let cur = rbuf_w[..n].to_vec();
                    let diffs = if let Some(ref p) = prev_resp {
                        let mut d = Vec::new();
                        for idx in 0..cur.len().min(p.len()) {
                            if cur[idx] != p[idx] {
                                d.push(format!("b[{}]: {:02X}->{:02X}", idx, p[idx], cur[idx]));
                            }
                        }
                        if d.is_empty() { "không đổi".to_string() } else { d.join(", ") }
                    } else {
                        "mẫu đầu".to_string()
                    };
                    log!("  [W #{}] +{}ms n={} hex={:02X?} | thay đổi: {}", step + 1, ms, n, &cur[..cur.len().min(20)], diffs);
                    prev_resp = Some(cur);
                } else {
                    log!("  [W #{}] +{}ms -> timeout/no response", step + 1, ms);
                }
                std::thread::sleep(std::time::Duration::from_millis(1000));
            }
            log!("");
        }

        unsafe { CloseHandle(h) };
    }

    // Lưu file
    let out_path = format!("probe_hidmon_{}.txt", label);
    if let Ok(mut f) = std::fs::File::create(&out_path) {
        let _ = f.write_all(out_str.as_bytes());
        println!(">> Saved: {}", out_path);
    }
}

/// Kiểm tra tiến trình tên chứa chuỗi `name` đang chạy (heuristic qua tasklist)
fn check_process_running(name: &str) -> bool {
    // Dùng CreateProcess thay vì std::process vì binary là windows_subsystem
    // Ta dùng cách đơn giản: đọc snapshot nếu có, nếu không thì false
    // Thực tế: dùng kernel32 CreateToolhelp32Snapshot
    use std::ffi::c_void;
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut PROCESSENTRY32W) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut PROCESSENTRY32W) -> i32;
    }
    #[repr(C)]
    struct PROCESSENTRY32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    unsafe {
        let snap = CreateToolhelp32Snapshot(0x00000002 /* TH32CS_SNAPPROCESS */, 0);
        if snap == INVALID_HANDLE_VALUE { return false; }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dw_size = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) == 0 {
            CloseHandle(snap);
            return false;
        }
        let name_upper = name.to_uppercase();
        loop {
            let exe = String::from_utf16_lossy(&entry.sz_exe_file);
            let exe = exe.trim_matches('\0');
            if exe.to_uppercase().contains(&name_upper) {
                CloseHandle(snap);
                return true;
            }
            entry = std::mem::zeroed();
            entry.dw_size = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32NextW(snap, &mut entry) == 0 { break; }
        }
        CloseHandle(snap);
        false
    }
}

fn run_hidcaps(args: &[String]) {
    let mut vid: u16 = 0;
    let mut pid: u16 = 0;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--vid" if i + 1 < args.len() => {
                vid = u16::from_str_radix(&args[i + 1], 16).unwrap_or(0);
                i += 2;
            }
            "--pid" if i + 1 < args.len() => {
                pid = u16::from_str_radix(&args[i + 1], 16).unwrap_or(0);
                i += 2;
            }
            _ => { i += 1; }
        }
    }
    println!("=== HIDCAPS VID={:04X} PID={:04X} ===", vid, pid);
    if vid == 0 || pid == 0 {
        eprintln!("ERROR: --vid và --pid là bắt buộc (hex, không có 0x)");
        return;
    }

    type FnHidP_GetButtonCaps = unsafe extern "system" fn(i32, *mut [u8; 72], *mut u16, *mut c_void) -> i32;
    type FnHidP_GetValueCaps = unsafe extern "system" fn(i32, *mut [u8; 72], *mut u16, *mut c_void) -> i32;

    let hid = match unsafe { load_hid() } {
        Some(h) => h,
        None => { eprintln!("Failed to load hid.dll"); return; }
    };
    let setup = match unsafe { load_setupapi() } {
        Some(s) => s,
        None => { eprintln!("Failed to load setupapi.dll"); return; }
    };

    let (get_btn_caps, get_val_caps): (FnHidP_GetButtonCaps, FnHidP_GetValueCaps) = unsafe {
        let lib = LoadLibraryA(b"hid.dll\0".as_ptr());
        let p_btn = GetProcAddress(lib, b"HidP_GetButtonCaps\0".as_ptr());
        let p_val = GetProcAddress(lib, b"HidP_GetValueCaps\0".as_ptr());
        if p_btn.is_null() || p_val.is_null() {
            eprintln!("HidP_GetButtonCaps / HidP_GetValueCaps not found");
            return;
        }
        (std::mem::transmute(p_btn), std::mem::transmute(p_val))
    };

    let mut hid_guid = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
    unsafe { (hid.get_hid_guid)(&mut hid_guid) };
    let dev_info = unsafe { (setup.get_class_devs)(&hid_guid, null(), null_mut(), 0x12) };
    if dev_info == INVALID_HANDLE_VALUE { return; }

    let mut index = 0u32;
    loop {
        let mut if_data = SP_DEVICE_INTERFACE_DATA {
            cb_size: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            interface_class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            flags: 0,
            reserved: 0,
        };
        if unsafe { (setup.enum_device_interfaces)(dev_info, null_mut(), &hid_guid, index, &mut if_data) } == 0 {
            break;
        }
        index += 1;

        let mut req_sz = 0u32;
        let mut devinfo_data = SP_DEVINFO_DATA {
            cb_size: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
            dev_inst: 0,
            reserved: 0,
        };
        unsafe { (setup.get_device_interface_detail)(dev_info, &mut if_data, null_mut(), 0, &mut req_sz, &mut devinfo_data) };
        if req_sz == 0 { continue; }
        let mut buf = vec![0u8; req_sz as usize];
        let cb_hdr = if std::mem::size_of::<usize>() == 8 { 8u32 } else { 5u32 };
        unsafe { *(buf.as_mut_ptr() as *mut u32) = cb_hdr; }
        if unsafe { (setup.get_device_interface_detail)(dev_info, &mut if_data, buf.as_mut_ptr(), req_sz, null_mut(), &mut devinfo_data) } == 0 {
            continue;
        }

        let path_ptr = unsafe { buf.as_ptr().offset(4) as *const u16 };
        let mut path_u16 = Vec::new();
        let mut off = 0;
        loop {
            let ch = unsafe { *path_ptr.offset(off) };
            if ch == 0 { break; }
            path_u16.push(ch);
            off += 1;
        }
        let path_str = String::from_utf16_lossy(&path_u16);
        path_u16.push(0);

        let pat_vid = format!("VID_{:04X}", vid);
        let pat_pid = format!("PID_{:04X}", pid);
        if !path_str.to_uppercase().contains(&pat_vid) || !path_str.to_uppercase().contains(&pat_pid) {
            continue;
        }

        let h = unsafe { CreateFileW(path_u16.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null_mut(), OPEN_EXISTING, 0, null_mut()) };
        if h == INVALID_HANDLE_VALUE { continue; }

        let mut preparsed: *mut c_void = null_mut();
        if unsafe { (hid.get_preparsed_data)(h, &mut preparsed) } != 0 {
            let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
            if unsafe { (hid.get_caps)(preparsed, &mut caps) } >= 0 {
                println!(
                    "\nInterface: {}\n  UsagePage=0x{:04X} Usage=0x{:04X} | In={}B Out={}B Feat={}B",
                    path_str, caps.usage_page, caps.usage,
                    caps.input_report_byte_length, caps.output_report_byte_length, caps.feature_report_byte_length
                );

                for (rtype, rname, btn_cnt, val_cnt) in [
                    (0i32, "Input", caps.number_input_button_caps, caps.number_input_value_caps),
                    (1i32, "Output", caps.number_output_button_caps, caps.number_output_value_caps),
                    (2i32, "Feature", caps.number_feature_button_caps, caps.number_feature_value_caps),
                ] {
                    if btn_cnt > 0 {
                        let mut len = btn_cnt;
                        let mut arr = vec![[0u8; 72]; len as usize];
                        if unsafe { get_btn_caps(rtype, arr.as_mut_ptr(), &mut len, preparsed) } >= 0 {
                            for c in &arr[..len as usize] {
                                let up = u16::from_le_bytes([c[0], c[1]]);
                                let rid = c[2];
                                let is_range = c[12] != 0;
                                let u_min = u16::from_le_bytes([c[56], c[57]]);
                                let u_max = u16::from_le_bytes([c[58], c[59]]);
                                if is_range {
                                    println!("  [{} Button] ReportID=0x{:02X} UsagePage=0x{:04X} Usage=0x{:04X}..0x{:04X}", rname, rid, up, u_min, u_max);
                                } else {
                                    println!("  [{} Button] ReportID=0x{:02X} UsagePage=0x{:04X} Usage=0x{:04X}", rname, rid, up, u_min);
                                }
                            }
                        }
                    }
                    if val_cnt > 0 {
                        let mut len = val_cnt;
                        let mut arr = vec![[0u8; 72]; len as usize];
                        if unsafe { get_val_caps(rtype, arr.as_mut_ptr(), &mut len, preparsed) } >= 0 {
                            for c in &arr[..len as usize] {
                                let up = u16::from_le_bytes([c[0], c[1]]);
                                let rid = c[2];
                                let is_range = c[12] != 0;
                                let bit_sz = u16::from_le_bytes([c[18], c[19]]);
                                let rep_cnt = u16::from_le_bytes([c[20], c[21]]);
                                let u_min = u16::from_le_bytes([c[56], c[57]]);
                                let u_max = u16::from_le_bytes([c[58], c[59]]);
                                if is_range {
                                    println!("  [{} Value]  ReportID=0x{:02X} UsagePage=0x{:04X} Usage=0x{:04X}..0x{:04X} BitSize={} Count={}", rname, rid, up, u_min, u_max, bit_sz, rep_cnt);
                                } else {
                                    println!("  [{} Value]  ReportID=0x{:02X} UsagePage=0x{:04X} Usage=0x{:04X} BitSize={} Count={}", rname, rid, up, u_min, bit_sz, rep_cnt);
                                }
                            }
                        }
                    }
                }
            }
            unsafe { (hid.free_preparsed_data)(preparsed) };
        }
        unsafe { CloseHandle(h) };
    }
    unsafe { (setup.destroy_device_info_list)(dev_info) };
}

fn run_nodeprops(args: &[String]) {
    let mut vid: u16 = 0;
    let mut pid: u16 = 0;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--vid" if i + 1 < args.len() => {
                vid = u16::from_str_radix(&args[i + 1], 16).unwrap_or(0);
                i += 2;
            }
            "--pid" if i + 1 < args.len() => {
                pid = u16::from_str_radix(&args[i + 1], 16).unwrap_or(0);
                i += 2;
            }
            _ => { i += 1; }
        }
    }
    println!("=== NODEPROPS VID={:04X} PID={:04X} ===", vid, pid);
    if vid == 0 || pid == 0 {
        eprintln!("ERROR: --vid và --pid là bắt buộc (hex, không có 0x)");
        return;
    }

    let setup = match unsafe { load_setupapi() } {
        Some(s) => s,
        None => { eprintln!("Failed to load setupapi.dll"); return; }
    };

    // DIGCF_PRESENT (0x2) | DIGCF_ALLCLASSES (0x4)
    let dev_info = unsafe { (setup.get_class_devs)(null(), null(), null_mut(), 0x06) };
    if dev_info == INVALID_HANDLE_VALUE { return; }

    let pat_vid = format!("VID_{:04X}", vid);
    let pat_pid = format!("PID_{:04X}", pid);

    let mut index = 0u32;
    let mut matched = 0usize;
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

        let mut inst_buf = vec![0u16; 512];
        let mut inst_len = 0u32;
        unsafe {
            (setup.get_device_instance_id)(dev_info, &mut devinfo_data, inst_buf.as_mut_ptr(), inst_buf.len() as u32, &mut inst_len)
        };
        let instance_id = utf16_slice_to_string(&inst_buf);
        let inst_upper = instance_id.to_uppercase();

        let mut is_match = inst_upper.contains(&pat_vid) && inst_upper.contains(&pat_pid);
        if !is_match {
            if let Some(ref get_prop) = setup.get_device_property {
                if let Some(hw) = get_prop_str_list(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_HARDWARE_IDS) {
                    is_match = hw.iter().any(|h| {
                        let hu = h.to_uppercase();
                        hu.contains(&pat_vid) && hu.contains(&pat_pid)
                    });
                }
            }
        }

        if !is_match { continue; }
        matched += 1;
        println!("\nNode #{}: InstanceId = {}", matched, instance_id);

        if let (Some(ref get_prop), Some(ref get_keys)) = (&setup.get_device_property, &setup.get_device_property_keys) {
            let mut req_keys = 0u32;
            unsafe { get_keys(dev_info, &devinfo_data, null_mut(), 0, &mut req_keys, 0) };
            if req_keys > 0 {
                let mut keys = vec![DEVPROPKEY { fmtid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] }, pid: 0 }; req_keys as usize];
                if unsafe { get_keys(dev_info, &devinfo_data, keys.as_mut_ptr(), req_keys, &mut req_keys, 0) } != 0 {
                    for k in &keys {
                        let mut prop_type = 0u32;
                        let mut req_sz = 0u32;
                        unsafe { get_prop(dev_info, &devinfo_data, k, &mut prop_type, null_mut(), 0, &mut req_sz, 0) };
                        if req_sz > 0 {
                            let mut val_buf = vec![0u8; req_sz as usize];
                            if unsafe { get_prop(dev_info, &devinfo_data, k, &mut prop_type, val_buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 {
                                let formatted = format_prop_value(prop_type, &val_buf);
                                println!("  Key {} pid {}: {}", format_guid(&k.fmtid), k.pid, formatted);
                            }
                        }
                    }
                }
            }
        }
    }
    println!("\nTotal matched nodes: {}", matched);
    unsafe { (setup.destroy_device_info_list)(dev_info) };
}

fn main() {
    let args: Vec<String> = env::args().collect();

    // Subcommand hidmon
    if args.len() >= 2 && args[1] == "hidmon" {
        run_hidmon(&args[2..]);
        return;
    }
    // Subcommand hidcaps
    if args.len() >= 2 && args[1] == "hidcaps" {
        run_hidcaps(&args[2..]);
        return;
    }
    // Subcommand nodeprops
    if args.len() >= 2 && args[1] == "nodeprops" {
        run_nodeprops(&args[2..]);
        return;
    }

    let mut label = "default".to_string();

    let mut i = 1;
    while i < args.len() {
        if args[i] == "--label" && i + 1 < args.len() {
            label = args[i + 1].clone();
            i += 2;
        } else if args[i].starts_with("--label=") {
            label = args[i]["--label=".len()..].to_string();
            i += 1;
        } else {
            label = args[i].clone();
            i += 1;
        }
    }

    let mut out_str = String::new();
    let mut log = |line: &str| {
        println!("{}", line);
        out_str.push_str(line);
        out_str.push('\n');
    };

    log("================================================================================");
    log("                       BATTERYHUB - MULTI-MODE DEVICE PROBE                     ");
    log("================================================================================");
    log(&format!("Label:     {}", label));
    log(&format!("Timestamp: {}", chrono_like_now()));
    log("");

    let hid = unsafe { load_hid() };
    let setup = unsafe { load_setupapi() };
    let bth = unsafe { load_bth() };

    if hid.is_none() {
        log("ERROR: Failed to load hid.dll");
        return;
    }
    if setup.is_none() {
        log("ERROR: Failed to load setupapi.dll");
        return;
    }

    let hid = hid.unwrap();
    let setup = setup.unwrap();

    // -------------------------------------------------------------------------
    // 1. Enumerate HID Devices
    // -------------------------------------------------------------------------
    log("================================================================================");
    log("SECTION 1: CONNECTED HID DEVICES (via SetupAPI & Hid.dll)");
    log("================================================================================");

    let mut hid_guid = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
    unsafe { (hid.get_hid_guid)(&mut hid_guid) };

    let dev_info = unsafe {
        (setup.get_class_devs)(
            &hid_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };

    if dev_info == INVALID_HANDLE_VALUE {
        log(&format!("ERROR: SetupDiGetClassDevsW for HID failed: {}", unsafe { GetLastError() }));
    } else {
        let mut index = 0u32;
        let mut hid_count = 0usize;

        loop {
            let mut if_data = SP_DEVICE_INTERFACE_DATA {
                cb_size: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                interface_class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
                flags: 0,
                reserved: 0,
            };

            let ok = unsafe {
                (setup.enum_device_interfaces)(dev_info, null_mut(), &hid_guid, index, &mut if_data)
            };
            if ok == 0 {
                break;
            }
            index += 1;

            let mut required_size = 0u32;
            let mut devinfo_data = SP_DEVINFO_DATA {
                cb_size: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                class_guid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
                dev_inst: 0,
                reserved: 0,
            };

            unsafe {
                (setup.get_device_interface_detail)(
                    dev_info,
                    &mut if_data,
                    null_mut(),
                    0,
                    &mut required_size,
                    &mut devinfo_data,
                )
            };

            if required_size == 0 {
                continue;
            }

            let mut buffer = vec![0u8; required_size as usize];
            let cb_size_header = if std::mem::size_of::<usize>() == 8 { 8u32 } else { 5u32 };
            unsafe {
                *(buffer.as_mut_ptr() as *mut u32) = cb_size_header;
            }

            let ok_detail = unsafe {
                (setup.get_device_interface_detail)(
                    dev_info,
                    &mut if_data,
                    buffer.as_mut_ptr(),
                    required_size,
                    null_mut(),
                    &mut devinfo_data,
                )
            };

            if ok_detail == 0 {
                continue;
            }

            let path_ptr = unsafe { buffer.as_ptr().offset(4) as *const u16 };
            let mut path_u16 = Vec::new();
            let mut offset = 0;
            loop {
                let ch = unsafe { *path_ptr.offset(offset) };
                if ch == 0 {
                    break;
                }
                path_u16.push(ch);
                offset += 1;
            }
            let device_path = String::from_utf16_lossy(&path_u16);
            path_u16.push(0);

            hid_count += 1;
            log(&format!("--- [HID Device #{}] ---------------------------------------------", hid_count));
            log(&format!("Path:                {}", device_path));

            // DevNode InstanceId
            let mut inst_buf = vec![0u16; 512];
            let mut inst_len = 0u32;
            let ok_inst = unsafe {
                (setup.get_device_instance_id)(dev_info, &mut devinfo_data, inst_buf.as_mut_ptr(), inst_buf.len() as u32, &mut inst_len)
            };
            if ok_inst != 0 && inst_len > 0 {
                log(&format!("InstanceId:          {}", utf16_slice_to_string(&inst_buf)));
            }

            // DevNode properties
            if let Some(ref get_prop) = setup.get_device_property {
                if let Some(fn_str) = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_FRIENDLY_NAME) {
                    log(&format!("Friendly Name:       {}", fn_str));
                }
                if let Some(dd_str) = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_DEVICE_DESC) {
                    log(&format!("Device Desc:         {}", dd_str));
                }
                if let Some(mfg) = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_MANUFACTURER) {
                    log(&format!("Manufacturer:        {}", mfg));
                }
                if let Some(hw) = get_prop_str_list(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_HARDWARE_IDS) {
                    log(&format!("Hardware IDs:        {:?}", hw));
                }
                if let Some(bat) = get_prop_byte(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_BATTERY_LEVEL) {
                    log(&format!("DEVPKEY Battery:     {}%", bat));
                }
                if let Some(conn) = get_prop_bool(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_IS_CONNECTED) {
                    log(&format!("DEVPKEY Connected:   {}", if conn { "YES" } else { "NO" }));
                }
                if let Some(status) = get_prop_u32(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_DEVNODE_STATUS) {
                    log(&format!("DevNodeStatus:       0x{:08X}", status));
                }
            }

            // Open device to get HID attributes & caps
            let mut handle = unsafe {
                CreateFileW(
                    path_u16.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null_mut(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                )
            };

            let access_mode = if handle != INVALID_HANDLE_VALUE {
                "Read/Write"
            } else {
                handle = unsafe {
                    CreateFileW(
                        path_u16.as_ptr(),
                        0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        null_mut(),
                        OPEN_EXISTING,
                        0,
                        null_mut(),
                    )
                };
                if handle != INVALID_HANDLE_VALUE {
                    "Query Only (0 Access)"
                } else {
                    "Access Denied (Exclusive driver access)"
                }
            };
            log(&format!("Handle Open Mode:    {}", access_mode));

            if handle != INVALID_HANDLE_VALUE {
                let mut attrs = HIDD_ATTRIBUTES {
                    size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
                    vendor_id: 0,
                    product_id: 0,
                    version_number: 0,
                };

                let ok_attr = unsafe { (hid.get_attributes)(handle, &mut attrs) };
                if ok_attr != 0 {
                    log(&format!(
                        "VID / PID / Rev:     0x{:04X} ({}) / 0x{:04X} ({}) / 0x{:04X}",
                        attrs.vendor_id, attrs.vendor_id, attrs.product_id, attrs.product_id, attrs.version_number
                    ));
                }

                // HID Strings
                let mut str_buf = [0u16; 256];
                if unsafe { (hid.get_product_string)(handle, str_buf.as_mut_ptr(), (str_buf.len() * 2) as u32) } != 0 {
                    log(&format!("HID Product String:  \"{}\"", utf16_slice_to_string(&str_buf)));
                }
                if unsafe { (hid.get_manufacturer_string)(handle, str_buf.as_mut_ptr(), (str_buf.len() * 2) as u32) } != 0 {
                    log(&format!("HID Mfr String:      \"{}\"", utf16_slice_to_string(&str_buf)));
                }
                if unsafe { (hid.get_serial_number_string)(handle, str_buf.as_mut_ptr(), (str_buf.len() * 2) as u32) } != 0 {
                    log(&format!("HID Serial Number:   \"{}\"", utf16_slice_to_string(&str_buf)));
                }

                // Preparsed data & Caps
                let mut preparsed: *mut c_void = null_mut();
                if unsafe { (hid.get_preparsed_data)(handle, &mut preparsed) } != 0 {
                    let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
                    let status = unsafe { (hid.get_caps)(preparsed, &mut caps) };
                    if status >= 0 {
                        log(&format!(
                            "Usage Page / Usage:  0x{:04X} / 0x{:04X}",
                            caps.usage_page, caps.usage
                        ));
                        log(&format!(
                            "Report Lengths:      Input: {} bytes | Output: {} bytes | Feature: {} bytes",
                            caps.input_report_byte_length,
                            caps.output_report_byte_length,
                            caps.feature_report_byte_length
                        ));
                        log(&format!(
                            "Link Collections:    {}",
                            caps.number_link_collection_nodes
                        ));
                    }
                    unsafe { (hid.free_preparsed_data)(preparsed) };
                }

                unsafe { CloseHandle(handle) };
            } else {
                let upper = device_path.to_uppercase();
                if let Some(vid_idx) = upper.find("VID_") {
                    let vid_str = &upper[vid_idx + 4..vid_idx + 8.min(upper.len())];
                    log(&format!("Extracted VID:       0x{}", vid_str));
                }
                if let Some(pid_idx) = upper.find("PID_") {
                    let pid_str = &upper[pid_idx + 4..pid_idx + 8.min(upper.len())];
                    log(&format!("Extracted PID:       0x{}", pid_str));
                }
            }
            log("");
        }

        unsafe { (setup.destroy_device_info_list)(dev_info) };
        log(&format!("Total HID interfaces enumerated: {}", hid_count));
    }
    log("");

    // -------------------------------------------------------------------------
    // 2. Enumerate Bluetooth Nodes via SetupAPI (GUID_DEVCLASS_BLUETOOTH + BTHENUM)
    // -------------------------------------------------------------------------
    log("================================================================================");
    log("SECTION 2: BLUETOOTH DEVNODES & PROPERTIES (via SetupAPI Device Properties)");
    log("================================================================================");

    dump_devnodes_for_class(&setup, &GUID_DEVCLASS_BLUETOOTH, "Bluetooth Class {E0CBF06C-...}", &mut log);
    dump_devnodes_for_enumerator(&setup, "BTHENUM", "BTHENUM Enumerator", &mut log);
    dump_devnodes_for_enumerator(&setup, "BTHLE", "BTHLE (Low Energy) Enumerator", &mut log);

    // -------------------------------------------------------------------------
    // 3. Enumerate Bluetooth Devices via Bluetooth APIs (bthprops.cpl)
    // -------------------------------------------------------------------------
    log("================================================================================");
    log("SECTION 3: PAIRED / CONNECTED BLUETOOTH DEVICES (via Bluetooth APIs)");
    log("================================================================================");

    if let Some(ref bth_api) = bth {
        let search_params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dw_size: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            f_return_authenticated: 1,
            f_return_remembered: 1,
            f_return_unknown: 1,
            f_return_connected: 1,
            f_issue_inquiry: 0,
            c_timeout_multiplier: 2,
            h_radio: null_mut(),
        };

        let mut bth_info: BLUETOOTH_DEVICE_INFO = unsafe { std::mem::zeroed() };
        bth_info.dw_size = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;

        let h_find = unsafe { (bth_api.find_first)(&search_params, &mut bth_info) };
        if h_find != null_mut() {
            let mut bth_count = 0usize;
            loop {
                bth_count += 1;
                let name = utf16_slice_to_string(&bth_info.sz_name);
                let mac = format!(
                    "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                    (bth_info.address >> 40) & 0xFF,
                    (bth_info.address >> 32) & 0xFF,
                    (bth_info.address >> 24) & 0xFF,
                    (bth_info.address >> 16) & 0xFF,
                    (bth_info.address >> 8) & 0xFF,
                    bth_info.address & 0xFF
                );

                log(&format!("--- [Classic BT Device #{}] ---------------------------------------", bth_count));
                log(&format!("Name:                \"{}\"", name));
                log(&format!("BD_ADDR (MAC):       {}", mac));
                log(&format!("Connected:           {}", if bth_info.f_connected != 0 { "YES" } else { "NO" }));
                log(&format!("Remembered / Paired: {}", if bth_info.f_remembered != 0 { "YES" } else { "NO" }));
                log(&format!("Authenticated:       {}", if bth_info.f_authenticated != 0 { "YES" } else { "NO" }));
                log(&format!("Class of Device:     0x{:06X}", bth_info.ul_class_of_device));
                log(&format!(
                    "Last Seen:           {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                    bth_info.st_last_seen.w_year,
                    bth_info.st_last_seen.w_month,
                    bth_info.st_last_seen.w_day,
                    bth_info.st_last_seen.w_hour,
                    bth_info.st_last_seen.w_minute,
                    bth_info.st_last_seen.w_second
                ));
                log("");

                bth_info = unsafe { std::mem::zeroed() };
                bth_info.dw_size = std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
                if unsafe { (bth_api.find_next)(h_find, &mut bth_info) } == 0 {
                    break;
                }
            }
            unsafe { (bth_api.find_close)(h_find) };
            log(&format!("Total Bluetooth devices found: {}", bth_count));
        } else {
            log(&format!("No Bluetooth devices returned or radio disabled (error: {})", unsafe { GetLastError() }));
        }
    } else {
        log("Bluetooth API (bthprops.cpl / bluetoothapis.dll) not available.");
    }
    log("");

    // -------------------------------------------------------------------------
    // 4. Save output to file
    // -------------------------------------------------------------------------
    let out_file_path = format!("probe_{}.txt", label);
    match File::create(&out_file_path) {
        Ok(mut f) => {
            if let Err(e) = f.write_all(out_str.as_bytes()) {
                eprintln!("Failed to write {}: {}", out_file_path, e);
            } else {
                println!(">> Successfully saved probe results to {}", out_file_path);
            }
        }
        Err(e) => eprintln!("Failed to create {}: {}", out_file_path, e),
    }

    // Also write to probe_output.txt for backward compatibility
    let _ = File::create("probe_output.txt").and_then(|mut f| f.write_all(out_str.as_bytes()));
}

fn dump_devnodes_for_class(
    setup: &SetupApi,
    class_guid: &GUID,
    title: &str,
    log: &mut impl FnMut(&str),
) {
    let dev_info = unsafe {
        (setup.get_class_devs)(
            class_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT,
        )
    };

    if dev_info == INVALID_HANDLE_VALUE {
        log(&format!("Failed to enumerate class {}: {}", title, unsafe { GetLastError() }));
        return;
    }

    dump_devnodes_common(setup, dev_info, title, log);
    unsafe { (setup.destroy_device_info_list)(dev_info) };
}

fn dump_devnodes_for_enumerator(
    setup: &SetupApi,
    enumerator: &str,
    title: &str,
    log: &mut impl FnMut(&str),
) {
    let wide_enum = to_wide(enumerator);
    let dev_info = unsafe {
        (setup.get_class_devs)(
            null(),
            wide_enum.as_ptr(),
            null_mut(),
            DIGCF_ALLCLASSES | DIGCF_PRESENT,
        )
    };

    if dev_info == INVALID_HANDLE_VALUE {
        log(&format!("Failed to enumerate {}: {}", title, unsafe { GetLastError() }));
        return;
    }

    dump_devnodes_common(setup, dev_info, title, log);
    unsafe { (setup.destroy_device_info_list)(dev_info) };
}

fn dump_devnodes_common(
    setup: &SetupApi,
    dev_info: HDEVINFO,
    title: &str,
    log: &mut impl FnMut(&str),
) {
    log(&format!("--- [Enumerating: {}] ---------------------------------------", title));
    let mut index = 0u32;
    let mut count = 0usize;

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

        let mut inst_buf = vec![0u16; 512];
        let mut inst_len = 0u32;
        unsafe {
            (setup.get_device_instance_id)(dev_info, &mut devinfo_data, inst_buf.as_mut_ptr(), inst_buf.len() as u32, &mut inst_len)
        };
        let instance_id = utf16_slice_to_string(&inst_buf);

        count += 1;
        log(&format!("Node #{}: InstanceId = {}", count, instance_id));

        if let Some(ref get_prop) = setup.get_device_property {
            let fn_str = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_FRIENDLY_NAME);
            let dd_str = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_DEVICE_DESC);
            let mfg_str = get_prop_str(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_MANUFACTURER);
            let hw_list = get_prop_str_list(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_HARDWARE_IDS);
            let bat = get_prop_byte(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_BATTERY_LEVEL);
            let conn = get_prop_bool(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_IS_CONNECTED);
            let status = get_prop_u32(get_prop, dev_info, &devinfo_data, &DEVPKEY_DEVICE_DEVNODE_STATUS);

            if let Some(s) = fn_str { log(&format!("    Friendly Name:     {}", s)); }
            if let Some(s) = dd_str { log(&format!("    Device Desc:       {}", s)); }
            if let Some(s) = mfg_str { log(&format!("    Manufacturer:      {}", s)); }
            if let Some(hw) = hw_list { log(&format!("    Hardware IDs:      {:?}", hw)); }
            if let Some(b) = bat { log(&format!("    >>> BATTERY LEVEL: {}% <<<", b)); }
            if let Some(c) = conn { log(&format!("    >>> IS CONNECTED:  {} <<<", if c { "YES" } else { "NO" })); }
            if let Some(st) = status { log(&format!("    DevNodeStatus:     0x{:08X}", st)); }

            // Dump ALL keys if get_device_property_keys is available
            if let Some(ref get_keys) = setup.get_device_property_keys {
                let mut req_keys = 0u32;
                unsafe {
                    get_keys(dev_info, &devinfo_data, null_mut(), 0, &mut req_keys, 0);
                }
                if req_keys > 0 {
                    let mut keys = vec![DEVPROPKEY { fmtid: GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] }, pid: 0 }; req_keys as usize];
                    if unsafe { get_keys(dev_info, &devinfo_data, keys.as_mut_ptr(), req_keys, &mut req_keys, 0) } != 0 {
                        log(&format!("    [All Properties ({} keys)]:", keys.len()));
                        for k in &keys {
                            let mut prop_type = 0u32;
                            let mut req_sz = 0u32;
                            unsafe {
                                get_prop(dev_info, &devinfo_data, k, &mut prop_type, null_mut(), 0, &mut req_sz, 0);
                            }
                            if req_sz > 0 {
                                let mut val_buf = vec![0u8; req_sz as usize];
                                if unsafe { get_prop(dev_info, &devinfo_data, k, &mut prop_type, val_buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 {
                                    let formatted = format_prop_value(prop_type, &val_buf);
                                    log(&format!("      Key {} pid {}: {}", format_guid(&k.fmtid), k.pid, formatted));
                                }
                            }
                        }
                    }
                }
            }
        }
        log("");
    }
    log(&format!("Total nodes in {}: {}", title, count));
    log("");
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
        let u16_slice = unsafe {
            std::slice::from_raw_parts(buf.as_ptr() as *const u16, (req_sz / 2) as usize)
        };
        Some(utf16_slice_to_string(u16_slice))
    } else {
        None
    }
}

fn get_prop_str_list(
    get_prop: &FnSetupDiGetDevicePropertyW,
    dev_info: HDEVINFO,
    devinfo_data: &SP_DEVINFO_DATA,
    prop_key: &DEVPROPKEY,
) -> Option<Vec<String>> {
    let mut prop_type = 0u32;
    let mut req_sz = 0u32;
    unsafe {
        get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, null_mut(), 0, &mut req_sz, 0);
    }
    if req_sz == 0 { return None; }
    let mut buf = vec![0u8; req_sz as usize];
    if unsafe { get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 {
        let u16_slice: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let mut list = Vec::new();
        let mut start = 0;
        for i in 0..u16_slice.len() {
            if u16_slice[i] == 0 {
                if i > start {
                    list.push(String::from_utf16_lossy(&u16_slice[start..i]));
                }
                start = i + 1;
            }
        }
        Some(list)
    } else {
        None
    }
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

fn get_prop_u32(
    get_prop: &FnSetupDiGetDevicePropertyW,
    dev_info: HDEVINFO,
    devinfo_data: &SP_DEVINFO_DATA,
    prop_key: &DEVPROPKEY,
) -> Option<u32> {
    let mut prop_type = 0u32;
    let mut req_sz = 0u32;
    unsafe {
        get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, null_mut(), 0, &mut req_sz, 0);
    }
    if req_sz < 4 { return None; }
    let mut buf = vec![0u8; req_sz as usize];
    if unsafe { get_prop(dev_info, devinfo_data, prop_key, &mut prop_type, buf.as_mut_ptr(), req_sz, null_mut(), 0) } != 0 {
        Some(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]))
    } else {
        None
    }
}
