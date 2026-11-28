use std::path::PathBuf;

use ashpd::desktop::{ResponseError, screenshot::Screenshot};
use url::Url;

use crate::error::{AppResult, SnaptureError};

pub async fn capture_screenshot() -> AppResult<Option<PathBuf>> {
    let request = Screenshot::request().modal(true).interactive(true);
    match request.send().await.and_then(|request| request.response()) {
        Ok(screenshot) => file_path_from_uri(screenshot.uri().as_str()).map(Some),
        Err(
            ashpd::Error::Response(ResponseError::Cancelled)
            | ashpd::Error::Portal(ashpd::PortalError::Cancelled(_)),
        ) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn file_path_from_uri(uri: &str) -> AppResult<PathBuf> {
    let url = Url::parse(uri)?;
    url.to_file_path()
        .map_err(|_| SnaptureError::InvalidUri(uri.to_owned()))
}
