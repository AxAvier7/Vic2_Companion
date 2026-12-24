//! Minimal TGA decoder (colour-mapped, true-colour and greyscale; raw + RLE).
//! Ported from VickyWarAnalyzer's `TgaReader`; returns RGBA pixels.

#[derive(Debug, Clone)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// Row-major, top-left origin, 4 bytes per pixel (R, G, B, A).
    pub pixels: Vec<u8>,
}

pub fn decode(data: &[u8]) -> Result<RgbaImage, String> {
    if data.len() < 18 {
        return Err("TGA too short".into());
    }
    let id_length = data[0] as usize;
    let color_map_type = data[1];
    let image_type = data[2];
    let color_map_length = read_u16(data, 5) as usize;
    let color_map_depth = data[7];
    let width = read_u16(data, 12) as usize;
    let height = read_u16(data, 14) as usize;
    let pixel_depth = data[16];
    let descriptor = data[17];

    if width == 0 || height == 0 {
        return Err("TGA without usable dimensions".into());
    }
    if color_map_type != 0 && color_map_type != 1 {
        return Err(format!("Unknown TGA colour map type {color_map_type}"));
    }

    let mut position = 18 + id_length;
    let mut palette: Vec<u32> = Vec::new();
    if color_map_type == 1 {
        let entry_size = (color_map_depth as usize / 8).max(1);
        palette.resize(color_map_length, 0);
        for entry in palette.iter_mut() {
            *entry = read_pixel(data, position, color_map_depth)?;
            position += entry_size;
        }
    }

    let pixel_count = width.checked_mul(height).ok_or("TGA dimensions overflow")?;
    let mut argb = vec![0u32; pixel_count];
    let color_mapped = image_type == 1 || image_type == 9;
    let bytes_per_pixel = (pixel_depth as usize).div_ceil(8);

    match image_type {
        1..=3 => {
            for slot in argb.iter_mut() {
                if color_mapped {
                    let idx = *data.get(position).ok_or("TGA truncated palette index")? as usize;
                    *slot = *palette.get(idx).ok_or("TGA palette index out of range")?;
                    position += 1;
                } else {
                    *slot = read_pixel(data, position, pixel_depth)?;
                    position += bytes_per_pixel;
                }
            }
        }
        9..=11 => {
            let mut index = 0usize;
            while index < pixel_count && position < data.len() {
                let packet = *data.get(position).ok_or("TGA truncated")?;
                position += 1;
                let count = (packet as usize & 0x7F) + 1;
                if packet & 0x80 != 0 {
                    let value = if color_mapped {
                        let idx = *data.get(position).ok_or("TGA truncated")? as usize;
                        position += 1;
                        *palette.get(idx).ok_or("TGA palette index out of range")?
                    } else {
                        let v = read_pixel(data, position, pixel_depth)?;
                        position += bytes_per_pixel;
                        v
                    };
                    for _ in 0..count {
                        if index >= pixel_count {
                            break;
                        }
                        argb[index] = value;
                        index += 1;
                    }
                } else {
                    for _ in 0..count {
                        if index >= pixel_count {
                            break;
                        }
                        if color_mapped {
                            let idx = *data.get(position).ok_or("TGA truncated")? as usize;
                            position += 1;
                            argb[index] =
                                *palette.get(idx).ok_or("TGA palette index out of range")?;
                        } else {
                            argb[index] = read_pixel(data, position, pixel_depth)?;
                            position += bytes_per_pixel;
                        }
                        index += 1;
                    }
                }
            }
        }
        other => return Err(format!("Unknown TGA image type {other}")),
    }

    let top_left = descriptor & 0x20 != 0;
    let mut pixels = vec![0u8; pixel_count * 4];
    for y in 0..height {
        let src_row = if top_left { y } else { height - 1 - y };
        for x in 0..width {
            let value = argb[src_row * width + x];
            let dst = (y * width + x) * 4;
            pixels[dst] = ((value >> 16) & 0xFF) as u8;
            pixels[dst + 1] = ((value >> 8) & 0xFF) as u8;
            pixels[dst + 2] = (value & 0xFF) as u8;
            pixels[dst + 3] = ((value >> 24) & 0xFF) as u8;
        }
    }

    Ok(RgbaImage {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}

fn read_u16(data: &[u8], pos: usize) -> u16 {
    (data[pos] as u16) | ((data[pos + 1] as u16) << 8)
}

fn read_pixel(data: &[u8], pos: usize, depth: u8) -> Result<u32, String> {
    let needed = if depth <= 8 {
        1
    } else {
        (depth as usize).div_ceil(8)
    };
    if pos + needed > data.len() {
        return Err("TGA ends in the middle of a pixel".into());
    }
    let first = data[pos] as u32;
    let second = if pos + 1 < data.len() {
        data[pos + 1] as u32
    } else {
        0
    };
    let third = if pos + 2 < data.len() {
        data[pos + 2] as u32
    } else {
        0
    };
    match depth {
        0..=8 => Ok(0xFF00_0000 | (first << 16) | (first << 8) | first),
        15 | 16 => {
            let value = first | (second << 8);
            let r = expand5((value >> 10) & 0x1F);
            let g = expand5((value >> 5) & 0x1F);
            let b = expand5(value & 0x1F);
            Ok(0xFF00_0000 | (r << 16) | (g << 8) | b)
        }
        24 => Ok(0xFF00_0000 | (third << 16) | (second << 8) | first),
        32 => {
            let alpha = data[pos + 3] as u32;
            Ok((alpha << 24) | (third << 16) | (second << 8) | first)
        }
        other => Err(format!("Unknown TGA pixel depth {other}")),
    }
}

fn expand5(value: u32) -> u32 {
    (value << 3) | (value >> 2)
}

/// Encodes RGBA pixels as a PNG using uncompressed (stored) deflate blocks.
/// Flags are tiny (usually 20x13 to 93x60), so this keeps the core free of
/// compression dependencies while producing valid PNG files for the UI.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let expected = width as usize * height as usize * 4;
    let pixels = if rgba.len() >= expected {
        &rgba[..expected]
    } else {
        // Defensive: pad short buffers with transparent pixels.
        return encode_png_padded(width, height, rgba);
    };

    let mut out = Vec::with_capacity(pixels.len() / 2 + 128);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, no interlace
    write_chunk(&mut out, b"IHDR", &ihdr);

    let row_bytes = width as usize * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for row in pixels.chunks(row_bytes) {
        raw.push(0); // filter type: None
        raw.extend_from_slice(row);
    }

    // zlib stream with stored deflate blocks.
    let mut z = Vec::with_capacity(raw.len() + 32);
    z.extend_from_slice(&[0x78, 0x01]);
    let mut pos = 0usize;
    loop {
        let remaining = raw.len() - pos;
        let len = remaining.min(65535);
        let is_last = pos + len == raw.len();
        z.push(if is_last { 1 } else { 0 });
        let len16 = len as u16;
        z.extend_from_slice(&len16.to_le_bytes());
        z.extend_from_slice(&(!len16).to_le_bytes());
        z.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
        if is_last {
            break;
        }
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    write_chunk(&mut out, b"IDAT", &z);
    write_chunk(&mut out, b"IEND", &[]);
    out
}

fn encode_png_padded(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let expected = width as usize * height as usize * 4;
    let mut padded = vec![0u8; expected];
    let copy = rgba.len().min(expected);
    padded[..copy].copy_from_slice(&rgba[..copy]);
    encode_png(width, height, &padded)
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32_update(crc32_update(0xFFFF_FFFF, kind), data) ^ 0xFFFF_FFFF;
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32_update(crc: u32, bytes: &[u8]) -> u32 {
    let mut c = crc;
    for &byte in bytes {
        c ^= byte as u32;
        for _ in 0..8 {
            let mask = (c & 1).wrapping_neg();
            c = (c >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    c
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in bytes {
        a = (a + byte as u32) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_uncompressed_24bit_top_left() {
        // 2x1: red, green. Header: image type 2, 24 bpp, top-left descriptor.
        let mut data = vec![0u8; 18];
        data[2] = 2;
        data[12] = 2;
        data[14] = 1;
        data[16] = 24;
        data[17] = 0x20;
        data.extend_from_slice(&[0, 0, 255, 0, 255, 0]);
        let img = decode(&data).unwrap();
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(&img.pixels[0..8], &[255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn encodes_valid_png_structure() {
        let png = encode_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        // First chunk: IHDR length 13, type IHDR, width 2, height 1.
        assert_eq!(&png[8..12], &13u32.to_be_bytes());
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..20], &2u32.to_be_bytes());
        assert_eq!(&png[20..24], &1u32.to_be_bytes());
        // Verify IHDR CRC independently: CRC32("IHDR" + data).
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in &png[12..29] {
            crc ^= byte as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        crc ^= 0xFFFF_FFFF;
        assert_eq!(&png[29..33], &crc.to_be_bytes());
        assert_eq!(
            &png[png.len() - 12..],
            &[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]
        );
    }

    #[test]
    fn decodes_rle_32bit_bottom_left() {
        let mut data = vec![0u8; 18];
        data[2] = 10;
        data[12] = 1;
        data[14] = 2;
        data[16] = 32;
        // RLE packet: repeat 2 pixels of RGBA (10, 20, 30, 255)
        data.push(0x81);
        data.extend_from_slice(&[10, 20, 30, 255]);
        let img = decode(&data).unwrap();
        assert_eq!(img.pixels.len(), 8);
        // TGA stores BGRA; RGBA output is (30, 20, 10, 255).
        assert_eq!(&img.pixels[0..4], &[30, 20, 10, 255]);
    }
}
