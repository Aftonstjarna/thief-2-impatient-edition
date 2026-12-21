use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ColorType, ImageEncoder, ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

fn u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn extract_channel(px: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let bits = (mask >> shift).count_ones();
    let val = (px & mask) >> shift;
    if bits >= 8 {
        (val >> (bits - 8)) as u8
    } else if bits == 0 {
        0
    } else {
        ((val * 255) / ((1 << bits) - 1)) as u8
    }
}

fn decode_padded_dxt_dds(dds_bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    // Support compressed DXT textures whose frame size differs from stored 4x4 blocks:
    // decode the padded block dimensions, then crop back to the frame size.
    // (DX10 BC1-3 headers are not handled here and are unused in Thief FMs.)
    let padded_width = width.checked_add(3).ok_or("DDS width overflow")? & !3;
    let padded_height = height.checked_add(3).ok_or("DDS height overflow")? & !3;
    let mut padded = dds_bytes.to_vec();
    padded[12..16].copy_from_slice(&padded_height.to_le_bytes());
    padded[16..20].copy_from_slice(&padded_width.to_le_bytes());
    let decoded = image::load_from_memory_with_format(&padded, ImageFormat::Dds)
        .map_err(|e| format!("DDS decode failed: {}", e))?
        .to_rgba8();
    let cropped = image::imageops::crop_imm(&decoded, 0, 0, width, height).to_image();
    encode_rgba_png(width, height, cropped.as_raw())
}

fn decode_uncompressed_rgb_dds(
    dds_bytes: &[u8],
    width: u32,
    height: u32,
    pf_flags: u32,
    bpp: u32,
) -> Result<Vec<u8>, String> {
    let r_mask = u32_le(dds_bytes, 92);
    let g_mask = u32_le(dds_bytes, 96);
    let b_mask = u32_le(dds_bytes, 100);
    let a_mask = u32_le(dds_bytes, 104);

    let bytes_per_pixel = (bpp / 8) as usize;
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "DDS dimensions overflow".to_string())?;
    let expected = pixel_count
        .checked_mul(bytes_per_pixel)
        .ok_or_else(|| "DDS dimensions overflow".to_string())?;
    let rgba_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| "DDS dimensions overflow".to_string())?;

    let pixels = &dds_bytes[128..];
    if pixels.len() < expected {
        return Err(format!(
            "Truncated {}-bit DDS ({}x{}, need {} bytes, got {})",
            bpp,
            width,
            height,
            expected,
            pixels.len()
        ));
    }

    let has_alpha =
        (pf_flags & 0x01) != 0 && a_mask != 0 && (bpp == 32 || (a_mask & 0xFF00_0000) == 0);
    let mut rgba = Vec::with_capacity(rgba_len);
    for chunk in pixels[..expected].chunks_exact(bytes_per_pixel) {
        let b3 = if bytes_per_pixel == 4 { chunk[3] } else { 0 };
        let px = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], b3]);
        rgba.push(extract_channel(px, r_mask));
        rgba.push(extract_channel(px, g_mask));
        rgba.push(extract_channel(px, b_mask));
        rgba.push(if has_alpha { extract_channel(px, a_mask) } else { 255 });
    }
    encode_rgba_png(width, height, &rgba)
}

/// Converts a .dds image (including uncompressed 24/32-bit RGB/BGRA which
/// crashes Thief1Remastered.exe at 0x1409cc629) into lossless RGBA8 PNG bytes.
pub fn dds_to_png(dds_bytes: &[u8]) -> Result<Vec<u8>, String> {
    if dds_bytes.len() >= 128 && &dds_bytes[0..4] == b"DDS " && u32_le(dds_bytes, 4) == 124 {
        let height = u32_le(dds_bytes, 12);
        let width = u32_le(dds_bytes, 16);
        let pf_flags = u32_le(dds_bytes, 80);
        let bpp = u32_le(dds_bytes, 88);

        if (pf_flags & 0x04) != 0
            && matches!(&dds_bytes[84..88], b"DXT1" | b"DXT3" | b"DXT5")
            && width > 0
            && height > 0
            && (!width.is_multiple_of(4) || !height.is_multiple_of(4))
        {
            return decode_padded_dxt_dds(dds_bytes, width, height);
        }

        let is_uncompressed_rgb = (pf_flags & 0x40) != 0 && (pf_flags & 0x04) == 0;
        if is_uncompressed_rgb && (bpp == 24 || bpp == 32) && width > 0 && height > 0 {
            return decode_uncompressed_rgb_dds(dds_bytes, width, height, pf_flags, bpp);
        }
    }

    let img = image::load_from_memory_with_format(dds_bytes, ImageFormat::Dds)
        .map_err(|e| format!("DDS decode failed: {}", e))?
        .to_rgba8();
    encode_rgba_png(img.width(), img.height(), img.as_raw())
}

pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let enc = PngEncoder::new(Cursor::new(&mut out));
    enc.write_image(rgba, width, height, ColorType::Rgba8.into())
        .map_err(|e| format!("PNG encode failed: {}", e))?;
    Ok(out)
}

/// Decodes ZSoft PCX (version 5: 8-bit 256-color paletted or 24-bit planar RGB) to RGBA8.
fn decode_pcx_internal(pcx: &[u8], pal0_transparent: bool) -> Result<RgbaImage, String> {
    if pcx.len() < 128 || pcx[0] != 0x0A {
        return Err("Not a valid PCX file".into());
    }
    let encoding = pcx[2];
    let bpp = pcx[3] as usize;
    let xmin = u16_le(pcx, 4) as i32;
    let ymin = u16_le(pcx, 6) as i32;
    let xmax = u16_le(pcx, 8) as i32;
    let ymax = u16_le(pcx, 10) as i32;
    let nplanes = pcx[65] as usize;
    let bytes_per_line = u16_le(pcx, 66) as usize;

    let width = (xmax - xmin + 1).max(0) as usize;
    let height = (ymax - ymin + 1).max(0) as usize;
    if width == 0 || height == 0 || bytes_per_line == 0 {
        return Err("Invalid PCX dimensions".into());
    }

    let scanline_bytes = nplanes
        .checked_mul(bytes_per_line)
        .ok_or_else(|| "PCX dimensions overflow".to_string())?;
    let total_decoded = scanline_bytes
        .checked_mul(height)
        .ok_or_else(|| "PCX dimensions overflow".to_string())?;
    let mut decoded = Vec::with_capacity(total_decoded);
    let mut pos = 128usize;

    if encoding == 1 {
        while decoded.len() < total_decoded && pos < pcx.len() {
            let b = pcx[pos];
            pos += 1;
            if (b & 0xC0) == 0xC0 {
                let count = (b & 0x3F) as usize;
                let val = *pcx.get(pos).ok_or("Unexpected EOF in PCX RLE")?;
                pos += 1;
                let rem = total_decoded - decoded.len();
                decoded.resize(decoded.len() + count.min(rem), val);
            } else {
                decoded.push(b);
            }
        }
    } else {
        let avail = (pcx.len() - 128).min(total_decoded);
        decoded.extend_from_slice(&pcx[128..128 + avail]);
    }

    if decoded.len() < total_decoded {
        decoded.resize(total_decoded, 0);
    }

    let mut img = RgbaImage::new(width as u32, height as u32);
    if bpp == 8 && nplanes == 1 {
        if pcx.len() < 769 || pcx[pcx.len() - 769] != 0x0C {
            return Err("Missing 256-color VGA palette marker in 8-bit PCX".into());
        }
        let pal = &pcx[pcx.len() - 768..];
        for y in 0..height {
            let row = &decoded[y * scanline_bytes..];
            for (x, &pix) in row.iter().enumerate().take(width) {
                let px = if pal0_transparent && pix == 0 {
                    Rgba([0, 0, 0, 0])
                } else {
                    let idx = pix as usize * 3;
                    Rgba([pal[idx], pal[idx + 1], pal[idx + 2], 255])
                };
                img.put_pixel(x as u32, y as u32, px);
            }
        }
        Ok(img)
    } else if bpp == 8 && nplanes == 3 {
        for y in 0..height {
            let row = &decoded[y * scanline_bytes..];
            for x in 0..width {
                img.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([
                        row[x],
                        row[bytes_per_line + x],
                        row[bytes_per_line * 2 + x],
                        255,
                    ]),
                );
            }
        }
        Ok(img)
    } else {
        Err(format!("Unsupported PCX format (bpp={}, planes={})", bpp, nplanes))
    }
}

pub fn decode_pcx_to_rgba(pcx: &[u8]) -> Result<RgbaImage, String> {
    decode_pcx_internal(pcx, false)
}

pub fn decode_pcx_to_rgba_pal0_transparent(pcx: &[u8]) -> Result<RgbaImage, String> {
    decode_pcx_internal(pcx, true)
}

/// Converts a Thief II automap room highlight PCX (which uses palette index 0
/// as chroma-key transparency) into a PNG safe for Remastered's premultiplied-alpha
/// automap renderer. When the sibling map page and `PxxxRA.BIN` rect are available
/// and in bounds, the highlight is composited onto a cropped opaque patch of the page.
pub fn composite_map_highlight_pcx_to_png(
    highlight_pcx: &[u8],
    page_rgba: Option<&RgbaImage>,
    rect: Option<(i16, i16, i16, i16)>,
) -> Result<Vec<u8>, String> {
    let hl = decode_pcx_to_rgba_pal0_transparent(highlight_pcx)?;

    if let (Some(page), Some((x1, y1, x2, y2))) = (page_rgba, rect) {
        if x1 >= 0
            && y1 >= 0
            && x2 > x1
            && y2 > y1
            && (x2 as u32) <= page.width()
            && (y2 as u32) <= page.height()
        {
            let rw = (x2 - x1) as u32;
            let rh = (y2 - y1) as u32;
            let mut patch = image::imageops::crop_imm(page, x1 as u32, y1 as u32, rw, rh).to_image();
            for p in patch.pixels_mut() {
                p[3] = 255;
            }
            let hl_fit = if hl.width() != rw || hl.height() != rh {
                image::imageops::resize(&hl, rw, rh, FilterType::Nearest)
            } else {
                hl
            };
            for y in 0..rh {
                for x in 0..rw {
                    let hp = *hl_fit.get_pixel(x, y);
                    if hp[3] > 0 {
                        patch.put_pixel(x, y, Rgba([hp[0], hp[1], hp[2], 255]));
                    }
                }
            }
            return encode_rgba_png(rw, rh, patch.as_raw());
        }
    }

    encode_rgba_png(hl.width(), hl.height(), hl.as_raw())
}

pub fn make_campaign_image_png(pcx_opt: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut canvas = RgbaImage::from_pixel(347, 187, Rgba([0, 0, 0, 255]));
    if let Some(img) = pcx_opt.and_then(|b| decode_pcx_to_rgba(b).ok()) {
        if img.width() > 0 && img.height() > 0 {
            let scale = (347.0_f64 / img.width() as f64).min(187.0_f64 / img.height() as f64);
            let nw = ((img.width() as f64 * scale).round() as u32).clamp(1, 347);
            let nh = ((img.height() as f64 * scale).round() as u32).clamp(1, 187);
            let resized = image::imageops::resize(&img, nw, nh, FilterType::Lanczos3);
            let x = ((347 - nw) / 2) as i64;
            let y = ((187 - nh) / 2) as i64;
            image::imageops::overlay(&mut canvas, &resized, x, y);
        }
    }
    encode_rgba_png(347, 187, canvas.as_raw())
}

pub fn resize_png_to_thumb(img_bytes: &[u8], is_pcx: bool) -> Result<Vec<u8>, String> {
    let rgba = if is_pcx {
        decode_pcx_to_rgba(img_bytes)?
    } else {
        image::load_from_memory(img_bytes)
            .map_err(|e| format!("Thumbnail decode error: {}", e))?
            .to_rgba8()
    };
    let resized = image::imageops::resize(&rgba, 264, 198, FilterType::Lanczos3);
    encode_rgba_png(264, 198, resized.as_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unusual_byte_groupings)]
    fn test_dxt_partial_edge_blocks() {
        let mut dds = vec![0u8; 128];
        dds[0..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[8..12].copy_from_slice(&0x1007u32.to_le_bytes());
        dds[12..16].copy_from_slice(&5u32.to_le_bytes());
        dds[16..20].copy_from_slice(&5u32.to_le_bytes());
        dds[76..80].copy_from_slice(&32u32.to_le_bytes());
        dds[80..84].copy_from_slice(&4u32.to_le_bytes());
        dds[84..88].copy_from_slice(b"DXT1");

        // 4 blocks
        for color in [
            0b11111_000000_00000u16, // red
            0b00000_111111_00000,    // green
            0b00000_000000_11111,    // blue
            0b11111_111111_11111,    // white
        ] {
            dds.extend_from_slice(&color.to_le_bytes());
            dds.extend_from_slice(&0u16.to_le_bytes());
            dds.extend_from_slice(&[0; 4]);
        }

        let png = dds_to_png(&dds).unwrap();

        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (5, 5));
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(4, 0).0, [0, 255, 0, 255]);
        assert_eq!(img.get_pixel(0, 4).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(4, 4).0, [255, 255, 255, 255]);
    }

    #[test]
    fn test_uncompressed_bgra_dds_to_png() {
        let mut dds = vec![0u8; 128 + 16]; // 2x2 BGRA
        dds[0..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[12..16].copy_from_slice(&2u32.to_le_bytes()); // h=2
        dds[16..20].copy_from_slice(&2u32.to_le_bytes()); // w=2
        dds[80..84].copy_from_slice(&0x41u32.to_le_bytes()); // DDPF_RGB | DDPF_ALPHAPIXELS
        dds[88..92].copy_from_slice(&32u32.to_le_bytes());
        dds[92..96].copy_from_slice(&0x00FF0000u32.to_le_bytes());
        dds[96..100].copy_from_slice(&0x0000FF00u32.to_le_bytes());
        dds[100..104].copy_from_slice(&0x000000FFu32.to_le_bytes());
        dds[104..108].copy_from_slice(&0xFF000000u32.to_le_bytes());
        // Pixel (0,0): B=10, G=20, R=200, A=128
        dds[128..132].copy_from_slice(&[10, 20, 200, 128]);
        let png = dds_to_png(&dds).expect("dds_to_png");
        let dec = image::load_from_memory(&png).expect("png decode").to_rgba8();
        assert_eq!(dec.dimensions(), (2, 2));
        assert_eq!(dec.get_pixel(0, 0).0, [200, 20, 10, 128]);
    }

    #[test]
    fn test_uncompressed_24bit_bgr_dds_to_png() {
        let mut dds = vec![0u8; 128 + 12]; // 2x2 BGR
        dds[0..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[12..16].copy_from_slice(&2u32.to_le_bytes()); // h=2
        dds[16..20].copy_from_slice(&2u32.to_le_bytes()); // w=2
        // Even if a faulty header sets DDPF_ALPHAPIXELS + upper-byte a_mask, 24-bpp stays opaque
        dds[80..84].copy_from_slice(&0x41u32.to_le_bytes());
        dds[88..92].copy_from_slice(&24u32.to_le_bytes());
        dds[92..96].copy_from_slice(&0x00FF0000u32.to_le_bytes());
        dds[96..100].copy_from_slice(&0x0000FF00u32.to_le_bytes());
        dds[100..104].copy_from_slice(&0x000000FFu32.to_le_bytes());
        dds[104..108].copy_from_slice(&0xFF000000u32.to_le_bytes());
        // Pixel (0,0): B=15, G=90, R=210; Pixel (1,1): B=250, G=12, R=34
        dds[128..131].copy_from_slice(&[15, 90, 210]);
        dds[137..140].copy_from_slice(&[250, 12, 34]);

        let png = dds_to_png(&dds).expect("dds_to_png 24-bit");
        let dec = image::load_from_memory(&png).expect("png decode").to_rgba8();
        assert_eq!(dec.dimensions(), (2, 2));
        assert_eq!(dec.get_pixel(0, 0).0, [210, 90, 15, 255]);
        assert_eq!(dec.get_pixel(1, 1).0, [34, 12, 250, 255]);
    }

    #[test]
    fn test_8bit_rle_pcx_and_thumb() {
        let mut pcx = vec![0u8; 128];
        pcx[0] = 0x0A;
        pcx[1] = 5;
        pcx[2] = 1;
        pcx[3] = 8;
        pcx[8..10].copy_from_slice(&3u16.to_le_bytes()); // width=4
        pcx[10..12].copy_from_slice(&1u16.to_le_bytes()); // height=2
        pcx[65] = 1;
        pcx[66..68].copy_from_slice(&4u16.to_le_bytes());
        pcx.extend_from_slice(&[0xC4, 1, 0xC4, 2]); // row0=idx1, row1=idx2
        pcx.push(0x0C);
        let mut pal = vec![0u8; 768];
        pal[3..6].copy_from_slice(&[250, 10, 20]);
        pal[6..9].copy_from_slice(&[30, 240, 40]);
        pcx.extend_from_slice(&pal);

        let img = decode_pcx_to_rgba(&pcx).expect("pcx decode");
        assert_eq!(img.dimensions(), (4, 2));
        assert_eq!(img.get_pixel(0, 0).0, [250, 10, 20, 255]);
        assert_eq!(img.get_pixel(3, 1).0, [30, 240, 40, 255]);

        let thumb = resize_png_to_thumb(&pcx, true).expect("thumb");
        let tdec = image::load_from_memory(&thumb).unwrap();
        assert_eq!((tdec.width(), tdec.height()), (264, 198));
    }

    #[test]
    fn test_campaign_image_aspect_fit() {
        // Pure black fallback when None
        let empty_png = make_campaign_image_png(None).expect("empty campaign image");
        let empty_dec = image::load_from_memory(&empty_png).unwrap().to_rgba8();
        assert_eq!(empty_dec.dimensions(), (347, 187));
        assert_eq!(empty_dec.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(empty_dec.get_pixel(173, 93).0, [0, 0, 0, 255]);

        // 300x168 uncompressed 8-bit PCX -> scales to 334x187 centered at x=6 (6px black side pillars)
        let mut pcx = vec![0u8; 128];
        pcx[0] = 0x0A;
        pcx[1] = 5;
        pcx[2] = 0; // uncompressed
        pcx[3] = 8;
        pcx[8..10].copy_from_slice(&299u16.to_le_bytes()); // width=300
        pcx[10..12].copy_from_slice(&167u16.to_le_bytes()); // height=168
        pcx[65] = 1;
        pcx[66..68].copy_from_slice(&300u16.to_le_bytes());
        pcx.resize(128 + 300 * 168, 1);
        pcx.push(0x0C);
        let mut pal = vec![0u8; 768];
        pal[3..6].copy_from_slice(&[220, 180, 90]);
        pcx.extend_from_slice(&pal);

        let png = make_campaign_image_png(Some(&pcx)).expect("logo campaign image");
        let dec = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(dec.dimensions(), (347, 187));
        assert_eq!(dec.get_pixel(0, 93).0, [0, 0, 0, 255]);
        assert_eq!(dec.get_pixel(346, 93).0, [0, 0, 0, 255]);
        assert_eq!(dec.get_pixel(173, 93).0, [220, 180, 90, 255]);
    }

    #[test]
    fn test_dds_and_pcx_reject_overflowing_headers() {
        let mut dds = vec![0u8; 128];
        dds[0..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        dds[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        dds[80..84].copy_from_slice(&0x40u32.to_le_bytes());
        dds[88..92].copy_from_slice(&32u32.to_le_bytes());
        assert!(dds_to_png(&dds).is_err());

        let mut pcx = vec![0u8; 128];
        pcx[0] = 0x0A;
        pcx[2] = 0;
        pcx[3] = 8;
        pcx[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
        pcx[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
        pcx[65] = 1;
        assert!(decode_pcx_to_rgba(&pcx).is_err());
    }

    fn build_8bit_rle_pcx(width: u16, height: u16, pixels: &[u8], pal0: [u8; 3], pal1: [u8; 3]) -> Vec<u8> {
        let mut pcx = vec![0u8; 128];
        pcx[0] = 0x0A;
        pcx[1] = 5;
        pcx[2] = 1;
        pcx[3] = 8;
        pcx[8..10].copy_from_slice(&(width - 1).to_le_bytes());
        pcx[10..12].copy_from_slice(&(height - 1).to_le_bytes());
        pcx[65] = 1;
        pcx[66..68].copy_from_slice(&width.to_le_bytes());
        for &p in pixels {
            pcx.push(p);
        }
        pcx.push(0x0C);
        let mut pal = vec![0u8; 768];
        pal[0..3].copy_from_slice(&pal0);
        pal[3..6].copy_from_slice(&pal1);
        pcx.extend_from_slice(&pal);
        pcx
    }

    #[test]
    fn test_map_highlight_composites_opaque_onto_page() {
        let mut page = RgbaImage::from_pixel(4, 4, Rgba([40, 50, 60, 255]));
        page.put_pixel(1, 2, Rgba([90, 80, 70, 255]));
        let hl_pcx = build_8bit_rle_pcx(
            2,
            2,
            &[0, 1, 1, 0],
            [100, 255, 5],
            [220, 200, 150],
        );

        let png = composite_map_highlight_pcx_to_png(&hl_pcx, Some(&page), Some((1, 1, 3, 3)))
            .expect("composite map highlight");
        let dec = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(dec.dimensions(), (2, 2));
        for p in dec.pixels() {
            assert_eq!(p[3], 255, "composited highlight must be fully opaque");
            assert_ne!([p[0], p[1], p[2]], [100, 255, 5], "pal[0] green must not leak");
        }
        assert_eq!(dec.get_pixel(0, 0).0, [40, 50, 60, 255]);
        assert_eq!(dec.get_pixel(1, 0).0, [220, 200, 150, 255]);
        assert_eq!(dec.get_pixel(0, 1).0, [220, 200, 150, 255]);
        assert_eq!(dec.get_pixel(1, 1).0, [40, 50, 60, 255]);

        // Verify mismatched highlight dimensions resize cleanly to rect size.
        let big_hl = build_8bit_rle_pcx(
            4,
            4,
            &[
                0, 0, 1, 1,
                0, 0, 1, 1,
                1, 1, 0, 0,
                1, 1, 0, 0,
            ],
            [100, 255, 5],
            [210, 190, 140],
        );
        let resized_png =
            composite_map_highlight_pcx_to_png(&big_hl, Some(&page), Some((0, 0, 2, 2)))
                .expect("composite resized highlight");
        let rdec = image::load_from_memory(&resized_png).unwrap().to_rgba8();
        assert_eq!(rdec.dimensions(), (2, 2));
        for p in rdec.pixels() {
            assert_eq!(p[3], 255);
        }
        assert_eq!(rdec.get_pixel(0, 0).0, [40, 50, 60, 255]);
        assert_eq!(rdec.get_pixel(1, 0).0, [210, 190, 140, 255]);
    }

    #[test]
    fn test_map_highlight_fallback_zeroes_pal0_rgb_and_alpha() {
        let hl_pcx = build_8bit_rle_pcx(
            2,
            2,
            &[0, 1, 0, 1],
            [100, 255, 5],
            [200, 180, 120],
        );
        let png = composite_map_highlight_pcx_to_png(&hl_pcx, None, None)
            .expect("fallback map highlight");
        let dec = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(dec.dimensions(), (2, 2));
        assert_eq!(dec.get_pixel(0, 0).0, [0, 0, 0, 0]);
        assert_eq!(dec.get_pixel(1, 0).0, [200, 180, 120, 255]);
        assert_eq!(dec.get_pixel(0, 1).0, [0, 0, 0, 0]);
        assert_eq!(dec.get_pixel(1, 1).0, [200, 180, 120, 255]);
    }
}
