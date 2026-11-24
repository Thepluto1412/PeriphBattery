use std::ffi::c_void;

pub type HICON = *mut c_void;

#[link(name = "user32")]
extern "system" {
    fn CreateIconFromResourceEx(
        presbits: *const u8,
        dw_res_size: u32,
        f_icon: i32,
        dw_version: u32,
        cx_desired: i32,
        cy_desired: i32,
        flags: u32,
    ) -> HICON;
}

pub const APP_ICO_BYTES: &[u8] = include_bytes!("../../assets/app.ico");

pub fn get_app_icon(size: i32) -> HICON {
    if APP_ICO_BYTES.len() < 22 {
        return std::ptr::null_mut();
    }
    let count = u16::from_le_bytes([APP_ICO_BYTES[4], APP_ICO_BYTES[5]]) as usize;
    for i in 0..count {
        let entry_offset = 6 + i * 16;
        if entry_offset + 16 > APP_ICO_BYTES.len() {
            break;
        }
        let w = APP_ICO_BYTES[entry_offset] as i32;
        let actual_w = if w == 0 { 256 } else { w };
        let dw_bytes_in_res = u32::from_le_bytes([
            APP_ICO_BYTES[entry_offset + 8],
            APP_ICO_BYTES[entry_offset + 9],
            APP_ICO_BYTES[entry_offset + 10],
            APP_ICO_BYTES[entry_offset + 11],
        ]) as usize;
        let dw_image_offset = u32::from_le_bytes([
            APP_ICO_BYTES[entry_offset + 12],
            APP_ICO_BYTES[entry_offset + 13],
            APP_ICO_BYTES[entry_offset + 14],
            APP_ICO_BYTES[entry_offset + 15],
        ]) as usize;

        if actual_w == size || (i == count - 1) {
            if dw_image_offset + dw_bytes_in_res <= APP_ICO_BYTES.len() {
                let res_bits = &APP_ICO_BYTES[dw_image_offset..dw_image_offset + dw_bytes_in_res];
                let h_icon = unsafe {
                    CreateIconFromResourceEx(
                        res_bits.as_ptr(),
                        res_bits.len() as u32,
                        1, // 1 = ICON
                        0x00030000,
                        size,
                        size,
                        0x00000000, // LR_DEFAULTCOLOR
                    )
                };
                return h_icon;
            }
        }
    }
    std::ptr::null_mut()
}
