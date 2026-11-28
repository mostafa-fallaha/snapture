mod portal;

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use image::{ImageFormat, ImageReader};
use tempfile::NamedTempFile;

use crate::error::{AppResult, SnaptureError};

pub use portal::capture_screenshot;

pub fn save_capture(source: &Path) -> AppResult<PathBuf> {
    let pictures = dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .ok_or_else(|| SnaptureError::Message("cannot locate the Pictures directory".into()))?;
    save_capture_in(source, &pictures.join("Screenshots"))
}

fn save_capture_in(source: &Path, directory: &Path) -> AppResult<PathBuf> {
    fs::create_dir_all(directory)?;
    let directory = directory.canonicalize()?;
    let source = source.canonicalize()?;
    let reader = ImageReader::open(&source)?.with_guessed_format()?;
    let is_png = reader.format() == Some(ImageFormat::Png);
    if is_png
        && source.parent() == Some(directory.as_path())
        && source
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Ok(source);
    }

    let mut pending = NamedTempFile::new_in(&directory)?;
    if is_png {
        std::io::copy(&mut reader.into_inner(), pending.as_file_mut())?;
    } else {
        reader
            .decode()?
            .write_to(pending.as_file_mut(), ImageFormat::Png)?;
    }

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
    fn captures_survive_portal_file_reuse_and_saved_pngs_are_reused() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("portal.png");
        let directory = temp.path().join("My Pictures/Screenshots");
        let mut paths = Vec::new();
        for color in [17, 89] {
            image::GrayImage::from_pixel(2, 2, image::Luma([color]))
                .save(&source)
                .unwrap();
            paths.push(save_capture_in(&source, &directory).unwrap());
        }
        assert_ne!(paths[0], paths[1]);
        for (path, color) in paths.iter().zip([17, 89]) {
            assert_eq!(
                image::open(path).unwrap().to_luma8().get_pixel(0, 0)[0],
                color
            );
            assert_eq!(save_capture_in(path, &directory).unwrap(), *path);
        }
        assert_eq!(fs::read_dir(directory).unwrap().count(), 2);
    }
}
