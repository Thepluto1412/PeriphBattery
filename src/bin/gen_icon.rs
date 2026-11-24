use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy)]
struct Pixel {
    b: u8,
    g: u8,
    r: u8,
    a: u8,
}

impl Pixel {
    fn transparent() -> Self {
        Self { b: 0, g: 0, r: 0, a: 0 }
    }
    fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { b, g, r, a: 255 }
    }
    fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { b, g, r, a }
    }
}

fn create_battery_image(size: usize) -> Vec<Pixel> {
    let mut grid = vec![Pixel::transparent(); size * size];
    let set_px = |grid: &mut Vec<Pixel>, x: usize, y: usize, p: Pixel| {
        if x < size && y < size {
            grid[y * size + x] = p;
        }
    };

    // Draw high-tech vertical battery for 32x32
    if size == 32 {
        // Battery Body: X from 7 to 24, Y from 6 to 28
        let x_min = 7;
        let x_max = 24;
        let y_min = 6;
        let y_max = 28;

        // Battery Terminal on Top: X 12..=19, Y 3..=5
        for y in 3..=5 {
            for x in 12..=19 {
                set_px(&mut grid, x, y, Pixel::rgb(140, 155, 175));
            }
        }

        // Outer Border & Fill
        for y in y_min..=y_max {
            for x in x_min..=x_max {
                let is_corner = (x == x_min || x == x_max) && (y == y_min || y == y_max);
                if is_corner {
                    continue;
                }
                let is_border = x == x_min || x == x_max || y == y_min || y == y_max;
                if is_border {
                    set_px(&mut grid, x, y, Pixel::rgb(80, 95, 115));
                } else {
                    // Dark tech background
                    set_px(&mut grid, x, y, Pixel::rgb(20, 25, 35));
                }
            }
        }

        // Inner Glowing Neon Energy (Green/Cyan gradient): X 9..=22, Y 13..=26
        for y in 12..=26 {
            let progress = (26 - y) as f32 / 14.0;
            let r = (0.0 * (1.0 - progress) + 0.0 * progress) as u8;
            let g = (220.0 * (1.0 - progress) + 245.0 * progress) as u8;
            let b = (100.0 * (1.0 - progress) + 255.0 * progress) as u8;
            for x in 9..=22 {
                set_px(&mut grid, x, y, Pixel::rgba(r, g, b, 230));
            }
        }

        // Golden Lightning Bolt in center
        let bolt_pixels = [
            (16, 9), (17, 9),
            (15, 10), (16, 10), (17, 10),
            (14, 11), (15, 11), (16, 11),
            (13, 12), (14, 12), (15, 12),
            (12, 13), (13, 13), (14, 13), (15, 13), (16, 13), (17, 13), (18, 13), (19, 13),
            (15, 14), (16, 14), (17, 14),
            (14, 15), (15, 15), (16, 15),
            (15, 16), (16, 16),
            (16, 17), (17, 17),
            (17, 18),
        ];

        for &(bx, by) in &bolt_pixels {
            set_px(&mut grid, bx, by, Pixel::rgb(255, 220, 0));
        }
        // White core highlight for the bolt
        for &(bx, by) in &[(16, 10), (15, 11), (14, 12), (16, 13), (15, 14), (16, 16)] {
            set_px(&mut grid, bx, by, Pixel::rgb(255, 255, 255));
        }
    } else {
        // 16x16 icon
        let x_min = 3;
        let x_max = 12;
        let y_min = 3;
        let y_max = 14;

        // Terminal
        for x in 6..=9 {
            set_px(&mut grid, x, 1, Pixel::rgb(160, 175, 195));
            set_px(&mut grid, x, 2, Pixel::rgb(160, 175, 195));
        }

        // Body
        for y in y_min..=y_max {
            for x in x_min..=x_max {
                let is_border = x == x_min || x == x_max || y == y_min || y == y_max;
                if is_border {
                    set_px(&mut grid, x, y, Pixel::rgb(90, 105, 125));
                } else if y >= 7 {
                    set_px(&mut grid, x, y, Pixel::rgb(0, 230, 180));
                } else {
                    set_px(&mut grid, x, y, Pixel::rgb(25, 30, 40));
                }
            }
        }

        // Bolt
        let bolt_16 = [
            (8, 5), (7, 6), (6, 7), (7, 7), (8, 7), (9, 7), (8, 8), (7, 9), (8, 10)
        ];
        for &(bx, by) in &bolt_16 {
            set_px(&mut grid, bx, by, Pixel::rgb(255, 235, 50));
        }
    }

    grid
}

fn build_ico_file(images: &[(usize, Vec<Pixel>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let count = images.len() as u16;

    // ICONDIR (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    out.extend_from_slice(&1u16.to_le_bytes()); // idType (1 = ICO)
    out.extend_from_slice(&count.to_le_bytes()); // idCount

    let mut image_data_blocks = Vec::new();

    // Prepare BMP data for each image
    for (size, pixels) in images {
        let mut bmp_data = Vec::new();
        let bi_width = *size as i32;
        let bi_height = (*size * 2) as i32; // Doubled height for ICO BMP header
        let bi_size_image = (*size * *size * 4) as u32;

        // BITMAPINFOHEADER (40 bytes)
        bmp_data.extend_from_slice(&40u32.to_le_bytes()); // biSize
        bmp_data.extend_from_slice(&bi_width.to_le_bytes()); // biWidth
        bmp_data.extend_from_slice(&bi_height.to_le_bytes()); // biHeight
        bmp_data.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        bmp_data.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        bmp_data.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
        bmp_data.extend_from_slice(&bi_size_image.to_le_bytes()); // biSizeImage
        bmp_data.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
        bmp_data.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
        bmp_data.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
        bmp_data.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

        // Color bytes (bottom-up in BMP!)
        for row in (0..*size).rev() {
            for col in 0..*size {
                let px = &pixels[row * size + col];
                bmp_data.push(px.b);
                bmp_data.push(px.g);
                bmp_data.push(px.r);
                bmp_data.push(px.a);
            }
        }

        // 1-bit AND mask (bottom-up: 0 = opaque, 1 = transparent)
        let row_bytes = ((*size + 31) / 32) * 4;
        let mut and_mask = vec![0u8; row_bytes * size];
        for row in 0..*size {
            let bmp_row = size - 1 - row;
            for col in 0..*size {
                let px = &pixels[row * size + col];
                if px.a == 0 {
                    let byte_idx = bmp_row * row_bytes + (col / 8);
                    let bit_idx = 7 - (col % 8);
                    and_mask[byte_idx] |= 1 << bit_idx;
                }
            }
        }
        bmp_data.extend_from_slice(&and_mask);

        image_data_blocks.push((*size, bmp_data));
    }

    // ICONDIRENTRY (16 bytes per image)
    let header_size = 6 + (images.len() * 16) as u32;
    let mut current_offset = header_size;

    for (size, bmp_data) in &image_data_blocks {
        out.push(if *size >= 256 { 0 } else { *size as u8 }); // bWidth
        out.push(if *size >= 256 { 0 } else { *size as u8 }); // bHeight
        out.push(0); // bColorCount
        out.push(0); // bReserved
        out.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        out.extend_from_slice(&(bmp_data.len() as u32).to_le_bytes()); // dwBytesInRes
        out.extend_from_slice(&current_offset.to_le_bytes()); // dwImageOffset
        current_offset += bmp_data.len() as u32;
    }

    // Append image data
    for (_, bmp_data) in image_data_blocks {
        out.extend_from_slice(&bmp_data);
    }

    out
}

fn main() {
    let _ = fs::create_dir_all("assets");
    let img_16 = (16, create_battery_image(16));
    let img_32 = (32, create_battery_image(32));

    let ico_bytes = build_ico_file(&[img_16, img_32]);
    let path = Path::new("assets/app.ico");
    let mut f = File::create(path).expect("Cannot create app.ico");
    f.write_all(&ico_bytes).expect("Cannot write app.ico");
    println!(">> Created assets/app.ico successfully ({} bytes)!", ico_bytes.len());
}
