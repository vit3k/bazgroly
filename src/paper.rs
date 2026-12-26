//! Kartka na ekranie: tekstura i przeliczanie współrzędnych.

use bazgroly::{Drawing, HEIGHT, Rect as PixelRect, WIDTH};
use eframe::egui::{
    Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2,
    vec2,
};

/// Jedyne miejsce, w którym punkty ekranu zamieniają się w piksele kartki.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Lewy górny róg kartki na ekranie.
    pub offset: Pos2,
    /// Punkty ekranu na piksel kartki.
    pub scale: f32,
}

impl View {
    /// Największa kartka, która mieści się w `area`, wyśrodkowana.
    pub fn fit(area: Rect) -> Self {
        let size = vec2(WIDTH as f32, HEIGHT as f32);
        let scale = (area.width() / size.x).min(area.height() / size.y).max(0.0);
        Self {
            offset: area.center() - size * scale / 2.0,
            scale,
        }
    }

    pub fn rect(&self) -> Rect {
        Rect::from_min_size(self.offset, vec2(WIDTH as f32, HEIGHT as f32) * self.scale)
    }

    /// Wynik może leżeć poza kartką.
    pub fn to_paper(self, pos: Pos2) -> Vec2 {
        (pos - self.offset) / self.scale
    }
}

pub struct PaperTexture(TextureHandle);

impl PaperTexture {
    pub fn new(ctx: &Context) -> Self {
        let blank = ColorImage::filled([WIDTH, HEIGHT], Color32::WHITE);
        Self(ctx.load_texture("kartka", blank, TextureOptions::LINEAR))
    }

    /// Przesyła tylko to, co zmieniło się od ostatniej klatki.
    pub fn update(&mut self, drawing: &mut Drawing) {
        let Some(rect) = drawing.take_dirty() else {
            return;
        };
        let PixelRect { x0, y0, .. } = rect;
        // Złożony obraz jest zawsze kryjący.
        let pixels = drawing
            .composite(rect)
            .into_iter()
            .map(|[r, g, b, _]| Color32::from_rgb(r, g, b))
            .collect();
        let image = ColorImage::new([rect.width(), rect.height()], pixels);
        self.0.set_partial([x0, y0], image, TextureOptions::LINEAR);
    }

    pub fn paint(&self, painter: &Painter, rect: Rect) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(self.0.id(), rect, uv, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kartka_jest_wysrodkowana_i_zachowuje_proporcje() {
        let area = Rect::from_min_size(pos2(100.0, 56.0), vec2(1600.0, 500.0));
        let rect = View::fit(area).rect();
        assert_eq!(rect.center(), area.center());
        assert_eq!(rect.size(), vec2(800.0, 500.0));
    }

    #[test]
    fn rogi_kartki_trafiaja_w_skrajne_piksele() {
        let view = View::fit(Rect::from_min_size(pos2(100.0, 56.0), vec2(1160.0, 672.0)));
        let start = view.to_paper(view.rect().min);
        let end = view.to_paper(view.rect().max);
        assert!(start.length() < 0.01);
        assert!((end - vec2(WIDTH as f32, HEIGHT as f32)).length() < 0.01);
    }
}
