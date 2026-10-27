//! What Lumi can be shown: a capture of the screen Sounding is on (taken with Sounding's window
//! hidden, so the capture shows what is behind it), or an image file the person drops. Either
//! becomes one [`Image`] that rides with the next question only; nothing here writes it anywhere.

use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use image::{DynamicImage, ImageFormat};

use crate::lumi::{Image, MAX_IMAGE_BYTES};

/// JPEG quality of a screen capture: text stays legible, a 1920×1080 screen is a few hundred KiB.
const QUALITY: u8 = 82;
/// How long the window takes to disappear before the screen is read.
const HIDE_WAIT: Duration = Duration::from_millis(350);

/// Captures the monitor under the centre of `window`, with the window hidden while it is read.
///
/// # Errors
///
/// The monitor could not be found or read, or the image could not be encoded.
pub(crate) fn screen(window: &tauri::WebviewWindow) -> Result<Image, String> {
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let (cx, cy) = (
        pos.x + i32::try_from(size.width / 2).unwrap_or(0),
        pos.y + i32::try_from(size.height / 2).unwrap_or(0),
    );
    let monitor = xcap::Monitor::from_point(cx, cy)
        .or_else(|_| {
            xcap::Monitor::all().and_then(|all| {
                all.into_iter()
                    .next()
                    .ok_or_else(|| xcap::XCapError::new("no monitor"))
            })
        })
        .map_err(|e| format!("No se encontró la pantalla: {e}"))?;
    // Hiding and showing a maximized frameless window can bring it back minimized on Windows, so
    // its state is put back explicitly.
    let maximized = window.is_maximized().unwrap_or(false);
    window.hide().map_err(|e| e.to_string())?;
    std::thread::sleep(HIDE_WAIT);
    let shot = monitor.capture_image();
    let _ = window.show();
    let _ = window.unminimize();
    if maximized {
        let _ = window.maximize();
    }
    let _ = window.set_focus();
    let shot = shot.map_err(|e| format!("No se pudo capturar la pantalla: {e}"))?;
    let rgb = DynamicImage::ImageRgba8(shot).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY)
        .encode_image(&rgb)
        .map_err(|e| format!("No se pudo preparar la captura: {e}"))?;
    if out.len() > MAX_IMAGE_BYTES {
        return Err("La captura es demasiado grande para enviarla.".to_owned());
    }
    Ok(Image {
        mime_type: "image/jpeg".to_owned(),
        data: base64::engine::general_purpose::STANDARD.encode(out),
    })
}

/// Reads an image file the person dropped on Lumi: PNG or JPEG by its bytes, within the cap.
///
/// # Errors
///
/// The file cannot be read, is too large, or is not a PNG or a JPEG.
pub(crate) fn file(path: &Path) -> Result<Image, String> {
    let meta = std::fs::metadata(path).map_err(|_| "No se pudo leer el archivo.".to_owned())?;
    if usize::try_from(meta.len()).unwrap_or(usize::MAX) > MAX_IMAGE_BYTES {
        return Err(format!(
            "La imagen pesa más de {} MiB.",
            MAX_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    let bytes = std::fs::read(path).map_err(|_| "No se pudo leer el archivo.".to_owned())?;
    let mime = match image::guess_format(&bytes) {
        Ok(ImageFormat::Png) => "image/png",
        Ok(ImageFormat::Jpeg) => "image/jpeg",
        _ => return Err("Lumi solo acepta imágenes PNG o JPEG.".to_owned()),
    };
    // Decoding proves it is a whole image, not just its first bytes.
    image::load_from_memory(&bytes).map_err(|_| "La imagen está dañada.".to_owned())?;
    Ok(Image {
        mime_type: mime.to_owned(),
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_file_must_be_png_or_jpeg() {
        let dir = std::env::temp_dir().join(format!("sounding-capture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let text = dir.join("note.png");
        std::fs::write(&text, b"not an image").expect("write");
        assert!(file(&text).is_err());

        let png = dir.join("one.png");
        image::RgbImage::new(2, 2)
            .save_with_format(&png, ImageFormat::Png)
            .expect("png");
        let img = file(&png).expect("a png is read");
        assert_eq!(img.mime_type, "image/png");
        assert!(crate::lumi::check_image(&img).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
