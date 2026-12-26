//! Zdjęcie z pliku jako tło kartki: całe, wyśrodkowane, na białym.

use std::io;
use std::path::Path;

use crate::bitmap::Bitmap;
use crate::drawing::{HEIGHT, WIDTH};

/// Położenie i rozmiar zdjęcia na kartce, w pikselach.
struct Place {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

/// Czyta JPEG i PNG, a na macOS także HEIC. Plik nie jest zmieniany.
pub fn load_photo(path: &Path) -> io::Result<Bitmap> {
    decode_photo(&std::fs::read(path)?)
}

/// To samo dla zawartości pliku, np. ze schowka.
pub fn decode_photo(bytes: &[u8]) -> io::Result<Bitmap> {
    #[cfg(target_os = "macos")]
    return system::decode(bytes);
    #[cfg(not(target_os = "macos"))]
    return portable::decode(bytes);
}

/// Największy prostokąt o proporcjach zdjęcia, który mieści się na kartce.
fn fit(width: usize, height: usize) -> Place {
    let scale = (WIDTH as f64 / width as f64).min(HEIGHT as f64 / height as f64);
    let scaled =
        |size: usize, limit: usize| ((size as f64 * scale).round() as usize).clamp(1, limit);
    let (width, height) = (scaled(width, WIDTH), scaled(height, HEIGHT));
    Place {
        x: (WIDTH - width) / 2,
        y: (HEIGHT - height) / 2,
        width,
        height,
    }
}

/// `ImageIO`: czyta HEIC i przelicza szeroką paletę zdjęć z iPhone'a na sRGB.
#[cfg(target_os = "macos")]
mod system {
    use std::io;

    use objc2_core_foundation::{
        CFBoolean, CFData, CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect, CGSize,
    };
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
        CGInterpolationQuality, kCGColorSpaceSRGB,
    };
    use objc2_image_io::{
        CGImageSource, CGImageSourceStatus, kCGImageSourceCreateThumbnailFromImageAlways,
        kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
    };

    use super::{Bitmap, HEIGHT, WIDTH, fit};

    pub fn decode(bytes: &[u8]) -> io::Result<Bitmap> {
        let unreadable = || io::Error::other("system nie umie odczytać tego obrazu");
        let data = CFData::from_bytes(bytes);
        // SAFETY: brak opcji, a statyczne nazwy pochodzą z systemu.
        let (source, keys, srgb) = unsafe {
            (
                CGImageSource::with_data(&data, None).ok_or_else(unreadable)?,
                [
                    kCGImageSourceCreateThumbnailFromImageAlways,
                    kCGImageSourceCreateThumbnailWithTransform,
                    kCGImageSourceThumbnailMaxPixelSize,
                ],
                kCGColorSpaceSRGB,
            )
        };
        // Zmniejszony obraz od razu ma orientację z EXIF.
        let yes: &CFType = CFBoolean::new(true);
        let longest = CFNumber::new_i32(WIDTH.max(HEIGHT) as i32);
        let options =
            CFDictionary::<CFString, CFType>::from_slices(&keys, &[yes, yes, longest.as_ref()]);
        // SAFETY: klucze i typy wartości są takie, jak opisuje ImageIO.
        let image = unsafe {
            let index = source.primary_image_index();
            // Ucięty plik dałby zdjęcie z szarym pasem.
            if source.status_at_index(index) != CGImageSourceStatus::StatusComplete {
                return Err(unreadable());
            }
            source
                .thumbnail_at_index(index, Some(options.as_opaque()))
                .ok_or_else(unreadable)?
        };

        let place = fit(CGImage::width(Some(&image)), CGImage::height(Some(&image)));
        let mut pixels = vec![[255u8; 4]; WIDTH * HEIGHT];
        let color_space = CGColorSpace::with_name(Some(srgb)).ok_or_else(unreadable)?;
        // SAFETY: bufor ma WIDTH x HEIGHT pikseli po 4 bajty i żyje dłużej niż kontekst.
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                WIDTH,
                HEIGHT,
                8,
                WIDTH * 4,
                Some(&color_space),
                CGImageAlphaInfo::NoneSkipLast.0,
            )
        }
        .ok_or_else(unreadable)?;
        CGContext::set_interpolation_quality(Some(&context), CGInterpolationQuality::High);
        // Początek układu jest w lewym dolnym rogu.
        let bottom = HEIGHT - place.y - place.height;
        let rect = CGRect::new(
            CGPoint::new(place.x as f64, bottom as f64),
            CGSize::new(place.width as f64, place.height as f64),
        );
        CGContext::draw_image(Some(&context), rect, Some(&image));
        drop(context);

        // Czwarty bajt nie ma znaczenia dla systemu, a u nas to krycie.
        for pixel in &mut pixels {
            pixel[3] = 255;
        }
        Ok(Bitmap::from_pixels(WIDTH, HEIGHT, pixels).expect("bufor ma rozmiar kartki"))
    }
}

/// Crate `image`: bez HEIC i bez przeliczania palety. Na macOS tylko w testach.
#[cfg(any(test, not(target_os = "macos")))]
mod portable {
    use std::io::{self, Cursor};

    use image::imageops::{self, FilterType};
    use image::{DynamicImage, ImageDecoder, ImageReader, Rgba, RgbaImage};

    use super::{Bitmap, HEIGHT, WIDTH, fit};

    pub fn decode(bytes: &[u8]) -> io::Result<Bitmap> {
        let mut decoder = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()?
            .into_decoder()
            .map_err(io::Error::other)?;
        let orientation = decoder.orientation().map_err(io::Error::other)?;
        let mut image = DynamicImage::from_decoder(decoder).map_err(io::Error::other)?;
        image.apply_orientation(orientation);

        let image = image.into_rgba8();
        let place = fit(image.width() as usize, image.height() as usize);
        let mut white =
            RgbaImage::from_pixel(image.width(), image.height(), Rgba([255, 255, 255, 255]));
        imageops::overlay(&mut white, &image, 0, 0);
        let scaled = imageops::resize(
            &white,
            place.width as u32,
            place.height as u32,
            FilterType::CatmullRom,
        );
        let mut page =
            RgbaImage::from_pixel(WIDTH as u32, HEIGHT as u32, Rgba([255, 255, 255, 255]));
        imageops::replace(&mut page, &scaled, place.x as i64, place.y as i64);
        let pixels = page.pixels().map(|p| p.0).collect();
        Ok(Bitmap::from_pixels(WIDTH, HEIGHT, pixels).expect("kartka ma swój rozmiar"))
    }
}

#[cfg(test)]
mod tests {
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};

    use super::*;

    type Decoder = fn(&[u8]) -> io::Result<Bitmap>;

    const RED: [u8; 3] = [230, 30, 30];
    const GREEN: [u8; 3] = [30, 180, 30];
    const BLUE: [u8; 3] = [30, 30, 220];
    const YELLOW: [u8; 3] = [240, 220, 30];
    const WHITE: [u8; 3] = [255; 3];

    #[cfg(target_os = "macos")]
    const DECODERS: &[(&str, Decoder)] = &[("system", system::decode), ("image", portable::decode)];
    #[cfg(not(target_os = "macos"))]
    const DECODERS: &[(&str, Decoder)] = &[("image", portable::decode)];

    /// Cztery ćwiartki: czerwona i zielona u góry, niebieska i żółta na dole.
    fn quarters(width: usize, height: usize) -> Vec<u8> {
        (0..width * height)
            .flat_map(|i| match (i % width < width / 2, i / width < height / 2) {
                (true, true) => RED,
                (false, true) => GREEN,
                (true, false) => BLUE,
                (false, false) => YELLOW,
            })
            .collect()
    }

    fn jpeg(width: usize, height: usize, orientation: u8) -> Vec<u8> {
        // Najkrótszy EXIF z jednym polem: orientacją (0x0112).
        let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 95);
        encoder.set_exif_metadata(exif).unwrap();
        let (w, h) = (width as u32, height as u32);
        encoder
            .write_image(&quarters(width, height), w, h, ExtendedColorType::Rgb8)
            .unwrap();
        bytes
    }

    fn near(page: &Bitmap, x: usize, y: usize, expected: [u8; 3]) -> bool {
        let pixel = page.pixel(x, y);
        pixel[3] == 255 && (0..3).all(|i| pixel[i].abs_diff(expected[i]) <= 12)
    }

    /// Kolory ćwiartek na kartce: lewa górna, prawa górna, lewa dolna, prawa dolna.
    fn check(name: &str, page: &Bitmap, place: &Place, expected: [[u8; 3]; 4]) {
        for (i, color) in expected.into_iter().enumerate() {
            let x = place.x + place.width * (1 + 2 * (i % 2)) / 4;
            let y = place.y + place.height * (1 + 2 * (i / 2)) / 4;
            assert!(
                near(page, x, y, color),
                "{name}: {i} {:?}",
                page.pixel(x, y)
            );
        }
        for (x, y) in [(0, 0), (WIDTH - 1, HEIGHT - 1)] {
            assert!(near(page, x, y, WHITE), "{name}: {:?}", page.pixel(x, y));
        }
    }

    #[test]
    fn zdjecie_miesci_sie_cale_i_na_srodku() {
        let place = |w, h| {
            let p = fit(w, h);
            (p.x, p.y, p.width, p.height)
        };
        assert_eq!(place(4032, 3024), (213, 0, 2133, 1600));
        assert_eq!(place(3024, 4032), (680, 0, 1200, 1600));
        assert_eq!(place(1600, 1000), (0, 0, 2560, 1600));
        assert_eq!(place(100, 10), (0, 672, 2560, 256));
        assert_eq!(place(1, 100_000), (1279, 0, 1, 1600));
    }

    #[test]
    fn kazda_orientacja_exif_daje_nieobrocone_zdjecie() {
        let (r, g, b, y) = (RED, GREEN, BLUE, YELLOW);
        let expected = [
            [r, g, b, y],
            [g, r, y, b],
            [y, b, g, r],
            [b, y, r, g],
            [r, b, g, y],
            [b, r, y, g],
            [y, g, b, r],
            [g, y, r, b],
        ];
        for (name, decode) in DECODERS {
            for (i, colors) in expected.into_iter().enumerate() {
                let orientation = i as u8 + 1;
                let page = decode(&jpeg(400, 300, orientation)).unwrap();
                let place = if orientation < 5 {
                    fit(400, 300)
                } else {
                    fit(300, 400)
                };
                check(&format!("{name} {orientation}"), &page, &place, colors);
            }
        }
    }

    #[test]
    fn duze_zdjecie_jest_zmniejszane() {
        for (name, decode) in DECODERS {
            let page = decode(&jpeg(4032, 3024, 6)).unwrap();
            check(name, &page, &fit(3024, 4032), [BLUE, RED, YELLOW, GREEN]);
        }
    }

    #[test]
    fn przezroczyste_miejsca_png_sa_biale() {
        let pixels: Vec<u8> = (0..160 * 100)
            .flat_map(|i| {
                if i % 160 < 80 {
                    [0, 0, 0, 0]
                } else {
                    [30, 30, 220, 255]
                }
            })
            .collect();
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes)
            .write_image(&pixels, 160, 100, ExtendedColorType::Rgba8)
            .unwrap();
        for (name, decode) in DECODERS {
            let page = decode(&bytes).unwrap();
            assert!(near(&page, 600, 800, WHITE), "{name}");
            assert!(near(&page, 1900, 800, BLUE), "{name}");
        }
    }

    #[test]
    fn nieczytelny_plik_daje_blad() {
        let whole = jpeg(400, 300, 1);
        for (name, decode) in DECODERS {
            assert!(decode(b"").is_err(), "{name}");
            assert!(decode(b"to nie jest obraz").is_err(), "{name}");
            assert!(decode(&whole[..200]).is_err(), "{name}");
        }
        assert!(load_photo(Path::new("nie/ma/takiego.jpg")).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn heic_z_orientacja_wczytuje_sie_nieobrocony() {
        let folder = tempfile::tempdir().unwrap();
        let (source, heic) = (folder.path().join("a.jpg"), folder.path().join("a.HEIC"));
        std::fs::write(&source, jpeg(400, 300, 6)).unwrap();
        let made = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "heic"])
            .arg(&source)
            .arg("--out")
            .arg(&heic)
            .output()
            .unwrap();
        assert!(made.status.success());
        assert_eq!(&std::fs::read(&heic).unwrap()[4..12], b"ftypheic");
        let page = load_photo(&heic).unwrap();
        check("heic", &page, &fit(300, 400), [BLUE, RED, YELLOW, GREEN]);
    }
}
