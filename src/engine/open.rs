//! Pictures that come from outside: a file, standard input, the clipboard.

use crate::i18n::{t, t_with};
use crate::shortcuts;
use crate::trouble;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits, RgbaImage};
use std::fs::File;
use std::io::{self, Cursor, IsTerminal, Read};
use std::panic;
use std::path::Path;

/// The most bytes read from a file, a pipe or the clipboard.
const MAX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_PIXELS: u64 = 200_000_000;

/// Why a picture cannot be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// The file or the pipe cannot be read.
    Unreadable(io::ErrorKind),
    /// Nothing is sent to standard input.
    NothingPiped,
    TooLarge,
    /// Not a PNG, JPEG or WebP picture.
    NotAPicture,
    /// One of these three, but cut or garbled.
    Damaged,
}

impl OpenError {
    pub fn message(&self) -> String {
        match self {
            Self::Unreadable(kind) => {
                t_with("open_unreadable", &[("reason", trouble::plain(*kind))])
            }
            Self::NothingPiped => t_with(
                "open_nothing_piped",
                &[("program", &shortcuts::program_in_shell())],
            ),
            Self::TooLarge => t("open_too_large").to_string(),
            Self::NotAPicture => t("open_not_a_picture").to_string(),
            Self::Damaged => t("open_damaged").to_string(),
        }
    }
}

pub fn file(path: &Path) -> Result<RgbaImage, OpenError> {
    file_up_to(path, MAX_PIXELS).map(|(picture, _)| picture)
}

/// The same with the bytes of the file.
pub fn with_bytes(path: &Path) -> Result<(RgbaImage, Vec<u8>), OpenError> {
    file_up_to(path, MAX_PIXELS)
}

/// The same for the photos of the pile, which nobody asked to open: a file
/// that would take a lot of memory is refused.
pub fn small_file(path: &Path) -> Result<RgbaImage, OpenError> {
    file_up_to(path, 40_000_000).map(|(picture, _)| picture)
}

fn file_up_to(path: &Path, max_pixels: u64) -> Result<(RgbaImage, Vec<u8>), OpenError> {
    let file = File::open(path).map_err(unreadable)?;
    if file.metadata().is_ok_and(|details| details.is_dir()) {
        return Err(OpenError::NotAPicture);
    }
    let bytes = read(file)?;
    Ok((decode_up_to(&bytes, max_pixels)?, bytes))
}

/// The picture that another program sends: `grim - | photogenic -`.
pub fn standard_input() -> Result<RgbaImage, OpenError> {
    let input = io::stdin();
    if input.is_terminal() {
        return Err(OpenError::NothingPiped);
    }
    let bytes = read(input.lock())?;
    if bytes.is_empty() {
        return Err(OpenError::NothingPiped);
    }
    decode(&bytes)
}

/// Reads everything up to the size limit.
pub fn read(source: impl Read) -> Result<Vec<u8>, OpenError> {
    let mut bytes = Vec::new();
    source
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(OpenError::TooLarge);
    }
    Ok(bytes)
}

fn unreadable(error: io::Error) -> OpenError {
    OpenError::Unreadable(trouble::noted("a picture cannot be read", &error))
}

/// The first frame of a picture, turned the way a camera held it.
///
/// shortcut: a colour profile is ignored, so a photo from a wide-gamut camera
/// looks a little dull. Convert it to sRGB if Photogenic gets used on photos.
pub fn decode(bytes: &[u8]) -> Result<RgbaImage, OpenError> {
    decode_up_to(bytes, MAX_PIXELS)
}

fn decode_up_to(bytes: &[u8], max_pixels: u64) -> Result<RgbaImage, OpenError> {
    // A decoder that panics on a hostile file only loses that picture.
    panic::catch_unwind(|| decode_now(bytes, max_pixels)).unwrap_or(Err(OpenError::Damaged))
}

fn decode_now(bytes: &[u8], max_pixels: u64) -> Result<RgbaImage, OpenError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| OpenError::Damaged)?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(max_pixels * 4);
    reader.limits(limits);

    let mut decoder = reader.into_decoder().map_err(open_error)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(OpenError::TooLarge);
    }
    if width == 0 || height == 0 {
        return Err(OpenError::Damaged);
    }
    let orientation = decoder.orientation().map_err(open_error)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(open_error)?;
    picture.apply_orientation(orientation);
    Ok(picture.into_rgba8())
}

fn open_error(error: ImageError) -> OpenError {
    match error {
        ImageError::Limits(_) => OpenError::TooLarge,
        ImageError::Unsupported(_) => OpenError::NotAPicture,
        _ => OpenError::Damaged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use image::{ImageFormat, RgbImage, Rgba};

    fn encoded(format: ImageFormat) -> Vec<u8> {
        let picture = RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 30]));
        let mut bytes = Cursor::new(Vec::new());
        picture.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn the_three_formats_open_whatever_the_name_of_the_file() {
        let folder = Folder::new("open");
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let path = folder.0.join("picture.txt");
            std::fs::write(&path, encoded(format)).unwrap();
            let picture = file(&path).unwrap();
            assert_eq!(picture.dimensions(), (40, 20), "{format:?}");
            assert!(picture.get_pixel(5, 5)[0] > 190, "{format:?}");
            assert_eq!(picture.get_pixel(5, 5)[3], 255, "{format:?}");
        }
        assert_eq!(
            file(&folder.0.join("missing.png")),
            Err(OpenError::Unreadable(io::ErrorKind::NotFound))
        );
    }

    #[test]
    fn transparency_is_kept() {
        let mut bytes = Cursor::new(Vec::new());
        RgbaImage::from_pixel(3, 3, Rgba([10, 200, 30, 77]))
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        let picture = decode(&bytes.into_inner()).unwrap();
        assert_eq!(picture.get_pixel(1, 1).0, [10, 200, 30, 77]);
    }

    #[test]
    fn what_is_not_a_whole_picture_is_refused() {
        assert_eq!(decode(b""), Err(OpenError::NotAPicture));
        assert_eq!(decode(b"just a text"), Err(OpenError::NotAPicture));
        let png = encoded(ImageFormat::Png);
        assert_eq!(decode(&png[..png.len() / 2]), Err(OpenError::Damaged));
    }

    /// A few hundred bytes can claim a picture of any size.
    #[test]
    fn a_huge_picture_is_refused_before_it_is_decoded() {
        let mut png = encoded(ImageFormat::Png);
        png[16..24].copy_from_slice(&[0, 0, 0x75, 0x30, 0, 0, 0x75, 0x30]);
        let checksum = crc32(&png[12..29]);
        png[29..33].copy_from_slice(&checksum.to_be_bytes());
        assert_eq!(decode(&png), Err(OpenError::TooLarge));
    }

    fn crc32(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(u32::MAX, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
            })
        })
    }

    /// A phone writes its pictures lying down and says how it was held.
    #[test]
    fn a_photo_is_turned_the_way_it_was_taken() {
        let jpeg = encoded(ImageFormat::Jpeg);
        let exif = [
            &[0xFF, 0xE1, 0x00, 0x22][..],
            b"Exif\0\0MM\0*\0\0\0\x08",
            &[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0],
        ]
        .concat();
        let turned = [&jpeg[..2], &exif, &jpeg[2..]].concat();
        assert_eq!(decode(&turned).unwrap().dimensions(), (20, 40));
    }
}
