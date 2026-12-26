//! Zapis bieżącej pracy w tle, bez udziału dziecka.

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bazgroly::{Bitmap, Drawing, Store, WorkId};
use eframe::egui::Context;

/// Tyle najwyżej czeka skończona kreska. Następne kreski nie odsuwają zapisu.
const DELAY: Duration = Duration::from_secs(1);
const RETRY: Duration = Duration::from_secs(5);

struct Job {
    id: WorkId,
    background: Option<Arc<Bitmap>>,
    paint: Bitmap,
}

pub struct Autosave {
    /// `None`, gdy system nie podał katalogu na obrazy.
    store: Option<Store>,
    /// Bieżąca praca. Pusta kartka dostaje nazwę dopiero przy pierwszym zapisie.
    id: Option<WorkId>,
    saved_revision: u64,
    save_at: Option<Instant>,
    jobs: Option<Sender<Job>>,
    /// Ile zleceń objął zapis i jak się skończył.
    results: Receiver<(usize, io::Result<()>)>,
    /// Zlecenia, na których wynik czekamy.
    waiting: usize,
    worker: Option<JoinHandle<()>>,
    failed: bool,
}

impl Autosave {
    /// Zwraca też ostatnią pracę albo czystą kartkę.
    pub fn start(store: Option<Store>, ctx: &Context) -> (Self, Drawing) {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, results) = channel();
        let worker = store.clone().map(|store| {
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                while let Ok(mut job) = inbox.recv() {
                    let mut count = 1;
                    // Nowsza wersja tej samej pracy zastępuje czekającą.
                    while let Ok(next) = inbox.try_recv() {
                        if next.id != job.id {
                            let _ = outbox.send((count, save(&store, &job)));
                            count = 0;
                        }
                        job = next;
                        count += 1;
                    }
                    let _ = outbox.send((count, save(&store, &job)));
                    ctx.request_repaint();
                }
            })
        });

        let (id, drawing) = match store.as_ref().and_then(Store::latest) {
            Some((id, drawing)) => (Some(id), drawing),
            None => (None, Drawing::default()),
        };
        let autosave = Self {
            failed: store.is_none(),
            store,
            id,
            saved_revision: drawing.revision(),
            save_at: None,
            jobs: Some(jobs),
            results,
            waiting: 0,
            worker,
        };
        (autosave, drawing)
    }

    /// Czy ostatni zapis się nie udał.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Do wywołania w każdej klatce.
    pub fn update(&mut self, drawing: &Drawing, ctx: &Context) {
        while let Ok(result) = self.results.try_recv() {
            self.finished(result);
        }
        if self.save_at.is_none() && drawing.revision() != self.saved_revision {
            self.save_at = Some(Instant::now() + DELAY);
        }
        // W trakcie kreski czekamy, jej koniec i tak odświeży okno.
        let Some(at) = self.save_at.filter(|_| !drawing.is_drawing()) else {
            return;
        };
        let left = at.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.save(drawing);
        }
        if let Some(at) = self.save_at {
            ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
        }
    }

    /// Zapisuje bieżącą pracę i zwraca czystą kartkę. Gdy zapis się nie uda, zwraca `None`,
    /// bo rysunek na ekranie jest wtedy jedyną kopią.
    pub fn new_page(&mut self, drawing: &Drawing) -> Option<Drawing> {
        self.save_if_changed(drawing);
        while self.waiting > 0 {
            let Ok(result) = self.results.recv() else {
                break;
            };
            self.finished(result);
        }
        if self.failed && !drawing.is_blank() {
            return None;
        }
        let page = Drawing::default();
        self.id = None;
        self.saved_revision = page.revision();
        self.save_at = None;
        Some(page)
    }

    /// Zapisuje resztę i czeka, aż wszystko trafi na dysk.
    pub fn finish(&mut self, drawing: &Drawing) {
        self.save_if_changed(drawing);
        self.jobs = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    fn save_if_changed(&mut self, drawing: &Drawing) {
        if self.save_at.is_some() || drawing.revision() != self.saved_revision {
            self.save(drawing);
        }
    }

    fn save(&mut self, drawing: &Drawing) {
        self.save_at = None;
        self.saved_revision = drawing.revision();
        let (Some(store), Some(jobs)) = (&self.store, &self.jobs) else {
            return;
        };
        let id = match &self.id {
            Some(id) => id.clone(),
            // Np. narysowane i od razu cofnięte.
            None if drawing.is_blank() => return,
            None => match store.create() {
                Ok(id) => {
                    self.id = Some(id.clone());
                    id
                }
                Err(error) => {
                    self.failed = true;
                    self.retry(&error);
                    return;
                }
            },
        };
        self.waiting += 1;
        let _ = jobs.send(Job {
            id,
            background: drawing.background().cloned(),
            paint: drawing.paint().clone(),
        });
    }

    fn finished(&mut self, (count, result): (usize, io::Result<()>)) {
        self.waiting -= count;
        self.failed = result.is_err();
        if let Err(error) = result {
            self.retry(&error);
        }
    }

    fn retry(&mut self, error: &io::Error) {
        eprintln!("Nie udało się zapisać rysunku: {error}");
        self.save_at = Some(Instant::now() + RETRY);
    }
}

fn save(store: &Store, job: &Job) -> io::Result<()> {
    store.save(&job.id, job.background.as_ref(), &job.paint)
}
