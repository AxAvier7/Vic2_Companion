//! Minimal DDS texture decoder used for Victoria II sprite sheets.
//!
//! Supports uncompressed textures (8/16/24/32-bit with channel masks) and
//! the DXT1/DXT3/DXT5 block-compressed variants used by game and mod icons.

use crate::tga::RgbaImage;

const HEADER_LEN: usize = 128;
const DDPF_FOURCC: u32 = 0x4;
const DDPF_RGB: u32 = 0x40;

pub fn decode(data: &[u8]) -> Result<RgbaImage, String> {
    if data.len() < HEADER_LEN || &data[..4] != b"DDS " {
        return Err("not a DDS file".into());
    }
    let height = read_u32(data, 12) as usize;
    let width = read_u32(data, 16) as usize;
    if width == 0 || height == 0 {
        return Err("DDS without usable dimensions".into());
    }
    let pixel_flags = read_u32(data, 80);
    let fourcc = &data[84..88];
    let bit_count = read_u32(data, 88) as usize;
    let masks = [
        read_u32(data, 92),
        read_u32(data, 96),
        read_u32(data, 100),
        read_u32(data, 104),
    ];
    let payload = &data[HEADER_LEN..];

    let pixels = if pixel_flags & DDPF_FOURCC != 0 {
        match fourcc {
            b"DXT1" => decode_bc1(payload, width, height)?,
            b"DXT2" | b"DXT3" => decode_bc2(payload, width, height)?,
            b"DXT5" => decode_bc3(payload, width, height)?,
            _ => {
                return Err(format!(
                    "unsupported DDS FourCC {:?}",
                    String::from_utf8_lossy(fourcc)
                ))
            }
        }
    } else if pixel_flags & DDPF_RGB != 0 {
        decode_uncompressed(payload, width, height, bit_count, masks)?
    } else {
        return Err("unsupported DDS pixel format".into());
    };

    Ok(RgbaImage {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}

fn decode_uncompressed(
    data: &[u8],
    width: usize,
    height: usize,
    bit_count: usize,
    masks: [u32; 4],
) -> Result<Vec<u8>, String> {
    if !(bit_count == 8 || bit_count == 16 || bit_count == 24 || bit_count == 32) {
        return Err(format!("unsupported DDS bit depth {bit_count}"));
    }
    let bytes_per_pixel = bit_count.div_ceil(8);
    let needed = width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(bytes_per_pixel))
        .ok_or("DDS dimensions overflow")?;
    if data.len() < needed {
        return Err("DDS pixel data is truncated".into());
    }
    let mut pixels = Vec::with_capacity(width * height * 4);
    for chunk in data[..needed].chunks_exact(bytes_per_pixel) {
        let mut value = 0u32;
        for (i, &byte) in chunk.iter().enumerate() {
            value |= (byte as u32) << (i * 8);
        }
        pixels.push(scale_channel(value, masks[0]));
        pixels.push(scale_channel(value, masks[1]));
        pixels.push(scale_channel(value, masks[2]));
        pixels.push(if masks[3] == 0 {
            255
        } else {
            scale_channel(value, masks[3])
        });
    }
    Ok(pixels)
}

fn scale_channel(value: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    if max == 0 {
        return 0;
    }
    let raw = (value & mask) >> shift;
    ((raw as u64 * 255 + (max as u64) / 2) / max as u64) as u8
}

fn decode_bc1(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let blocks_x = width.div_ceil(4);
    let blocks_y = height.div_ceil(4);
    if data.len() < blocks_x * blocks_y * 8 {
        return Err("DXT1 texture is truncated".into());
    }
    let mut pixels = vec![0u8; width * height * 4];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let offset = (by * blocks_x + bx) * 8;
            let block = &data[offset..offset + 8];
            let (palette, bits) = color_block(block, false);
            for i in 0..16 {
                let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                if x >= width || y >= height {
                    continue;
                }
                let index = ((bits >> (2 * i)) & 3) as usize;
                let color = palette[index];
                let dst = (y * width + x) * 4;
                pixels[dst..dst + 4].copy_from_slice(&color);
            }
        }
    }
    Ok(pixels)
}

fn decode_bc2(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let blocks_x = width.div_ceil(4);
    let blocks_y = height.div_ceil(4);
    if data.len() < blocks_x * blocks_y * 16 {
        return Err("DXT3 texture is truncated".into());
    }
    let mut pixels = vec![0u8; width * height * 4];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let offset = (by * blocks_x + bx) * 16;
            let block = &data[offset..offset + 16];
            let mut alpha_bits = 0u64;
            for (i, &byte) in block[..8].iter().enumerate() {
                alpha_bits |= (byte as u64) << (8 * i);
            }
            let (palette, bits) = color_block(&block[8..16], true);
            for i in 0..16 {
                let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                if x >= width || y >= height {
                    continue;
                }
                let index = ((bits >> (2 * i)) & 3) as usize;
                let mut color = palette[index];
                color[3] = (((alpha_bits >> (4 * i)) & 0xF) * 17) as u8;
                let dst = (y * width + x) * 4;
                pixels[dst..dst + 4].copy_from_slice(&color);
            }
        }
    }
    Ok(pixels)
}

fn decode_bc3(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let blocks_x = width.div_ceil(4);
    let blocks_y = height.div_ceil(4);
    if data.len() < blocks_x * blocks_y * 16 {
        return Err("DXT5 texture is truncated".into());
    }
    let mut pixels = vec![0u8; width * height * 4];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let offset = (by * blocks_x + bx) * 16;
            let block = &data[offset..offset + 16];
            let a0 = block[0] as u16;
            let a1 = block[1] as u16;
            let mut alpha_palette = [0u8; 8];
            alpha_palette[0] = a0 as u8;
            alpha_palette[1] = a1 as u8;
            if a0 > a1 {
                for (i, alpha) in alpha_palette.iter_mut().enumerate().skip(2) {
                    let w = (i - 1) as u16;
                    *alpha = (((8 - w) * a0 + w * a1 + 3) / 7) as u8;
                }
            } else {
                for (i, alpha) in alpha_palette.iter_mut().enumerate().take(6).skip(2) {
                    let w = (i - 1) as u16;
                    *alpha = (((6 - w) * a0 + w * a1 + 2) / 5) as u8;
                }
                alpha_palette[6] = 0;
                alpha_palette[7] = 255;
            }
            let mut alpha_bits = 0u64;
            for (i, &byte) in block[2..8].iter().enumerate() {
                alpha_bits |= (byte as u64) << (8 * i);
            }
            let (palette, bits) = color_block(&block[8..16], true);
            for i in 0..16 {
                let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                if x >= width || y >= height {
                    continue;
                }
                let index = ((bits >> (2 * i)) & 3) as usize;
                let alpha_index = ((alpha_bits >> (3 * i)) & 7) as usize;
                let mut color = palette[index];
                color[3] = alpha_palette[alpha_index];
                let dst = (y * width + x) * 4;
                pixels[dst..dst + 4].copy_from_slice(&color);
            }
        }
    }
    Ok(pixels)
}

/// Decodes the 8-byte colour part of a BC block into four RGBA entries and
/// the 16 two-bit pixel indices. BC2/BC3 always use four-colour mode.
fn color_block(block: &[u8], force_four_color: bool) -> ([[u8; 4]; 4], u32) {
    let c0 = u16::from_le_bytes([block[0], block[1]]);
    let c1 = u16::from_le_bytes([block[2], block[3]]);
    let bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    let rgb0 = rgb565(c0);
    let rgb1 = rgb565(c1);
    let mut palette = [[0u8; 4]; 4];
    palette[0] = [rgb0[0], rgb0[1], rgb0[2], 255];
    palette[1] = [rgb1[0], rgb1[1], rgb1[2], 255];
    if force_four_color || c0 > c1 {
        palette[2] = [
            ((2 * rgb0[0] as u16 + rgb1[0] as u16 + 1) / 3) as u8,
            ((2 * rgb0[1] as u16 + rgb1[1] as u16 + 1) / 3) as u8,
            ((2 * rgb0[2] as u16 + rgb1[2] as u16 + 1) / 3) as u8,
            255,
        ];
        palette[3] = [
            ((rgb0[0] as u16 + 2 * rgb1[0] as u16 + 1) / 3) as u8,
            ((rgb0[1] as u16 + 2 * rgb1[1] as u16 + 1) / 3) as u8,
            ((rgb0[2] as u16 + 2 * rgb1[2] as u16 + 1) / 3) as u8,
            255,
        ];
    } else {
        palette[2] = [
            ((rgb0[0] as u16 + rgb1[0] as u16) / 2) as u8,
            ((rgb0[1] as u16 + rgb1[1] as u16) / 2) as u8,
            ((rgb0[2] as u16 + rgb1[2] as u16) / 2) as u8,
            255,
        ];
        palette[3] = [0, 0, 0, 0];
    }
    (palette, bits)
}

fn rgb565(value: u16) -> [u8; 3] {
    let r = ((value >> 11) & 0x1F) as u8;
    let g = ((value >> 5) & 0x3F) as u8;
    let b = (value & 0x1F) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    ]
}

fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dds_header(
        width: u32,
        height: u32,
        pixel_flags: u32,
        fourcc: &[u8; 4],
        bit_count: u32,
        masks: [u32; 4],
    ) -> Vec<u8> {
        let mut data = vec![0u8; HEADER_LEN];
        data[..4].copy_from_slice(b"DDS ");
        data[4..8].copy_from_slice(&124u32.to_le_bytes());
        data[12..16].copy_from_slice(&height.to_le_bytes());
        data[16..20].copy_from_slice(&width.to_le_bytes());
        data[76..80].copy_from_slice(&32u32.to_le_bytes());
        data[80..84].copy_from_slice(&pixel_flags.to_le_bytes());
        data[84..88].copy_from_slice(fourcc);
        data[88..92].copy_from_slice(&bit_count.to_le_bytes());
        for (i, mask) in masks.iter().enumerate() {
            let start = 92 + i * 4;
            data[start..start + 4].copy_from_slice(&mask.to_le_bytes());
        }
        data
    }

    #[test]
    fn decodes_uncompressed_rgba_and_rgb565() {
        let mut data = dds_header(
            2,
            1,
            DDPF_RGB | 1,
            &[0; 4],
            32,
            [0x00FF0000, 0x0000FF00, 0x000000FF, 0xFF000000],
        );
        // BGRA in memory: blue, green, red, half alpha.
        data.extend_from_slice(&[255, 0, 0, 128, 0, 255, 0, 255]);
        let image = decode(&data).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(&image.pixels[..8], &[0, 0, 255, 128, 0, 255, 0, 255]);

        // 16-bit 4444: A=0xF R=0x4 G=0x2 B=0x1 -> 255, 68, 34, 17.
        let mut data = dds_header(1, 1, DDPF_RGB | 1, &[0; 4], 16, [0xF00, 0xF0, 0xF, 0xF000]);
        data.extend_from_slice(&0xF421u16.to_le_bytes());
        let image = decode(&data).unwrap();
        assert_eq!(&image.pixels[..4], &[68, 34, 17, 255]);
    }

    #[test]
    fn decodes_dxt1_four_colour_and_transparent_modes() {
        let mut data = dds_header(4, 4, DDPF_FOURCC, b"DXT1", 0, [0; 4]);
        // Block 1: opaque red (0xF800) > green (0x07E0), indices 0,1,2,3 repeating.
        let bits: u32 = 0b11_10_01_00u32.wrapping_mul(0x0101_0101);
        data.extend_from_slice(&0xF800u16.to_le_bytes());
        data.extend_from_slice(&0x07E0u16.to_le_bytes());
        data.extend_from_slice(&bits.to_le_bytes());
        let image = decode(&data).unwrap();
        let px = |x: usize, y: usize| {
            let i = (y * 4 + x) * 4;
            [
                image.pixels[i],
                image.pixels[i + 1],
                image.pixels[i + 2],
                image.pixels[i + 3],
            ]
        };
        assert_eq!(px(0, 0), [255, 0, 0, 255]);
        assert_eq!(px(1, 0), [0, 255, 0, 255]);
        assert_eq!(px(2, 0), [170, 85, 0, 255]);
        assert_eq!(px(3, 0), [85, 170, 0, 255]);
        assert_eq!(px(0, 1), [255, 0, 0, 255]);
        assert_eq!(px(2, 1), [170, 85, 0, 255]);

        // Block 2: c0 <= c1 enables the transparent index 3 (black).
        let mut data = dds_header(4, 4, DDPF_FOURCC, b"DXT1", 0, [0; 4]);
        data.extend_from_slice(&0x07E0u16.to_le_bytes());
        data.extend_from_slice(&0xF800u16.to_le_bytes());
        data.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        let image = decode(&data).unwrap();
        assert_eq!(&image.pixels[..4], &[0, 0, 0, 0]);
    }

    #[test]
    fn decodes_dxt5_alpha_endpoints() {
        let mut data = dds_header(4, 4, DDPF_FOURCC, b"DXT5", 0, [0; 4]);
        // Alpha: a0=200 > a1=100, all pixels use index 1 -> 100.
        // Colour: white (0xFFFF) > black (0x0000), all indices 0 -> white.
        data.extend_from_slice(&[200, 100, 0x01, 0, 0, 0, 0, 0]);
        data.extend_from_slice(&0xFFFFu16.to_le_bytes());
        data.extend_from_slice(&0x0000u16.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        let image = decode(&data).unwrap();
        assert_eq!(&image.pixels[..4], &[255, 255, 255, 100]);
    }
}
