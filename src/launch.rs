use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    path::{Path, PathBuf},
};

use image::RgbaImage;
use url::Url;

use crate::{
    capture::{capture_screenshot, save_capture, select_region},
    error::{AppResult, SnaptureError},
    services::capture_session,
};

pub struct LaunchImage {
    pub image: RgbaImage,
    pub source_uri: Option<String>,
    pub initial_save_path: PathBuf,
}

#[derive(Debug, Eq, PartialEq)]
enum LaunchRequest {
    Capture,
    CaptureService,
    ShowLicenses,
    OpenFile(PathBuf),
}

pub enum LaunchAction {
    Exit,
    OpenEditor(LaunchImage),
}

pub fn launch_before_ui() -> AppResult<LaunchAction> {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let request = resolve_launch_request(args)?;

    match request {
        LaunchRequest::Capture | LaunchRequest::CaptureService => {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?;
            if request == LaunchRequest::CaptureService {
                runtime.block_on(capture_session::serve())?;
            } else if let Some(source) = capture_screenshot(&runtime)?
                && let Some(region) = select_region(&source)?
            {
                runtime.block_on(save_and_notify(&region))?;
            }
            Ok(LaunchAction::Exit)
        }
        LaunchRequest::OpenFile(path) => open_png(path).map(LaunchAction::OpenEditor),
        LaunchRequest::ShowLicenses => {
            let mut output = io::stdout().lock();
            output.write_all(include_bytes!("../LICENSE"))?;
            #[cfg(feature = "portable-release")]
            {
                output.write_all(b"\n")?;
                output.write_all(include_bytes!("../models/NOTICE"))?;
                output.write_all(include_bytes!(env!("SNAPTURE_RELEASE_NOTICES")))?;
            }
            Ok(LaunchAction::Exit)
        }
    }
}

fn resolve_launch_request(args: Vec<OsString>) -> AppResult<LaunchRequest> {
    match args.len() {
        0 => Ok(LaunchRequest::Capture),
        1 if args[0] == capture_session::SERVICE_ARG => Ok(LaunchRequest::CaptureService),
        1 if args[0] == "--licenses" => Ok(LaunchRequest::ShowLicenses),
        1 => Ok(LaunchRequest::OpenFile(PathBuf::from(&args[0]))),
        count => Err(SnaptureError::Message(format!(
            "expected exactly zero or one PNG file path, got {count}"
        ))),
    }
}

async fn save_and_notify(region: &RgbaImage) -> AppResult<()> {
    match save_capture(region) {
        Ok(path) => capture_session::publish(&file_uri_from_path(&path)?, true).await?,
        Err(error) => {
            // The selected region can still be copied if the Pictures directory is unwritable.
            let temp = tempfile::Builder::new().suffix(".png").tempfile()?;
            region.save_with_format(temp.path(), image::ImageFormat::Png)?;
            capture_session::publish(&file_uri_from_path(temp.path())?, false).await?;
            return Err(error);
        }
    }
    Ok(())
}

fn open_png(path: PathBuf) -> AppResult<LaunchImage> {
    let path = normalize_png_path(path)?;
    let image = image::open(&path)
        .map_err(|error| {
            SnaptureError::Message(format!("failed to open PNG {}: {error}", path.display()))
        })?
        .to_rgba8();
    let source_uri = Some(file_uri_from_path(&path)?);

    Ok(LaunchImage {
        image,
        source_uri,
        initial_save_path: path,
    })
}

fn normalize_png_path(path: PathBuf) -> AppResult<PathBuf> {
    if !has_png_extension(&path) {
        return Err(SnaptureError::Message(format!(
            "expected a PNG file path, got {}",
            path.display()
        )));
    }

    let path = absolutize_path(path)?;
    if !path.is_file() {
        return Err(SnaptureError::Message(format!(
            "PNG file not found: {}",
            path.display()
        )));
    }

    Ok(path)
}

fn has_png_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("png"))
        .unwrap_or(false)
}

fn absolutize_path(path: PathBuf) -> AppResult<PathBuf> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(env::current_dir()?.join(path))
    }
}

fn file_uri_from_path(path: &Path) -> AppResult<String> {
    Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|_| SnaptureError::InvalidUri(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn resolves_capture_to_clipboard_when_no_path_is_passed() {
        let request = resolve_launch_request(Vec::<OsString>::new()).unwrap();
        assert_eq!(request, LaunchRequest::Capture);
    }

    #[test]
    fn resolves_single_path_when_one_argument_is_passed() {
        let request = resolve_launch_request(vec![OsString::from("sample.png")]).unwrap();
        assert_eq!(
            request,
            LaunchRequest::OpenFile(PathBuf::from("sample.png"))
        );
    }

    #[test]
    fn rejects_multiple_paths() {
        let error = resolve_launch_request(vec![
            OsString::from("first.png"),
            OsString::from("second.png"),
        ])
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            "expected exactly zero or one PNG file path, got 2"
        );
    }

    #[test]
    fn rejects_non_png_paths() {
        let error = normalize_png_path(PathBuf::from("sample.jpg")).unwrap_err();
        assert_eq!(
            error.to_string(),
            "expected a PNG file path, got sample.jpg"
        );
    }

    #[test]
    fn accepts_existing_png_paths() {
        let temp_path = unique_temp_path("snapture-launch-test", "png");
        fs::write(&temp_path, []).unwrap();

        let normalized = normalize_png_path(temp_path.clone()).unwrap();
        assert_eq!(normalized, temp_path);

        fs::remove_file(temp_path).unwrap();
    }

    fn unique_temp_path(prefix: &str, extension: &str) -> PathBuf {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir().join(format!("{prefix}-{timestamp}.{extension}"))
    }
}
