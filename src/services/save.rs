use std::path::{Path, PathBuf};

use ashpd::desktop::{
    ResponseError,
    file_chooser::{FileFilter, SelectedFiles},
};

use crate::{
    editor::document::Document,
    error::{AppResult, SnaptureError},
};

#[derive(Clone, Copy)]
pub enum SaveDialog {
    File,
    Folder,
}

impl SaveDialog {
    pub fn choose(self, default_path: &Path) -> AppResult<Option<PathBuf>> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(self.request(default_path))
    }

    async fn request(self, default_path: &Path) -> AppResult<Option<PathBuf>> {
        let folder = default_path.parent();
        let connection = zbus::Connection::session()
            .await
            .map_err(ashpd::Error::from)?;
        let result = match self {
            Self::Folder => {
                SelectedFiles::open_file()
                    .connection(Some(connection))
                    .title("Choose save folder")
                    .directory(true)
                    .current_folder::<&Path>(folder)?
                    .send()
                    .await
            }
            Self::File => {
                SelectedFiles::save_file()
                    .connection(Some(connection))
                    .title("Save PNG")
                    .current_folder::<&Path>(folder)?
                    .current_name(default_path.file_name().and_then(|name| name.to_str()))
                    .filter(FileFilter::new("PNG image").mimetype("image/png"))
                    .send()
                    .await
            }
        };
        let files = match result.and_then(|request| request.response()) {
            Ok(files) => files,
            Err(
                ashpd::Error::Response(ResponseError::Cancelled)
                | ashpd::Error::Portal(ashpd::PortalError::Cancelled(_)),
            ) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let uri = files
            .uris()
            .first()
            .ok_or_else(|| SnaptureError::Message("No location selected".into()))?;
        let path = url::Url::parse(uri.as_str())?
            .to_file_path()
            .map_err(|_| SnaptureError::InvalidUri(uri.to_string()))?;
        Ok(Some(match self {
            Self::Folder => path,
            Self::File => ensure_png_extension(path),
        }))
    }
}

pub fn save_document_png(document: &Document, path: impl AsRef<Path>) -> AppResult<PathBuf> {
    let path = path.as_ref().to_path_buf();
    document.save_png(&path)?;
    Ok(path)
}

fn ensure_png_extension(mut path: PathBuf) -> PathBuf {
    let needs_png_extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| !extension.eq_ignore_ascii_case("png"))
        .unwrap_or(true);

    if needs_png_extension {
        path.set_extension("png");
    }

    path
}
