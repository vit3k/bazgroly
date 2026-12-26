//! Zdjęcie z okna wyboru albo ze schowka, wczytywane w tle.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use bazgroly::{Bitmap, decode_photo, load_photo};
use eframe::egui::Context;
use rfd::AsyncFileDialog;

#[cfg(target_os = "macos")]
pub const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif"];
#[cfg(not(target_os = "macos"))]
const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png"];

pub enum Source {
    File(PathBuf),
    /// Zawartość pliku ze schowka.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Data(Vec<u8>),
}

enum Step {
    Chosen,
    Loaded(io::Result<Bitmap>),
}

/// Jedno wybieranie zdjęcia. Upuszczenie przerywa czekanie na wynik.
pub struct Picker {
    steps: Receiver<Step>,
    choosing: bool,
}

pub enum Progress {
    /// Okno wyboru jest otwarte.
    Choosing,
    Loading,
    Cancelled,
    Loaded(io::Result<Bitmap>),
}

impl Picker {
    pub fn open(frame: &eframe::Frame, ctx: &Context) -> Self {
        // Okno musi powstać na głównym wątku, a czekać na nie może dowolny.
        let dialog = AsyncFileDialog::new()
            .set_parent(frame)
            .add_filter("Zdjęcia", EXTENSIONS)
            .pick_file();
        Self::start(ctx, true, || {
            let file = pollster::block_on(dialog)?;
            Some(Source::File(file.path().to_owned()))
        })
    }

    pub fn paste(source: Source, ctx: &Context) -> Self {
        Self::start(ctx, false, || Some(source))
    }

    fn start(
        ctx: &Context,
        choosing: bool,
        source: impl FnOnce() -> Option<Source> + Send + 'static,
    ) -> Self {
        let (sender, steps) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Some(source) = source() {
                let _ = sender.send(Step::Chosen);
                ctx.request_repaint();
                let photo = match source {
                    Source::File(path) => load_photo(&path),
                    Source::Data(bytes) => decode_photo(&bytes),
                };
                let _ = sender.send(Step::Loaded(photo));
            }
            // Rozłączony kanał oznacza rezygnację z wyboru.
            drop(sender);
            ctx.request_repaint();
        });
        Self { steps, choosing }
    }

    /// Plik jest już wybrany, ale jeszcze nie wczytany.
    pub fn is_loading(&self) -> bool {
        !self.choosing
    }

    pub fn progress(&mut self) -> Progress {
        loop {
            match self.steps.try_recv() {
                Ok(Step::Chosen) => self.choosing = false,
                Ok(Step::Loaded(result)) => return Progress::Loaded(result),
                Err(TryRecvError::Disconnected) => return Progress::Cancelled,
                Err(TryRecvError::Empty) if self.choosing => return Progress::Choosing,
                Err(TryRecvError::Empty) => return Progress::Loading,
            }
        }
    }
}
