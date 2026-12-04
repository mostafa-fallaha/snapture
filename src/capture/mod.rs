mod access;
mod displays;
mod picker;
mod portal;

use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use image::{ImageFormat, RgbaImage};
use tempfile::NamedTempFile;

use crate::error::{AppResult, SnaptureError};

pub fn capture_region(runtime: &tokio::runtime::Runtime) -> AppResult<Option<RgbaImage>> {
    let layout = displays::DesktopLayout::read();
    let Some(source) = capture_screenshot(runtime)? else {
        return Ok(None);
    };
    let relocated = match move_portal_screenshot(&source) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("snapture: could not move the desktop screenshot: {error}");
            None
        }
    };
    picker::select_region(relocated.as_deref().unwrap_or(&source), layout.as_ref())
}

fn capture_screenshot(runtime: &tokio::runtime::Runtime) -> AppResult<Option<PathBuf>> {
    match runtime.block_on(portal::request_screenshot(None)) {
        Err(SnaptureError::ScreenshotRefused(_)) => access::request_with_window(runtime),
        result => result,
    }
}

fn pictures_dir() -> AppResult<PathBuf> {
    dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .ok_or_else(|| SnaptureError::Message("cannot locate the Pictures directory".into()))
}

fn move_portal_screenshot(source: &Path) -> AppResult<Option<PathBuf>> {
    let pictures = pictures_dir()?;
    // Only relocate screenshots that the portal saved directly in Pictures.
    if source.parent() != Some(pictures.as_path()) {
        return Ok(None);
    }

    let directory = pictures.join("Screenshots");
    fs::create_dir_all(&directory)?;
    let mut suffix = OsString::new();
    if let Some(extension) = source.extension() {
        suffix.push(".");
        suffix.push(extension);
    }
    let mut destination = tempfile::Builder::new()
        .prefix("Screenshot-")
        .suffix(&suffix)
        .tempfile_in(&directory)?;
    io::copy(&mut File::open(source)?, destination.as_file_mut())?;
    let (_, path) = destination.keep().map_err(|error| error.error)?;
    if let Err(error) = fs::remove_file(source) {
        eprintln!("snapture: could not remove the original desktop screenshot: {error}");
    }
    Ok(Some(path))
}

pub fn save_capture(region: &RgbaImage) -> AppResult<PathBuf> {
    let directory = pictures_dir()?.join("Screenshots").join("Snapture");
    save_capture_in(region, &directory)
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
