//! Prace na dysku. Układ plików opisuje docs/SPEC.md.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, FixedOffset, Local};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageFormat};
use serde::{Deserialize, Serialize};

use crate::bitmap::Bitmap;
use crate::drawing::{Drawing, HEIGHT, WIDTH};

const VERSION: u32 = 1;
const THUMBNAIL_SHRINK: usize = 4;

/// Nazwa pracy, np. `2026-12-26_153012`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorkId(String);

#[derive(Clone, Debug)]
pub struct Work {
    pub id: WorkId,
    pub modified: DateTime<Local>,
}

/// Przenosi pliki do kosza.
pub type Trash = fn(&[PathBuf]) -> io::Result<()>;

#[derive(Serialize, Deserialize)]
struct Info {
    #[serde(rename = "wersja")]
    version: u32,
    #[serde(rename = "utworzono")]
    created: DateTime<FixedOffset>,
    #[serde(rename = "zmieniono")]
    modified: DateTime<FixedOffset>,
}

#[derive(Clone, Debug)]
pub struct Store {
    folder: PathBuf,
    trash: Trash,
}

impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self::with_trash(folder, system_trash)
    }

    /// Dla testów, żeby nie zaśmiecały prawdziwego kosza.
    pub fn with_trash(folder: impl Into<PathBuf>, trash: Trash) -> Self {
        Self {
            folder: folder.into(),
            trash,
        }
    }

    /// Rezerwuje nazwę dla nowej pracy.
    pub fn create(&self) -> io::Result<WorkId> {
        fs::create_dir_all(self.works_folder())?;
        let name = Local::now().format("%Y-%m-%d_%H%M%S").to_string();
        for i in 1..1000 {
            let id = WorkId(if i == 1 {
                name.clone()
            } else {
                format!("{name}_{i}")
            });
            match fs::create_dir(self.work(&id)) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                result => return result.map(|()| id),
            }
        }
        Err(io::Error::other("brak wolnej nazwy dla pracy"))
    }

    pub fn save(
        &self,
        id: &WorkId,
        background: Option<&Arc<Bitmap>>,
        paint: &Bitmap,
    ) -> io::Result<()> {
        let work = self.work(id);
        fs::create_dir_all(&work)?;

        write_png(&work.join("farba.png"), paint)?;
        let background_file = work.join("tlo.png");
        match background {
            Some(background) => write_png(&background_file, background)?,
            None => remove_if_exists(&background_file)?,
        }

        // Opis na końcu: katalog bez niego to niedokończony pierwszy zapis.
        let info_file = work.join("praca.json");
        let now = Local::now().fixed_offset();
        let info = Info {
            version: VERSION,
            created: read_info(&info_file).map_or(now, |info| info.created),
            modified: now,
        };
        write_atomic(&info_file, |file| {
            serde_json::to_writer_pretty(file, &info).map_err(io::Error::other)
        })?;

        let whole = Drawing::from_layers(background.cloned(), paint.clone())
            .ok_or_else(|| io::Error::other("tło i farba mają różne rozmiary"))?;
        let pixels = whole.composite(paint.bounds());
        let picture = Bitmap::from_pixels(paint.width(), paint.height(), pixels)
            .expect("obraz ma rozmiar kartki");
        write_png(&self.picture(id), &picture)
    }

    pub fn load(&self, id: &WorkId) -> io::Result<Drawing> {
        let work = self.work(id);
        read_info(&work.join("praca.json"))?;
        let paint = read_png(&work.join("farba.png"))?;
        let background = match read_png(&work.join("tlo.png")) {
            Ok(background) => Some(Arc::new(background)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        Drawing::from_layers(background, paint)
            .ok_or_else(|| io::Error::other("tło i farba mają różne rozmiary"))
    }

    /// Wszystkie prace, najnowsze pierwsze. Czyta tylko opisy, więc sam rysunek może okazać się uszkodzony.
    pub fn works(&self) -> Vec<Work> {
        let Ok(entries) = fs::read_dir(self.works_folder()) else {
            return Vec::new();
        };
        let mut works: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let info = read_info(&entry.path().join("praca.json")).ok()?;
                Some(Work {
                    id: WorkId(entry.file_name().into_string().ok()?),
                    modified: info.modified.with_timezone(&Local),
                })
            })
            .collect();
        works.sort_by_key(|work| std::cmp::Reverse(work.modified));
        works
    }

    /// Ostatnio zmieniana praca, którą da się otworzyć. Uszkodzone są pomijane i zostają na dysku.
    pub fn latest(&self) -> Option<(WorkId, Drawing)> {
        self.works().into_iter().find_map(|work| {
            let drawing = self.load(&work.id).ok()?;
            Some((work.id, drawing))
        })
    }

    /// Cały rysunek pomniejszony `THUMBNAIL_SHRINK` razy.
    pub fn thumbnail(&self, id: &WorkId) -> io::Result<Bitmap> {
        let drawing = self.load(id)?;
        let whole = drawing.composite(drawing.paint().bounds());
        const N: usize = THUMBNAIL_SHRINK;
        let (width, height) = (WIDTH / N, HEIGHT / N);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0u32; 4];
                for row in y * N..(y + 1) * N {
                    for pixel in &whole[row * WIDTH + x * N..][..N] {
                        for (sum, value) in sum.iter_mut().zip(pixel) {
                            *sum += u32::from(*value);
                        }
                    }
                }
                pixels.push(sum.map(|sum| (sum / (N * N) as u32) as u8));
            }
        }
        Ok(Bitmap::from_pixels(width, height, pixels).expect("rozmiar wyliczony wyżej"))
    }

    /// Przenosi do kosza pracę i gotowy obraz.
    pub fn delete(&self, id: &WorkId) -> io::Result<()> {
        // Praca pierwsza: gdy się nie uda, nadal jest w galerii razem z obrazem.
        let files: Vec<_> = [self.work(id), self.picture(id)]
            .into_iter()
            .filter(|path| path.exists())
            .collect();
        (self.trash)(&files)
    }

    fn works_folder(&self) -> PathBuf {
        self.folder.join(".prace")
    }

    fn work(&self, id: &WorkId) -> PathBuf {
        self.works_folder().join(&id.0)
    }

    fn picture(&self, id: &WorkId) -> PathBuf {
        self.folder.join(format!("{}.png", id.0))
    }
}

fn system_trash(files: &[PathBuf]) -> io::Result<()> {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut context = trash::TrashContext::new();
    // Domyślny sposób przez Findera wymaga dodatkowej zgody systemu.
    #[cfg(target_os = "macos")]
    trash::macos::TrashContextExtMacos::set_delete_method(
        &mut context,
        trash::macos::DeleteMethod::NsFileManager,
    );
    context.delete_all(files).map_err(io::Error::other)
}

fn read_info(path: &Path) -> io::Result<Info> {
    let info: Info = serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)?;
    if info.version == VERSION {
        Ok(info)
    } else {
        Err(io::Error::other("nieznana wersja pracy"))
    }
}

fn read_png(path: &Path) -> io::Result<Bitmap> {
    let file = BufReader::new(File::open(path)?);
    let image = image::load(file, ImageFormat::Png)
        .map_err(io::Error::other)?
        .into_rgba8();
    let size = (image.width() as usize, image.height() as usize);
    if size != (WIDTH, HEIGHT) {
        return Err(io::Error::other("obraz nie ma rozmiaru kartki"));
    }
    let pixels = image.pixels().map(|p| p.0).collect();
    Ok(Bitmap::from_pixels(WIDTH, HEIGHT, pixels).expect("rozmiar sprawdzony wyżej"))
}

fn write_png(path: &Path, bitmap: &Bitmap) -> io::Result<()> {
    write_atomic(path, |file| {
        PngEncoder::new_with_quality(file, CompressionType::Fast, FilterType::Sub)
            .write_image(
                bitmap.pixels().as_flattened(),
                bitmap.width() as u32,
                bitmap.height() as u32,
                ExtendedColorType::Rgba8,
            )
            .map_err(io::Error::other)
    })
}

/// Zapis obok i zamiana nazwy. Awaria w trakcie zostawia poprzednią wersję pliku.
fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = BufWriter::new(File::create(&temporary)?);
    write(&mut file)?;
    file.flush()?;
    file.get_ref().sync_all()?;
    fs::rename(&temporary, path)
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
