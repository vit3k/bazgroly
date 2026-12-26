use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bazgroly::{Bitmap, Brush, Drawing, HEIGHT, Rect, Sample, Store, Tool, WIDTH, WorkId};
use tempfile::TempDir;

const ALL: Rect = Rect {
    x0: 0,
    y0: 0,
    x1: WIDTH,
    y1: HEIGHT,
};

fn store() -> (TempDir, Store) {
    let folder = tempfile::tempdir().unwrap();
    let store = Store::with_trash(folder.path().join("Bazgroly"), test_trash);
    (folder, store)
}

/// Kosz w katalogu testu, obok prac.
fn test_trash(files: &[PathBuf]) -> io::Result<()> {
    for file in files {
        let root = file.ancestors().find(|p| p.ends_with("Bazgroly")).unwrap();
        let trash = root.with_file_name("kosz");
        fs::create_dir_all(&trash)?;
        fs::rename(file, trash.join(file.file_name().unwrap()))?;
    }
    Ok(())
}

/// Półprzezroczysta kreska na wysokości `y`.
fn drawing(y: f32) -> Drawing {
    let mut d = Drawing::default();
    let brush = Brush {
        tool: Tool::Paintbrush,
        color: [220, 30, 30],
        size: 40.0,
    };
    let sample = |x, time| Sample {
        x,
        y,
        pressure: 0.3,
        time,
    };
    d.begin_stroke(brush, sample(200.0, 0.0));
    d.extend_stroke(sample(900.0, 0.1));
    d.end_stroke();
    d
}

fn save(store: &Store, d: &Drawing) -> WorkId {
    let id = store.create().unwrap();
    store.save(&id, d.background(), d.paint()).unwrap();
    id
}

fn same(a: &Drawing, b: &Drawing) -> bool {
    a.paint().pixels() == b.paint().pixels() && a.composite(ALL) == b.composite(ALL)
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(files(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }
    found
}

/// Katalog jedynej pracy.
fn only_work(folder: &TempDir) -> PathBuf {
    let works = folder.path().join("Bazgroly/.prace");
    let mut entries = fs::read_dir(works).unwrap();
    let work = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    work
}

#[test]
fn praca_po_zapisie_i_odczycie_jest_identyczna() {
    let (folder, store) = store();
    let pixels = (0..WIDTH * HEIGHT)
        .map(|i| [(i % 251) as u8, (i % 241) as u8, (i % 7) as u8, 255])
        .collect();
    let photo = Arc::new(Bitmap::from_pixels(WIDTH, HEIGHT, pixels).unwrap());
    let d = Drawing::from_layers(Some(photo.clone()), drawing(300.0).paint().clone()).unwrap();
    let id = save(&store, &d);

    let loaded = store.load(&id).unwrap();
    assert!(same(&d, &loaded));
    assert!(loaded.background().unwrap().pixels() == photo.pixels());
    let files = files(folder.path());
    assert_eq!(files.len(), 4, "{files:?}");
    assert!(files.iter().all(|f| f.extension().unwrap() != "tmp"));
}

#[test]
fn ponowny_zapis_zastepuje_poprzedni() {
    let (folder, store) = store();
    let id = save(&store, &drawing(300.0));
    let newer = drawing(700.0);
    store.save(&id, None, newer.paint()).unwrap();
    assert!(same(&newer, &store.load(&id).unwrap()));
    only_work(&folder);
}

#[test]
fn otwiera_sie_ostatnio_zmieniana_praca() {
    let (_folder, store) = store();
    assert!(store.latest().is_none());
    let first = save(&store, &drawing(300.0));
    let second = save(&store, &drawing(700.0));
    assert_ne!(first, second);
    assert_eq!(store.latest().unwrap().0, second);

    store.save(&first, None, drawing(500.0).paint()).unwrap();
    assert_eq!(store.latest().unwrap().0, first);
}

#[test]
fn uszkodzona_praca_jest_pomijana_i_zostaje_na_dysku() {
    let (folder, store) = store();
    save(&store, &drawing(300.0));
    let paint = only_work(&folder).join("farba.png");
    let bytes = fs::read(&paint).unwrap();
    fs::write(&paint, &bytes[..bytes.len() / 2]).unwrap();
    assert!(store.latest().is_none());

    let good = save(&store, &drawing(700.0));
    assert_eq!(store.latest().unwrap().0, good);
    assert!(paint.exists());
}

#[test]
fn niedokonczony_pierwszy_zapis_jest_pomijany() {
    let (folder, store) = store();
    let good = save(&store, &drawing(300.0));
    store.create().unwrap();
    assert_eq!(store.latest().unwrap().0, good);
    drop(folder);
}

#[test]
fn nieudany_zapis_zwraca_blad() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("plik");
    fs::write(&file, "to nie katalog").unwrap();
    assert!(Store::new(&file).create().is_err());
}

#[test]
fn galeria_pokazuje_najnowsze_prace_najpierw() {
    let (_folder, store) = store();
    assert!(store.works().is_empty());
    let first = save(&store, &drawing(300.0));
    let second = save(&store, &drawing(700.0));
    let ids = || store.works().into_iter().map(|w| w.id).collect::<Vec<_>>();
    assert_eq!(ids(), [second.clone(), first.clone()]);
    store.save(&first, None, drawing(500.0).paint()).unwrap();
    assert_eq!(ids(), [first, second]);
}

#[test]
fn miniatura_to_pomniejszony_rysunek() {
    let (_folder, store) = store();
    let d = drawing(300.0);
    let thumbnail = store.thumbnail(&save(&store, &d)).unwrap();
    assert_eq!((thumbnail.width(), thumbnail.height()), (640, 400));
    // Środek jednolitej kreski i pusta kartka mają dokładnie te same kolory co oryginał.
    let whole = d.composite(ALL);
    assert_ne!(whole[300 * WIDTH + 600], [255; 4]);
    assert_eq!(thumbnail.pixel(150, 75), whole[300 * WIDTH + 600]);
    assert_eq!(thumbnail.pixel(600, 350), [255; 4]);
}

#[test]
fn uszkodzona_praca_nie_blokuje_galerii() {
    let (folder, store) = store();
    let broken = save(&store, &drawing(300.0));
    fs::write(only_work(&folder).join("farba.png"), "to nie obraz").unwrap();
    let good = save(&store, &drawing(700.0));
    assert_eq!(store.works().len(), 2);
    assert!(store.thumbnail(&broken).is_err());
    assert!(store.thumbnail(&good).is_ok());
}

#[test]
fn usuniecie_przenosi_do_kosza_prace_i_obraz() {
    let (folder, store) = store();
    let kept = save(&store, &drawing(300.0));
    let deleted = save(&store, &drawing(700.0));
    store.delete(&deleted).unwrap();

    let left: Vec<_> = store.works().into_iter().map(|w| w.id).collect();
    assert_eq!(left, [kept]);
    assert_eq!(files(&folder.path().join("Bazgroly")).len(), 3);
    assert_eq!(files(&folder.path().join("kosz")).len(), 3);
}

#[test]
fn usunac_mozna_takze_gdy_brakuje_gotowego_obrazu() {
    let (folder, store) = store();
    let id = save(&store, &drawing(300.0));
    let picture = files(folder.path())
        .into_iter()
        .find(|f| f.parent().unwrap().ends_with("Bazgroly"))
        .unwrap();
    fs::remove_file(picture).unwrap();
    store.delete(&id).unwrap();
    assert!(store.works().is_empty());
}

#[test]
fn nieudane_usuniecie_zostawia_prace() {
    let (folder, _) = store();
    let store = Store::with_trash(folder.path().join("Bazgroly"), |_| {
        Err(io::Error::other("kosz nie działa"))
    });
    let id = save(&store, &drawing(300.0));
    assert!(store.delete(&id).is_err());
    assert!(store.load(&id).is_ok());
}
