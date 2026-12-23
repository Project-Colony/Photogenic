//! Windows and macOS: the system keeps the copy.

use super::{CopyError, PasteError};
use crate::engine::open;
use arboard::{Clipboard, Error, ImageData};
use image::RgbaImage;

/// Copies a picture given as PNG.
pub fn copy(png: &[u8]) -> Result<(), CopyError> {
    let failed = |error: String| CopyError::Failed(error);
    let picture = open::decode(png).map_err(|error| failed(error.message()))?;
    let image = ImageData {
        width: picture.width() as usize,
        height: picture.height() as usize,
        bytes: picture.into_raw().into(),
    };
    Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_image(image))
        .map_err(|error| failed(error.to_string()))
}

/// The copied picture, or the copied file when it is one.
pub fn paste() -> Result<RgbaImage, PasteError> {
    let failed = |error: Error| PasteError::Failed(error.to_string());
    let mut clipboard = Clipboard::new().map_err(failed)?;
    match clipboard.get_image() {
        Ok(image) => {
            let (width, height) = (image.width as u32, image.height as u32);
            RgbaImage::from_raw(width, height, image.bytes.into_owned())
                .ok_or(PasteError::NoPicture)
        }
        Err(Error::ContentNotAvailable) => match clipboard.get().file_list() {
            Ok(files) => match &files[..] {
                [file] => open::file(file).map_err(PasteError::Open),
                _ => Err(PasteError::NoPicture),
            },
            Err(Error::ContentNotAvailable) => Err(PasteError::NoPicture),
            Err(error) => Err(failed(error)),
        },
        Err(error) => Err(failed(error)),
    }
}
