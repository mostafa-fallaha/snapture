use anyhow::{Context, Result};
use image::{DynamicImage, RgbImage, RgbaImage};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;

use crate::error::{AppResult, SnaptureError};

const DETECTION_MODEL_FILE: &str = "text-detection.rten";
const RECOGNITION_MODEL_FILE: &str = "text-recognition.rten";
const DARK_IMAGE_LUMINANCE_THRESHOLD: f32 = 110.0;

pub fn extract_text(image: RgbaImage) -> AppResult<String> {
    extract_text_inner(image).map_err(SnaptureError::from)
}

fn extract_text_inner(image: RgbaImage) -> Result<String> {
    let engine = load_engine()?;
    let image = preprocess_image(DynamicImage::ImageRgba8(image).into_rgb8());
    let input = engine
        .prepare_input(ImageSource::from_bytes(image.as_raw(), image.dimensions())?)
        .context("failed to prepare OCR input")?;
    let word_rects = engine
        .detect_words(&input)
        .context("text detection failed")?;
    let line_rects = engine.find_text_lines(&input, &word_rects);
    let lines = engine
        .recognize_text(&input, &line_rects)
        .context("text recognition failed")?;

    Ok(lines
        .into_iter()
        .flatten()
        .map(|line| line.to_string())
        .map(|line| line.trim().to_owned())
        .filter(|line| line.len() > 1)
        .collect::<Vec<_>>()
        .join("\n"))
}

fn load_engine() -> Result<OcrEngine> {
    let (detection_model, recognition_model) = load_models()?;

    OcrEngine::new(OcrEngineParams {
        detection_model: Some(detection_model),
        recognition_model: Some(recognition_model),
        ..Default::default()
    })
    .context("failed to initialize OCR engine")
}

#[cfg(feature = "portable-release")]
fn load_models() -> Result<(Model, Model)> {
    let detection = include_bytes!("../../models/text-detection.rten");
    let recognition = include_bytes!("../../models/text-recognition.rten");
    Ok((
        Model::load_static_slice(detection).context(DETECTION_MODEL_FILE)?,
        Model::load_static_slice(recognition).context(RECOGNITION_MODEL_FILE)?,
    ))
}

#[cfg(not(feature = "portable-release"))]
fn load_models() -> Result<(Model, Model)> {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    let load = |file_name| {
        let path = directory.join(file_name);
        Model::load_file(&path).with_context(|| {
            format!(
                "could not load {}. See models/README.md for setup instructions",
                path.display()
            )
        })
    };
    Ok((load(DETECTION_MODEL_FILE)?, load(RECOGNITION_MODEL_FILE)?))
}

fn average_luminance(image: &RgbImage) -> f32 {
    let pixel_count = (u64::from(image.width()) * u64::from(image.height())).max(1) as f32;
    let total = image
        .pixels()
        .map(|pixel| {
            let [red, green, blue] = pixel.0;
            0.2126 * f32::from(red) + 0.7152 * f32::from(green) + 0.0722 * f32::from(blue)
        })
        .sum::<f32>();

    total / pixel_count
}

fn preprocess_image(mut image: RgbImage) -> RgbImage {
    if average_luminance(&image) < DARK_IMAGE_LUMINANCE_THRESHOLD {
        for pixel in image.pixels_mut() {
            let [red, green, blue] = pixel.0;
            pixel.0 = [255 - red, 255 - green, 255 - blue];
        }
    }

    image
}

#[cfg(all(test, feature = "portable-release"))]
mod tests {
    use super::*;
    use ab_glyph::FontRef;
    use image::Rgba;
    use imageproc::drawing::draw_text_mut;

    #[test]
    fn embedded_models_recognize_text() {
        let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).unwrap();
        let mut image = RgbaImage::from_pixel(420, 96, Rgba([255; 4]));
        draw_text_mut(
            &mut image,
            Rgba([0, 0, 0, 255]),
            24,
            24,
            52.0,
            &font,
            "SNAPTURE",
        );

        assert_eq!(extract_text(image).unwrap(), "SNAPTURE");
    }
}
