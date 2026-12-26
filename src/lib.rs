//! Rdzeń aplikacji Bazgroły: kartka, narzędzia, wypełnianie, cofanie i zapis prac.
//! Nie zależy od okna ani od systemu, dzięki czemu da się go testować bez ekranu.

mod bitmap;
mod drawing;
mod fill;
mod photo;
mod store;
mod stroke;

pub use bitmap::{Bitmap, Rect, Rgba};
pub use drawing::{Drawing, HEIGHT, UNDO_STEPS, WIDTH};
pub use fill::DEFAULT_TOLERANCE;
pub use photo::{decode_photo, load_photo};
pub use store::{Store, Trash, Work, WorkId};
pub use stroke::{Brush, MOUSE_PRESSURE, Rgb, Sample, Tool};
