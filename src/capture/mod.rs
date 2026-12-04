mod access;
mod displays;
mod picker;
mod portal;

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use image::{ImageFormat, RgbaImage};
use tempfile::NamedTempFile;

use crate::error::{AppResult, SnaptureError};

pub fn capture_region(runtime: &tokio::runtime::Runtime) -> AppResult<Option<RgbaImage>> {
    let layout = displays::DesktopLayout::read();
    match capture_screenshot(runtime)? {
        Some(source) => picker::select_region(&source, layout.as_ref()),
        None => Ok(None),
    }
}

fn capture_screenshot(runtime: &tokio::runtime::Runtime) -> AppResult<Option<PathBuf>> {
    match runtime.block_on(portal::request_screenshot(None)) {
        Err(SnaptureError::ScreenshotRefused(_)) => access::request_with_window(runtime),
        result => result,
    }
}

pub fn save_capture(region: &RgbaImage) -> AppResult<PathBuf> {
    let pictures = dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .ok_or_else(|| SnaptureError::Message("cannot locate the Pictures directory".into()))?;
    save_capture_in(region, &pictures.join("Screenshots"))
}

fn save_capture_in(region: &RgbaImage, directory: &Path) -> AppResult<PathBuf> {
    fs::create_dir_all(directory)?;
    let directory = directory.canonicalize()?;
    let mut pending = NamedTempFile::new_in(&directory)?;
    region.write_to(pending.as_file_mut(), ImageFormat::Png)?;

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    for suffix in 0u32.. {
        let name = if suffix == 0 {
            format!("Screenshot-{timestamp}.png")
        } else {
            format!("Screenshot-{timestamp}-{suffix}.png")
        };
        let path = directory.join(name);
        match pending.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(err) if err.error.kind() == ErrorKind::AlreadyExists => pending = err.file,
            Err(err) => return Err(err.error.into()),
        }
    }
    Err(SnaptureError::Message(
        "could not allocate a screenshot filename".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_selections_preserve_their_pixels() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("My Pictures/Screenshots");
        let mut paths = Vec::new();
        for color in [17, 89] {
            let region = RgbaImage::from_pixel(2, 2, image::Rgba([color, color, color, 255]));
            paths.push(save_capture_in(&region, &directory).unwrap());
        }
        assert_ne!(paths[0], paths[1]);
        for (path, color) in paths.iter().zip([17, 89]) {
            assert_eq!(
                image::open(path).unwrap().to_luma8().get_pixel(0, 0)[0],
                color
            );
        }
        assert_eq!(fs::read_dir(directory).unwrap().count(), 2);
    }
}
