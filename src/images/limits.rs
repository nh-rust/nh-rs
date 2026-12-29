//! Bounds shared by the reader, full previews and offline thumbnail generation.

use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

use super::ImageError;

pub(super) const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;
const MAX_PIXELS: u64 = 32_000_000;
const PAGE_BUDGET: u64 = 256 * 1024 * 1024;

/// Recheck the number of bytes read even if the file grows after opening.
pub(super) fn read_file(path: &Path) -> Result<Vec<u8>, ImageError> {
    let file = File::open(path).map_err(|_| ImageError::Offline)?;
    let len = file.metadata().map_err(|_| ImageError::Offline)?.len();
    if len > MAX_FILE_BYTES as u64 {
        return Err(ImageError::TooLarge);
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ImageError::Offline)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ImageError::TooLarge);
    }
    Ok(bytes)
}

fn check_size(width: u32, height: u32, decoded: u64, encoded: usize) -> Result<(), ImageError> {
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE || pixels > MAX_PIXELS {
        return Err(ImageError::TooLarge);
    }
    // Conversion holds source + RGBA; resizing holds RGBA + at most one equally large output.
    let rgba = pixels * 4;
    let peak = decoded
        .max(rgba)
        .saturating_add(rgba)
        .saturating_add(encoded as u64);
    if peak > PAGE_BUDGET {
        return Err(ImageError::TooLarge);
    }
    Ok(())
}

fn decode_error(error: image::ImageError) -> ImageError {
    match error {
        image::ImageError::Limits(_) => ImageError::TooLarge,
        other => ImageError::Decode(other),
    }
}

/// Inspect actual decoder output before allocating the page or converting its pixels.
pub(crate) fn decode_page(bytes: &[u8]) -> Result<DynamicImage, ImageError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ImageError::TooLarge);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(PAGE_BUDGET - bytes.len() as u64);
    let mut reader = ImageReader::with_format(
        Cursor::new(bytes),
        image::guess_format(bytes).map_err(decode_error)?,
    );
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    check_size(width, height, decoder.total_bytes(), bytes.len())?;
    limits
        .reserve(decoder.total_bytes())
        .map_err(decode_error)?;
    decoder.set_limits(limits).map_err(decode_error)?;
    DynamicImage::from_decoder(decoder).map_err(decode_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_pixels_and_byte_budget_are_independent() {
        assert!(check_size(1, MAX_SIDE, 65536, 12).is_ok());
        assert!(check_size(MAX_SIDE + 1, 1, 0, 0).is_err());
        assert!(check_size(4000, 8000, 128_000_000, 0).is_ok());
        assert!(check_size(4001, 8000, 0, 0).is_err());
        assert!(check_size(4000, 8000, 256_000_000, 0).is_err());
        assert!(check_size(4000, 8000, 128_000_000, MAX_FILE_BYTES).is_err());
        assert!(check_size(1, 1, u64::MAX, 0).is_err());
    }

    #[test]
    fn reject_oversized_local_file_before_reading_it() {
        let file = tempfile::NamedTempFile::new().unwrap();
        file.as_file().set_len(MAX_FILE_BYTES as u64 + 1).unwrap();
        assert!(matches!(read_file(file.path()), Err(ImageError::TooLarge)));
    }

    #[test]
    fn actual_png_dimensions_are_checked_before_resizing() {
        let mut png = Cursor::new(Vec::new());
        DynamicImage::new_luma8(1, MAX_SIDE + 1)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        assert!(matches!(
            decode_page(png.get_ref()),
            Err(ImageError::TooLarge)
        ));
    }
}
