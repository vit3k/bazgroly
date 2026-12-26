use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::bitmap::{Bitmap, Rect, Rgba, over};
use crate::fill;
use crate::stroke::{Brush, Path, Rgb, Sample, Stroke};

pub const WIDTH: usize = 2560;
pub const HEIGHT: usize = 1600;
pub const UNDO_STEPS: usize = 20;

const TILE: usize = 64;
const WHITE: Rgba = [255; 4];

/// Jeden krok historii. Zastosowany zamienia się w krok przeciwny.
#[derive(Default)]
struct Change {
    /// Zmienione kafelki farby, klucz to położenie kafelka.
    tiles: HashMap<(usize, usize), Vec<Rgba>>,
    /// `Some`, gdy krok zmienia tło. W środku tło do przywrócenia.
    background: Option<Option<Arc<Bitmap>>>,
}

/// Praca dziecka: tło, farba i historia zmian.
pub struct Drawing {
    background: Option<Arc<Bitmap>>,
    paint: Bitmap,
    undo: VecDeque<Change>,
    redo: Vec<Change>,
    /// Kafelki sprzed trwającej zmiany.
    pending: HashMap<(usize, usize), Vec<Rgba>>,
    stroke: Option<Stroke>,
    dirty: Option<Rect>,
    revision: u64,
}

impl Default for Drawing {
    fn default() -> Self {
        Self::new(WIDTH, HEIGHT)
    }
}

impl Drawing {
    pub fn new(width: usize, height: usize) -> Self {
        Self::from_layers(None, Bitmap::transparent(width, height))
            .expect("bez tła rozmiary są zawsze zgodne")
    }

    /// `None`, gdy warstwy mają różne rozmiary.
    pub fn from_layers(background: Option<Arc<Bitmap>>, paint: Bitmap) -> Option<Self> {
        if background
            .as_ref()
            .is_some_and(|b| b.bounds() != paint.bounds())
        {
            return None;
        }
        Some(Self {
            dirty: Some(paint.bounds()),
            background,
            paint,
            undo: VecDeque::new(),
            redo: Vec::new(),
            pending: HashMap::new(),
            stroke: None,
            revision: 0,
        })
    }

    pub fn background(&self) -> Option<&Arc<Bitmap>> {
        self.background.as_ref()
    }

    pub fn paint(&self) -> &Bitmap {
        &self.paint
    }

    /// Bez zdjęcia i bez farby. Takich kartek nie zapisujemy.
    pub fn is_blank(&self) -> bool {
        self.background.is_none() && self.paint.pixels().iter().all(|p| p[3] == 0)
    }

    /// Rośnie po każdej zakończonej zmianie, także po cofnięciu.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_drawing(&self) -> bool {
        self.stroke.is_some()
    }

    /// Obraz widoczny dla dziecka: farba na tle, tło na bieli.
    pub fn composite(&self, rect: Rect) -> Vec<Rgba> {
        let mut out = Vec::with_capacity(rect.width() * rect.height());
        for y in rect.y0..rect.y1 {
            out.extend((rect.x0..rect.x1).map(|x| self.visible(x, y)));
        }
        out
    }

    /// Fragment zmieniony od poprzedniego wywołania, do przesłania na ekran.
    pub fn take_dirty(&mut self) -> Option<Rect> {
        self.dirty.take()
    }

    pub fn begin_stroke(&mut self, brush: Brush, sample: Sample) {
        self.end_stroke();
        let stroke = Stroke::new(brush, sample, self.paint.pixels().len());
        let path = stroke.start();
        self.stroke = Some(stroke);
        self.draw(&path);
    }

    /// Bez rozpoczętej kreski nic nie robi.
    pub fn extend_stroke(&mut self, sample: Sample) {
        if let Some(path) = self.stroke.as_mut().map(|s| s.extend(sample)) {
            self.draw(&path);
        }
    }

    pub fn end_stroke(&mut self) {
        if let Some(path) = self.stroke.as_ref().map(Stroke::finish) {
            self.draw(&path);
            self.stroke = None;
            self.commit();
        }
    }

    /// Wypełnia obszar wokół punktu. Punkt poza kartką jest pomijany.
    pub fn fill(&mut self, x: usize, y: usize, color: Rgb, tolerance: u16) {
        self.end_stroke();
        let bounds = self.paint.bounds();
        if x >= bounds.x1 || y >= bounds.y1 {
            return;
        }
        let visible = Bitmap::from_pixels(bounds.x1, bounds.y1, self.composite(bounds))
            .expect("obraz ma rozmiar kartki");
        let region = fill::region(&visible, &self.paint, x, y, tolerance);
        self.remember(bounds);
        fill::paint(&mut self.paint, region, color);
        self.commit();
    }

    /// Podmienia tło, farba zostaje. Zwraca `false`, gdy rozmiar nie pasuje do kartki.
    pub fn set_background(&mut self, background: Option<Arc<Bitmap>>) -> bool {
        self.end_stroke();
        if background
            .as_ref()
            .is_some_and(|b| b.bounds() != self.paint.bounds())
        {
            return false;
        }
        let old = std::mem::replace(&mut self.background, background);
        self.touch(self.paint.bounds());
        self.push(Change {
            background: Some(old),
            ..Change::default()
        });
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.end_stroke();
        if let Some(change) = self.undo.pop_back() {
            let reverse = self.apply(change);
            self.redo.push(reverse);
        }
    }

    pub fn redo(&mut self) {
        self.end_stroke();
        if let Some(change) = self.redo.pop() {
            let reverse = self.apply(change);
            self.undo.push_back(reverse);
        }
    }

    fn visible(&self, x: usize, y: usize) -> Rgba {
        let top = self.paint.pixel(x, y);
        if top[3] == 255 {
            return top;
        }
        let below = match &self.background {
            Some(b) => layer_over(b.pixel(x, y), WHITE),
            None => WHITE,
        };
        layer_over(top, below)
    }

    fn draw(&mut self, path: &Path) {
        let Some(mut stroke) = self.stroke.take() else {
            return;
        };
        for segment in path.segments() {
            let Some(rect) = segment.bounds(self.paint.bounds()) else {
                continue;
            };
            self.remember(rect);
            let (pending, bounds) = (&self.pending, self.paint.bounds());
            stroke.paint(&mut self.paint, segment, |x, y| {
                let key = (x / TILE, y / TILE);
                let tile = tile_rect(key, bounds);
                pending[&key][(y - tile.y0) * tile.width() + x - tile.x0]
            });
            self.touch(rect);
        }
        self.stroke = Some(stroke);
    }

    /// Odkłada kafelki, które zaraz się zmienią.
    fn remember(&mut self, rect: Rect) {
        for ty in rect.y0 / TILE..=(rect.y1 - 1) / TILE {
            for tx in rect.x0 / TILE..=(rect.x1 - 1) / TILE {
                let paint = &self.paint;
                self.pending
                    .entry((tx, ty))
                    .or_insert_with(|| paint.copy_rect(tile_rect((tx, ty), paint.bounds())));
            }
        }
    }

    /// Zamyka zmianę. Kafelki bez różnic odpadają, a zmiana bez skutku nie tworzy kroku.
    fn commit(&mut self) {
        let mut tiles = std::mem::take(&mut self.pending);
        let mut changed: Option<Rect> = None;
        tiles.retain(|&key, old| {
            let rect = tile_rect(key, self.paint.bounds());
            let differs = self.paint.copy_rect(rect) != *old;
            if differs {
                changed = Some(changed.map_or(rect, |c| c.union(rect)));
            }
            differs
        });
        if let Some(rect) = changed {
            self.touch(rect);
            self.push(Change {
                tiles,
                background: None,
            });
        }
    }

    fn push(&mut self, change: Change) {
        self.revision += 1;
        self.redo.clear();
        self.undo.push_back(change);
        if self.undo.len() > UNDO_STEPS {
            self.undo.pop_front();
        }
    }

    fn apply(&mut self, mut change: Change) -> Change {
        self.revision += 1;
        for (&key, pixels) in &mut change.tiles {
            let rect = tile_rect(key, self.paint.bounds());
            self.paint.swap_rect(rect, pixels);
            self.touch(rect);
        }
        if let Some(background) = &mut change.background {
            std::mem::swap(&mut self.background, background);
            self.touch(self.paint.bounds());
        }
        change
    }

    fn touch(&mut self, rect: Rect) {
        self.dirty = Some(self.dirty.map_or(rect, |d| d.union(rect)));
    }
}

fn layer_over(top: Rgba, under: Rgba) -> Rgba {
    let [r, g, b, a] = top;
    match a {
        0 => under,
        255 => top,
        _ => over([r, g, b], f32::from(a) / 255.0, under),
    }
}

fn tile_rect((tx, ty): (usize, usize), bounds: Rect) -> Rect {
    Rect {
        x0: tx * TILE,
        y0: ty * TILE,
        x1: ((tx + 1) * TILE).min(bounds.x1),
        y1: ((ty + 1) * TILE).min(bounds.y1),
    }
}
