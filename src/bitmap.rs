/// Kolor z przezroczystością niepomnożoną, jak w PNG, żeby zapis i odczyt były bezstratne.
pub type Rgba = [u8; 4];

/// Prostokąt w pikselach, bez prawej i dolnej krawędzi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Rect {
    pub fn width(&self) -> usize {
        self.x1 - self.x0
    }

    pub fn height(&self) -> usize {
        self.y1 - self.y0
    }

    pub(crate) fn union(self, other: Rect) -> Rect {
        Rect {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    width: usize,
    height: usize,
    pixels: Vec<Rgba>,
}

impl Bitmap {
    pub fn transparent(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
        }
    }

    /// `None`, gdy liczba pikseli nie zgadza się z rozmiarem.
    pub fn from_pixels(width: usize, height: usize, pixels: Vec<Rgba>) -> Option<Self> {
        (pixels.len() == width * height).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn pixels(&self) -> &[Rgba] {
        &self.pixels
    }

    pub fn pixel(&self, x: usize, y: usize) -> Rgba {
        self.pixels[y * self.width + x]
    }

    pub(crate) fn bounds(&self) -> Rect {
        Rect {
            x0: 0,
            y0: 0,
            x1: self.width,
            y1: self.height,
        }
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [Rgba] {
        &mut self.pixels
    }

    pub(crate) fn copy_rect(&self, rect: Rect) -> Vec<Rgba> {
        (rect.y0..rect.y1)
            .flat_map(|y| &self.pixels[y * self.width + rect.x0..y * self.width + rect.x1])
            .copied()
            .collect()
    }

    /// Wstawia `pixels` w miejsce `rect` i zostawia w nich poprzednią zawartość.
    pub(crate) fn swap_rect(&mut self, rect: Rect, pixels: &mut [Rgba]) {
        for (row, y) in pixels.chunks_mut(rect.width()).zip(rect.y0..) {
            let start = y * self.width;
            self.pixels[start + rect.x0..start + rect.x1].swap_with_slice(row);
        }
    }
}

/// Nakłada kolor `top` o kryciu `alpha` (0-1) na piksel `under`.
pub(crate) fn over(top: [u8; 3], alpha: f32, under: Rgba) -> Rgba {
    let under_alpha = f32::from(under[3]) / 255.0 * (1.0 - alpha);
    let out_alpha = alpha + under_alpha;
    let a = (out_alpha * 255.0).round() as u8;
    if a == 0 {
        return [0; 4];
    }
    let mix = |i: usize| {
        let sum = f32::from(top[i]) * alpha + f32::from(under[i]) * under_alpha;
        (sum / out_alpha).round() as u8
    };
    [mix(0), mix(1), mix(2), a]
}
