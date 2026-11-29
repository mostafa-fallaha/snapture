use std::{collections::HashMap, path::PathBuf};

use ashpd::desktop::{ResponseError, screenshot::Screenshot};
use url::Url;

use crate::error::{AppResult, SnaptureError};

pub(super) async fn request_screenshot(
    parent: Option<ashpd::WindowIdentifier>,
) -> AppResult<Option<PathBuf>> {
    let connection = zbus::Connection::session()
        .await
        .map_err(ashpd::Error::from)?;
    // Register the desktop entry on the same connection that requests capture.
    // Older portals and sandboxed apps use the portal's automatic identification.
    let registration_error = if ashpd::is_sandboxed() {
        None
    } else {
        let options = HashMap::<&str, zbus::zvariant::Value>::new();
        connection
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.host.portal.Registry"),
                "Register",
                &("snapture", options),
            )
            .await
            .err()
    };
    let request = Screenshot::request()
        .identifier(parent)
        .connection(Some(connection))
        .modal(true)
        .interactive(false);
    match request.send().await.and_then(|request| request.response()) {
        Ok(screenshot) => file_path_from_uri(screenshot.uri().as_str()).map(Some),
        Err(
            ashpd::Error::Response(ResponseError::Cancelled)
            | ashpd::Error::Portal(ashpd::PortalError::Cancelled(_)),
        ) => Ok(None),
        Err(ashpd::Error::Response(ResponseError::Other)) => {
            Err(SnaptureError::ScreenshotRefused(registration_error))
        }
        Err(error) => Err(error.into()),
    }
}

fn file_path_from_uri(uri: &str) -> AppResult<PathBuf> {
    let url = Url::parse(uri)?;
    url.to_file_path()
        .map_err(|_| SnaptureError::InvalidUri(uri.to_owned()))
}
