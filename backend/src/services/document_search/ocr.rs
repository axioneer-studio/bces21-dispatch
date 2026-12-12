//! Lecture des images (tickets, captures, photos de papiers) et des PDF
//! scannés par Tesseract, appelé en ligne de commande. Fonctions bloquantes :
//! à appeler hors du runtime (`spawn_blocking`).

use std::io::{Cursor, Write};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use image::{DynamicImage, GrayImage, ImageDecoder, ImageReader, RgbImage};
use pdf_extract::Document as PdfDocument;

use super::MAX_INDEXED_CHARS;

const TIMEOUT: Duration = Duration::from_secs(60);
const MAX_PDF_IMAGES: usize = 30;
const MAX_SIDE: u32 = 4000;
const MIN_SIDE: u32 = 1200;
const WINDOWS_TESSERACT: &str = r"C:\Program Files\Tesseract-OCR\tesseract.exe";

struct Tesseract {
    command: String,
    languages: String,
}

/// Langues installées parmi le français et l'anglais.
fn list_languages(command: &str) -> Option<String> {
    let output =
        Command::new(command).arg("--list-langs").stdin(Stdio::null()).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    let installed: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.contains("List of"))
        .skip(1)
        .map(str::trim)
        .collect();
    let wanted: Vec<&str> = ["fra", "eng"]
        .into_iter()
        .filter(|language| installed.contains(language))
        .collect();
    (!wanted.is_empty()).then(|| wanted.join("+"))
}

fn tesseract() -> Option<&'static Tesseract> {
    static TESSERACT: OnceLock<Option<Tesseract>> = OnceLock::new();
    TESSERACT
        .get_or_init(|| {
            let candidates = ["tesseract", WINDOWS_TESSERACT];
            candidates.iter().find_map(|command| {
                if *command == WINDOWS_TESSERACT
                    && !std::path::Path::new(command).exists()
                {
                    return None;
                }
                list_languages(command).map(|languages| Tesseract {
                    command: (*command).to_owned(),
                    languages,
                })
            })
        })
        .as_ref()
}

/// Tesseract est installé avec le français ou l'anglais.
pub fn available() -> bool {
    tesseract().is_some()
}

/// Taille utile à Tesseract : niveaux de gris, petites captures agrandies,
/// photos énormes réduites.
fn prepare(image: DynamicImage) -> GrayImage {
    let image = image.grayscale();
    let longest = image.width().max(image.height());
    let image = if longest > MAX_SIDE {
        image.thumbnail(MAX_SIDE, MAX_SIDE)
    } else if longest > 0 && longest < MIN_SIDE {
        let factor = (f64::from(MIN_SIDE) / f64::from(longest)).min(3.0);
        let width = (f64::from(image.width()) * factor).round() as u32;
        let height = (f64::from(image.height()) * factor).round() as u32;
        image.resize_exact(width, height, image::imageops::FilterType::CatmullRom)
    } else {
        image
    };
    image.to_luma8()
}

fn recognize(image: DynamicImage) -> anyhow::Result<String> {
    let Some(tesseract) = tesseract() else {
        bail!("OCR indisponible")
    };
    let mut png = Vec::new();
    prepare(image).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
    let mut child = Command::new(&tesseract.command)
        .args(["stdin", "stdout", "-l", &tesseract.languages])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Tesseract introuvable")?;
    let mut stdin = child.stdin.take().context("entrée de Tesseract")?;
    let writer = std::thread::spawn(move || stdin.write_all(&png));
    let mut stdout = child.stdout.take().context("sortie de Tesseract")?;
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        std::io::Read::read_to_end(&mut stdout, &mut text).map(|_| text)
    });
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            bail!("OCR trop long");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = writer.join();
    let text = reader.join().map_err(|_| anyhow::anyhow!("lecture de Tesseract"))??;
    if !status.success() {
        bail!("Tesseract a échoué");
    }
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Texte d'une image (première image d'un GIF ou d'un TIFF), redressée selon
/// son orientation EXIF.
pub fn image_text(data: &[u8]) -> anyhow::Result<String> {
    let mut decoder =
        ImageReader::new(Cursor::new(data)).with_guessed_format()?.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    recognize(image)
}

/// Image d'un PDF : JPEG tel quel, ou pixels gris / RVB sur 8 bits (bruts ou
/// compressés en Flate). Les autres codages (JPEG 2000, CCITT…) sont ignorés.
fn pdf_image(
    document: &PdfDocument,
    image: &pdf_extract::xobject::PdfImage<'_>,
) -> Option<DynamicImage> {
    let filters = image.filters.clone().unwrap_or_default();
    if filters.iter().any(|filter| filter == "DCTDecode") {
        return image::load_from_memory(image.content).ok();
    }
    if filters.iter().any(|filter| filter != "FlateDecode")
        || image.bits_per_component != Some(8)
    {
        return None;
    }
    let pixels = document
        .get_object(image.id)
        .ok()?
        .as_stream()
        .ok()?
        .decompressed_content()
        .unwrap_or_else(|_| image.content.to_vec());
    let width = u32::try_from(image.width).ok()?;
    let height = u32::try_from(image.height).ok()?;
    match image.color_space.as_deref() {
        Some("DeviceGray") => {
            GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8)
        }
        Some("DeviceRGB") => {
            RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
        }
        _ => None,
    }
}

/// Texte des images d'un PDF scanné (30 images au plus).
pub fn pdf_images_text(document: &PdfDocument) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut seen = 0;
    let mut length = 0;
    for page in document.get_pages().into_values() {
        let Ok(images) = document.get_page_images(page) else {
            continue;
        };
        for image in &images {
            seen += 1;
            if seen > MAX_PDF_IMAGES {
                return parts.join(" ");
            }
            let Some(picture) = pdf_image(document, image) else {
                continue;
            };
            let Ok(text) = recognize(picture) else {
                continue;
            };
            length += text.chars().count();
            parts.push(text);
            if length > MAX_INDEXED_CHARS {
                return parts.join(" ");
            }
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_are_resized_for_tesseract() {
        let small = DynamicImage::new_rgb8(400, 200);
        let prepared = prepare(small);
        assert_eq!((prepared.width(), prepared.height()), (1200, 600));
        let tiny = DynamicImage::new_rgb8(100, 50);
        assert_eq!(prepare(tiny).width(), 300, "agrandi au plus 3 fois");
        let huge = DynamicImage::new_rgb8(8000, 2000);
        let prepared = prepare(huge);
        assert_eq!((prepared.width(), prepared.height()), (4000, 1000));
    }
}
