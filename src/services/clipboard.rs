use std::borrow::Cow;

use arboard::{Clipboard, ImageData};
use image::RgbaImage;

use crate::{editor::document::Document, error::AppResult};

pub fn copy_document_image(document: &Document) -> AppResult<()> {
    let rendered = document.render_flattened()?;
    set_image(&mut Clipboard::new()?, rendered)
}

pub fn set_image(clipboard: &mut Clipboard, image: RgbaImage) -> AppResult<()> {
    let image = ImageData {
        width: image.width() as usize,
        height: image.height() as usize,
        bytes: Cow::Owned(image.into_raw()),
    };

    clipboard.set_image(image)?;
    Ok(())
}
