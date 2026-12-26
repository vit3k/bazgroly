use std::sync::OnceLock;

use crate::bitmap::{Bitmap, Rect, Rgba, over};

pub type Rgb = [u8; 3];

/// Nacisk podawany dla myszy i gładzika: kreska ma wtedy pełną wybraną grubość.
pub const MOUSE_PRESSURE: f32 = 1.0;

/// Krycie pędzla przy najlżejszym dotyku.
const LIGHTEST_PAINT: f32 = 0.1;
/// Krycie kredki i grubość gumki przy najlżejszym dotyku.
const LIGHTEST: f32 = 0.25;
/// Krzywa krycia. Powyżej 1 jasne kreski zajmują większą część zakresu nacisku.
const OPACITY_GAMMA: f32 = 1.2;
/// Krzywa grubości gumki. Poniżej 1 lekki nacisk daje wyraźny efekt.
const WIDTH_GAMMA: f32 = 0.6;
/// Stała czasowa wygładzania nacisku, w sekundach.
const PRESSURE_SMOOTHING: f64 = 0.012;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Gładka kreska, nacisk zmienia krycie.
    Paintbrush,
    /// Faktura papieru, nacisk zmienia krycie.
    Crayon,
    /// Ściera farbę, nacisk zmienia grubość.
    Eraser,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub tool: Tool,
    pub color: Rgb,
    /// Średnica w pikselach kartki. Dla gumki przy pełnym nacisku.
    pub size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Pozycja w pikselach kartki, może leżeć poza nią.
    pub x: f32,
    pub y: f32,
    /// 0-1
    pub pressure: f32,
    /// Sekundy od dowolnego początku.
    pub time: f64,
}

/// Punkt kreski po przeliczeniu nacisku.
#[derive(Clone, Copy)]
struct Dab {
    x: f32,
    y: f32,
    radius: f32,
    opacity: f32,
}

impl Dab {
    fn lerp(self, other: Dab, t: f32) -> Dab {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Dab {
            x: mix(self.x, other.x),
            y: mix(self.y, other.y),
            radius: mix(self.radius, other.radius),
            opacity: mix(self.opacity, other.opacity),
        }
    }
}

/// Trwająca kreska. Gładka krzywa biegnie przez środki odcinków między próbkami.
pub(crate) struct Stroke {
    brush: Brush,
    /// Krycie całej kreski. Bierzemy maksimum, więc kreska nie ciemnieje tam, gdzie zachodzi na siebie.
    mask: Vec<u8>,
    pressure: f32,
    time: f64,
    /// Ostatnia próbka, czyli punkt kontrolny następnego łuku.
    control: Dab,
    /// Koniec tego, co już narysowano.
    end: Dab,
}

impl Stroke {
    pub fn new(brush: Brush, sample: Sample, pixel_count: usize) -> Self {
        let pressure = sample.pressure.clamp(0.0, 1.0);
        let dab = dab(brush, sample, pressure);
        Self {
            brush,
            mask: vec![0; pixel_count],
            pressure,
            time: sample.time,
            control: dab,
            end: dab,
        }
    }

    /// Kropka na początku kreski.
    pub fn start(&self) -> Path {
        Path(vec![self.end, self.end])
    }

    pub fn extend(&mut self, sample: Sample) -> Path {
        // Próbki z tym samym czasem też muszą zmieniać nacisk.
        let elapsed = (sample.time - self.time).max(0.001);
        let weight = 1.0 - (-elapsed / PRESSURE_SMOOTHING).exp();
        self.pressure += (sample.pressure.clamp(0.0, 1.0) - self.pressure) * weight as f32;
        self.time = sample.time;

        let next = dab(self.brush, sample, self.pressure);
        let path = Path::curve(self.end, self.control, self.control.lerp(next, 0.5));
        self.end = self.control.lerp(next, 0.5);
        self.control = next;
        path
    }

    /// Brakująca połówka ostatniego odcinka.
    pub fn finish(&self) -> Path {
        Path(vec![self.end, self.control])
    }

    /// Rysuje odcinek. `original` zwraca piksel sprzed całej kreski.
    pub fn paint(
        &mut self,
        paint: &mut Bitmap,
        a: PathSegment,
        original: impl Fn(usize, usize) -> Rgba,
    ) {
        let width = paint.width();
        let PathSegment(a, b) = a;
        let Some(rect) = PathSegment(a, b).bounds(paint.bounds()) else {
            return;
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length2 = dx * dx + dy * dy;

        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let (px, py) = (x as f32 + 0.5 - a.x, y as f32 + 0.5 - a.y);
                let t = if length2 > 0.0 {
                    ((px * dx + py * dy) / length2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let near = a.lerp(b, t);
                let distance = (px - dx * t).hypot(py - dy * t);
                let coverage = (near.radius - distance + 0.5).clamp(0.0, 1.0) * near.opacity;
                let value = (coverage * 255.0).round() as u8;

                let i = y * width + x;
                if value <= self.mask[i] {
                    continue;
                }
                self.mask[i] = value;
                let alpha = f32::from(value) / 255.0;
                let before = original(x, y);
                paint.pixels_mut()[i] = match self.brush.tool {
                    Tool::Paintbrush => over(self.brush.color, alpha, before),
                    Tool::Crayon => over(self.brush.color, alpha * grain(x, y), before),
                    Tool::Eraser => erase(before, alpha),
                };
            }
        }
    }
}

fn dab(brush: Brush, sample: Sample, pressure: f32) -> Dab {
    let (lightest, gamma) = match brush.tool {
        Tool::Paintbrush => (LIGHTEST_PAINT, OPACITY_GAMMA),
        Tool::Crayon => (LIGHTEST, OPACITY_GAMMA),
        Tool::Eraser => (LIGHTEST, WIDTH_GAMMA),
    };
    let strength = lightest + (1.0 - lightest) * pressure.powf(gamma);
    let (width, opacity) = match brush.tool {
        Tool::Eraser => (strength, 1.0),
        Tool::Paintbrush | Tool::Crayon => (1.0, strength),
    };
    Dab {
        x: sample.x,
        y: sample.y,
        radius: brush.size * width / 2.0,
        opacity,
    }
}

fn erase(before: Rgba, alpha: f32) -> Rgba {
    let a = (f32::from(before[3]) * (1.0 - alpha)).round() as u8;
    if a == 0 {
        [0; 4]
    } else {
        [before[0], before[1], before[2], a]
    }
}

/// Łamana, na którą zamieniono łuk.
pub(crate) struct Path(Vec<Dab>);

impl Path {
    fn curve(from: Dab, control: Dab, to: Dab) -> Self {
        let length = (control.x - from.x).hypot(control.y - from.y)
            + (to.x - control.x).hypot(to.y - control.y);
        // Przy dużym promieniu załamania są niewidoczne, więc wystarczą dłuższe odcinki.
        let step = (from.radius.max(to.radius) / 4.0).max(2.0);
        // Limit chroni przed absurdalnymi współrzędnymi.
        let count = (length / step).ceil().clamp(1.0, 256.0) as usize;
        let point = |i: usize| {
            let t = i as f32 / count as f32;
            from.lerp(control, t).lerp(control.lerp(to, t), t)
        };
        Self((0..=count).map(point).collect())
    }

    pub fn segments(&self) -> impl Iterator<Item = PathSegment> + '_ {
        self.0.windows(2).map(|p| PathSegment(p[0], p[1]))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PathSegment(Dab, Dab);

impl PathSegment {
    /// Piksele, które odcinek może zmienić, albo `None`, gdy leży poza kartką.
    pub fn bounds(&self, limit: Rect) -> Option<Rect> {
        let PathSegment(a, b) = *self;
        let reach = a.radius.max(b.radius) + 1.0;
        // Rzutowanie `as` obcina wartości ujemne do zera.
        let rect = Rect {
            x0: (a.x.min(b.x) - reach).floor() as usize,
            y0: (a.y.min(b.y) - reach).floor() as usize,
            x1: ((a.x.max(b.x) + reach).ceil() as usize).min(limit.x1),
            y1: ((a.y.max(b.y) + reach).ceil() as usize).min(limit.y1),
        };
        (rect.x0 < rect.x1 && rect.y0 < rect.y1).then_some(rect)
    }
}

/// Faktura papieru (0-1), zawsze taka sama w danym miejscu kartki.
fn grain(x: usize, y: usize) -> f32 {
    const CELLS: usize = 128;
    /// Ziarno ma około 2 px, żeby było widoczne po przeskalowaniu kartki do okna.
    const SIZE: usize = 2 * CELLS;
    static TILE: OnceLock<Vec<f32>> = OnceLock::new();

    let tile = TILE.get_or_init(|| {
        // xorshift: wystarczy szum, ważna jest powtarzalność.
        let mut state = 0x9e37_79b9_u32;
        let noise: Vec<f32> = (0..CELLS * CELLS)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as f32 / u32::MAX as f32
            })
            .collect();
        let at = |x: usize, y: usize| noise[y % CELLS * CELLS + x % CELLS];
        let soft = |x: usize, y: usize| {
            let sides = at(x + 1, y) + at(x + CELLS - 1, y) + at(x, y + 1) + at(x, y + CELLS - 1);
            (2.0 * at(x, y) + sides) / 6.0
        };
        (0..SIZE * SIZE)
            .map(|i| {
                let (x, y) = (i % SIZE, i / SIZE);
                let (cx, cy) = (x / 2, y / 2);
                let (nx, ny) = (cx + x % 2, cy + y % 2);
                let value = (soft(cx, cy) + soft(nx, cy) + soft(cx, ny) + soft(nx, ny)) / 4.0;
                ((value - 0.38) * 6.0).clamp(0.0, 1.0)
            })
            .collect()
    });
    tile[y % SIZE * SIZE + x % SIZE]
}
