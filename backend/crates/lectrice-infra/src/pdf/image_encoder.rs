//! Rendered figures to files: PNG keeps drawings and screenshots exact; a photo is far smaller as JPEG.

use lectrice_domain::{AppError, AppResult, ErrorName, ImageFormat};

const JPEG_QUALITY: u8 = 85;
/// PNG files above this many bytes per pixel hold a photo.
const MAX_PNG_BYTES_PER_PIXEL: f32 = 0.6;
/// A small file stays PNG whatever it shows.
const SMALL_PNG_BYTES: usize = 60 * 1024;

/// In a photo nearly every pixel differs from the one beside it; in a drawing or a screenshot few do.
const MIN_PHOTO_CHANGES: f32 = 0.6;
/// Every so many rows are looked at.
const SAMPLED_ROWS: usize = 16;
const RGB_BYTES: usize = 3;

/// `rgb` holds `width * height` pixels of three bytes.
pub fn encode(width: u16, height: u16, rgb: &[u8]) -> AppResult<(ImageFormat, Vec<u8>)> {
    if is_photo(width, rgb) {
        return Ok((ImageFormat::Jpeg, encode_jpeg(width, height, rgb)?));
    }
    let png = encode_png(width, height, rgb)?;
    let pixels = f32::from(width) * f32::from(height);
    if png.len() <= SMALL_PNG_BYTES || png.len() as f32 <= pixels * MAX_PNG_BYTES_PER_PIXEL {
        return Ok((ImageFormat::Png, png));
    }
    let jpeg = encode_jpeg(width, height, rgb)?;
    Ok(if jpeg.len() < png.len() { (ImageFormat::Jpeg, jpeg) } else { (ImageFormat::Png, png) })
}

/// Trying a photo as PNG first takes many times longer than writing the JPEG.
fn is_photo(width: u16, rgb: &[u8]) -> bool {
    let mut compared = 0_usize;
    let mut changed = 0_usize;
    if rgb.len() <= SMALL_PNG_BYTES {
        return false;
    }
    for row in rgb.chunks_exact(usize::from(width) * RGB_BYTES).step_by(SAMPLED_ROWS) {
        let pixels = row.as_chunks::<RGB_BYTES>().0;
        compared += pixels.len().saturating_sub(1);
        changed += pixels.windows(2).filter(|pair| pair[0] != pair[1]).count();
    }
    compared > 0 && changed as f32 >= compared as f32 * MIN_PHOTO_CHANGES
}

fn encode_png(width: u16, height: u16, rgb: &[u8]) -> AppResult<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, u32::from(width), u32::from(height));
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Balanced);
    let mut writer = encoder.write_header().map_err(encoding_failed)?;
    writer.write_image_data(rgb).map_err(encoding_failed)?;
    writer.finish().map_err(encoding_failed)?;
    Ok(bytes)
}

fn encode_jpeg(width: u16, height: u16, rgb: &[u8]) -> AppResult<Vec<u8>> {
    let mut bytes = Vec::new();
    jpeg_encoder::Encoder::new(&mut bytes, JPEG_QUALITY).encode(rgb, width, height, jpeg_encoder::ColorType::Rgb).map_err(encoding_failed)?;
    Ok(bytes)
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const JPEG_START: [u8; 2] = [0xFF, 0xD8];
/// The JPEG segments that hold the size: baseline, extended and progressive.
const JPEG_SIZES: std::ops::RangeInclusive<u8> = 0xC0..=0xC2;

/// The width and height an encoded picture says it has, from its header alone. `None` when it isn't a file of this format.
pub fn encoded_size(format: ImageFormat, file: &[u8]) -> Option<(u32, u32)> {
    match format {
        ImageFormat::Png => {
            let (width, rest) = file.strip_prefix(PNG_SIGNATURE)?.split_first_chunk()?;
            Some((u32::from_be_bytes(*width), u32::from_be_bytes(*rest.first_chunk()?)))
        }
        ImageFormat::Jpeg => jpeg_size(file.strip_prefix(&JPEG_START)?),
    }
}

/// Goes from segment to segment: `FF`, its kind, its length with the two bytes of the length.
fn jpeg_size(mut segments: &[u8]) -> Option<(u32, u32)> {
    loop {
        let [0xFF, kind, high, low, body @ ..] = segments else { return None };
        if JPEG_SIZES.contains(kind) {
            let [_precision, height_high, height_low, width_high, width_low, ..] = body else { return None };
            return Some((u32::from(u16::from_be_bytes([*width_high, *width_low])), u32::from(u16::from_be_bytes([*height_high, *height_low]))));
        }
        segments = body.get(usize::from(u16::from_be_bytes([*high, *low])).checked_sub(2)?..)?;
    }
}

fn encoding_failed(error: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::new(ErrorName::Internal).with_detail("cannot encode a figure").with_source(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: u16 = 300;

    fn picture(pixel: impl Fn(usize) -> u8) -> Vec<u8> {
        (0..usize::from(SIDE) * usize::from(SIDE) * 3).map(pixel).collect()
    }

    #[test]
    fn flat_drawings_are_png_and_noisy_photos_are_jpeg() {
        let (format, bytes) = encode(SIDE, SIDE, &picture(|index| if index % 900 < 450 { 255 } else { 30 })).unwrap();
        assert_eq!(format, ImageFormat::Png);
        assert!(bytes.starts_with(b"\x89PNG"));
        let noise = |index: usize| {
            let mixed = (index as u32 ^ 0x5bd1).wrapping_mul(2_654_435_761);
            ((mixed ^ (mixed >> 15)).wrapping_mul(2_246_822_519) >> 13) as u8
        };
        let (format, bytes) = encode(SIDE, SIDE, &picture(noise)).unwrap();
        assert_eq!(format, ImageFormat::Jpeg);
        assert!(bytes.starts_with(&[0xFF, 0xD8]));
    }

    #[test]
    fn a_picture_says_its_size_and_anything_else_says_nothing() {
        let pixels = vec![9; 40 * 25 * RGB_BYTES];
        let files = [(ImageFormat::Png, encode_png(40, 25, &pixels).unwrap()), (ImageFormat::Jpeg, encode_jpeg(40, 25, &pixels).unwrap())];
        for (format, file) in &files {
            assert_eq!(encoded_size(*format, file), Some((40, 25)));
            for end in 0..24 {
                assert_eq!(encoded_size(*format, &file[..end]), None, "{format:?} cut at {end}");
            }
        }
        assert_eq!(encoded_size(ImageFormat::Jpeg, &files[0].1), None);
        assert_eq!(encoded_size(ImageFormat::Png, &files[1].1), None);
        assert_eq!(encoded_size(ImageFormat::Jpeg, &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0xFF, 0xC0]), None, "a segment without a length");
        assert_eq!(encoded_size(ImageFormat::Jpeg, &[0xFF, 0xD8, 0xFF, 0xE0, 0xFF, 0xFF, 1]), None, "a segment past the end");
    }
}
