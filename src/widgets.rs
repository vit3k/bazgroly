//! Kontrolki według docs/makieta.html. Wymiary są w jednostkach makiety (okno 1280x800).

use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

use bazgroly::Rgb;
use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Color32, CursorIcon, FontId, Galley, Id, Image, ImageSource, Mesh, Pos2, Rect, Response,
    Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(0xeb, 0xeb, 0xe8);
pub const INK: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1c);
pub const LINE: Color32 = Color32::from_rgb(0xd2, 0xd2, 0xcd);
const RED: Color32 = Color32::from_rgb(0xc9, 0x36, 0x36);
pub const SOFT: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x66);
const TRACK: Color32 = Color32::from_rgb(0xbd, 0xbd, 0xb7);
const DASH: Color32 = Color32::from_rgb(0xa5, 0xa5, 0x9f);
const HOVER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 13);
const OUTLINE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 36);
const DISABLED: f32 = 0.3;

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

/// Odcień 0-360, nasycenie i jasność 0-1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Hsv {
    pub fn rgb(self) -> Rgb {
        [5.0, 3.0, 1.0].map(|n| {
            let k = (n + self.hue / 60.0) % 6.0;
            let dip = k.min(4.0 - k).clamp(0.0, 1.0);
            ((self.value - self.value * self.saturation * dip) * 255.0).round() as u8
        })
    }

    fn color(hue: f32, saturation: f32, value: f32) -> Color32 {
        color(
            Self {
                hue,
                saturation,
                value,
            }
            .rgb(),
        )
    }
}

pub fn color([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn label(ui: &Ui, text: &str, size: f32, color: Color32) -> Arc<Galley> {
    weighted(ui, text, size, 500.0, color)
}

fn weighted(ui: &Ui, text: &str, size: f32, weight: f32, color: Color32) -> Arc<Galley> {
    let format = TextFormat {
        font_id: FontId::proportional(size),
        color,
        coords: VariationCoords::new([(b"wght", weight)]),
        ..Default::default()
    };
    ui.fonts_mut(|f| f.layout_job(LayoutJob::single_section(text.to_owned(), format)))
}

fn icon(ui: &Ui, source: ImageSource<'static>, center: Pos2, size: f32, color: Color32) {
    Image::new(source)
        .tint(color)
        .paint_at(ui, Rect::from_center_size(center, vec2(size, size)));
}

fn click(ui: &Ui, rect: Rect, name: &str, selected: bool) -> Response {
    click_as(ui, rect, name, name, selected)
}

/// `key` odróżnia przyciski o tej samej nazwie.
fn click_as(ui: &Ui, rect: Rect, key: impl Hash + Debug, name: &str, selected: bool) -> Response {
    let response = ui
        .interact(rect, Id::unique(key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, name));
    response
}

/// Narzędzie: ikona nad podpisem.
pub fn tool_button(
    ui: &Ui,
    rect: Rect,
    source: ImageSource<'static>,
    name: &str,
    selected: bool,
) -> bool {
    let response = click(ui, rect, name, selected);
    let (fill, content) = if selected {
        (INK, Color32::WHITE)
    } else if response.hovered() {
        (HOVER, INK)
    } else {
        (Color32::TRANSPARENT, INK)
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    let center = rect.center();
    icon(ui, source, center - vec2(0.0, 11.0), 30.0, content);
    let text = label(ui, name, 14.0, content);
    let at = pos2(center.x - text.size().x / 2.0, center.y + 9.0);
    ui.painter().galley(at, text, content);
    response.clicked()
}

/// Przycisk paska górnego. `side` mówi, którą krawędzią przylega do `edge`.
/// Zwraca zajęty prostokąt i czy go kliknięto.
pub fn bar_button(
    ui: &Ui,
    edge: Pos2,
    side: Side,
    source: ImageSource<'static>,
    name: &str,
    enabled: bool,
) -> (Rect, bool) {
    let content = if enabled {
        INK
    } else {
        INK.gamma_multiply(DISABLED)
    };
    let text = label(ui, name, 15.0, content);
    let size = vec2(10.0 + 26.0 + 8.0 + text.size().x + 14.0, 44.0);
    let left = match side {
        Side::Left => edge.x,
        Side::Right => edge.x - size.x,
    };
    let rect = Rect::from_min_size(pos2(left, edge.y - size.y / 2.0), size);
    let response = click(ui, rect, name, false);
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, 8.0, HOVER);
    }
    icon(
        ui,
        source,
        rect.left_center() + vec2(23.0, 0.0),
        26.0,
        content,
    );
    let at = rect.left_center() + vec2(44.0, -text.size().y / 2.0);
    ui.painter().galley(at, text, content);
    (rect, enabled && response.clicked())
}

/// Główny przycisk ekranu lub panelu.
pub fn big_button(ui: &Ui, rect: Rect, name: &str) -> bool {
    let response = click(ui, rect, name, false);
    ui.painter().rect_filled(rect, 8.0, INK);
    text_at(ui, rect.center(), name, 15.0, Color32::WHITE);
    response.clicked()
}

/// Napis wyśrodkowany w `center`.
pub fn text_at(ui: &Ui, center: Pos2, text: &str, size: f32, color: Color32) {
    let text = label(ui, text, size, color);
    ui.painter().galley(center - text.size() / 2.0, text, color);
}

/// Napis zaczynający się w `left`, wyśrodkowany w pionie.
pub fn text_from(ui: &Ui, left: Pos2, text: &str, size: f32, weight: f32, color: Color32) {
    let text = weighted(ui, text, size, weight, color);
    ui.painter()
        .galley(left - vec2(0.0, text.size().y / 2.0), text, color);
}

/// Pusta ramka z ikoną, pierwsza w galerii.
pub fn new_tile(ui: &Ui, rect: Rect, source: ImageSource<'static>, name: &str) -> bool {
    let response = click(ui, rect, name, false);
    if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, HOVER);
    }
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    let line = Stroke::new(1.0, DASH);
    ui.painter()
        .extend(egui::Shape::dashed_line(&corners, line, 4.0, 3.0));
    icon(ui, source, rect.center() - vec2(0.0, 14.0), 30.0, INK);
    text_at(ui, rect.center() + vec2(0.0, 18.0), name, 15.0, INK);
    response.clicked()
}

/// Miniatura pracy. Bez obrazu pokazuje `text`.
pub fn work_tile(
    ui: &Ui,
    rect: Rect,
    key: impl Hash + Debug,
    name: &str,
    image: Option<egui::TextureId>,
    text: &str,
    current: bool,
) -> bool {
    let response = click_as(ui, rect, ("otwórz", key), name, current);
    ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
    if let Some(image) = image {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(image, rect, uv, Color32::WHITE);
    } else {
        text_at(ui, rect.center(), text, 15.0, SOFT);
    }
    let line = if current {
        Stroke::new(3.0, INK)
    } else if response.hovered() {
        Stroke::new(2.0, SOFT)
    } else {
        Stroke::new(1.0, LINE)
    };
    ui.painter()
        .rect_stroke(rect, 0.0, line, egui::StrokeKind::Outside);
    response.clicked()
}

/// Przycisk usuwania dosunięty do `right`. `progress` 0-1 pokazuje, ile już trwa przytrzymanie.
/// Zwraca, czy jest teraz wciśnięty.
pub fn hold_button(
    ui: &Ui,
    right: Pos2,
    key: impl Hash + Debug,
    source: ImageSource<'static>,
    text: &str,
    progress: f32,
) -> bool {
    let color = if progress > 0.0 { INK } else { SOFT };
    let galley = label(ui, text, 15.0, color);
    let size = vec2(8.0 + 22.0 + 6.0 + galley.size().x + 12.0, 44.0);
    let rect = Rect::from_min_size(right - vec2(size.x, size.y / 2.0), size);
    let response = click_as(ui, rect, ("usuń", key), "Usuń, przytrzymaj", false);
    if response.hovered() {
        ui.painter().rect_filled(rect, 8.0, HOVER);
    }
    if progress > 0.0 {
        let filled = Rect::from_min_size(rect.min, vec2(size.x * progress.min(1.0), size.y));
        ui.painter()
            .with_clip_rect(filled.intersect(ui.clip_rect()))
            .rect_filled(rect, 8.0, RED.gamma_multiply(0.35));
    }
    icon(
        ui,
        source,
        rect.left_center() + vec2(19.0, 0.0),
        22.0,
        color,
    );
    let at = rect.left_center() + vec2(36.0, -galley.size().y / 2.0);
    ui.painter().galley(at, galley, color);
    // Drżąca ręka może lekko zjechać z przycisku.
    let near = ui
        .input(|i| i.pointer.latest_pos())
        .is_some_and(|pos| rect.expand(20.0).contains(pos));
    response.is_pointer_button_down_on() && near
}

pub fn notice(ui: &Ui, center: Pos2, text: &str) {
    text_at(ui, center, text, 15.0, RED);
}

/// Pionowy suwak, wartość 0-1, najwięcej na górze.
pub fn slider(ui: &Ui, rect: Rect, value: &mut f32) {
    let track = rect.shrink2(vec2(rect.width() / 2.0 - 2.0, 14.0));
    let response = ui
        .interact(rect, Id::unique("Grubość"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    if let Some(pos) = response.interact_pointer_pos() {
        *value = ((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0);
    }
    let shown = f64::from(*value);
    response.widget_info(|| WidgetInfo::slider(true, shown, "Grubość"));

    ui.painter().rect_filled(track, 2.0, TRACK);
    let knob = pos2(track.center().x, track.bottom() - *value * track.height());
    ui.painter()
        .circle(knob, 12.0, Color32::WHITE, Stroke::new(2.0, INK));
}

/// Podgląd grubości w prawdziwym rozmiarze.
pub fn dot(ui: &Ui, center: Pos2, diameter: f32, fill: Color32) {
    ui.painter()
        .circle(center, diameter / 2.0, fill, Stroke::new(1.0, OUTLINE));
}

pub fn swatch(
    ui: &Ui,
    center: Pos2,
    name: &str,
    fill: Color32,
    selected: bool,
    rainbow: bool,
) -> bool {
    let rect = Rect::from_center_size(center, vec2(45.0, 60.0));
    let response = click(ui, rect, name, selected);
    let painter = ui.painter();
    if selected {
        painter.circle_stroke(center, 20.0, Stroke::new(2.5, INK));
    }
    if rainbow {
        painter.add(rainbow_ring(center, 10.0, 16.0));
        painter.circle_filled(center, 10.0, fill);
        painter.circle_stroke(center, 10.0, Stroke::new(1.5, Color32::WHITE));
        painter.circle_stroke(center, 15.5, Stroke::new(1.0, OUTLINE));
    } else {
        painter.circle(center, 16.0, fill, Stroke::new(1.0, OUTLINE));
    }
    response.clicked()
}

fn rainbow_ring(center: Pos2, inner: f32, outer: f32) -> Mesh {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let part = i as f32 / STEPS as f32;
        let direction = egui::Vec2::angled((part - 0.25) * std::f32::consts::TAU);
        let color = Hsv::color(part * 360.0, 1.0, 1.0);
        mesh.colored_vertex(center + direction * inner, color);
        mesh.colored_vertex(center + direction * outer, color);
        if i > 0 {
            let n = 2 * i;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    mesh
}

/// Siatka z kolorami w węzłach. `f` dostaje położenie 0-1 w poziomie i w pionie.
fn gradient(rect: Rect, columns: u32, rows: u32, f: impl Fn(f32, f32) -> Color32) -> Mesh {
    let mut mesh = Mesh::default();
    for row in 0..=rows {
        for column in 0..=columns {
            let (u, v) = (column as f32 / columns as f32, row as f32 / rows as f32);
            mesh.colored_vertex(rect.lerp_inside(vec2(u, v)), f(u, v));
            if row > 0 && column > 0 {
                let n = row * (columns + 1) + column;
                let up = n - columns - 1;
                mesh.add_triangle(up - 1, up, n);
                mesh.add_triangle(up - 1, n, n - 1);
            }
        }
    }
    mesh
}

/// Wybór własnego koloru. `corner` to prawy dolny róg panelu.
/// Zwraca zajęty prostokąt i czy kliknięto „Gotowe".
pub fn color_picker(ui: &Ui, corner: Pos2, hsv: &mut Hsv) -> (Rect, bool) {
    let size = vec2(320.0, 314.0);
    let rect = Rect::from_min_size(corner - size, size);
    let mut done = false;
    egui::Area::new(Id::unique("wybór koloru"))
        .fixed_pos(rect.min)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            ui.allocate_rect(rect, Sense::click());
            ui.painter().rect(
                rect,
                12.0,
                Color32::WHITE,
                Stroke::new(1.0, LINE),
                egui::StrokeKind::Outside,
            );
            let inner = rect.shrink(14.0);

            let shade = Rect::from_min_size(inner.min, vec2(inner.width(), 180.0));
            if let Some(at) = drag(ui, shade, "Odcień i jasność") {
                (hsv.saturation, hsv.value) = (at.x, 1.0 - at.y);
            }
            let hue = hsv.hue;
            ui.painter()
                .add(gradient(shade, 16, 16, |u, v| Hsv::color(hue, u, 1.0 - v)));
            let at = shade.lerp_inside(vec2(hsv.saturation, 1.0 - hsv.value));
            handle(ui, at, color(hsv.rgb()));

            let strip = Rect::from_min_size(
                shade.left_bottom() + vec2(0.0, 14.0),
                vec2(inner.width(), 32.0),
            );
            if let Some(at) = drag(ui, strip, "Barwa") {
                hsv.hue = at.x * 359.0;
            }
            ui.painter().add(gradient(strip, 48, 1, |u, _| {
                Hsv::color(u * 359.0, 1.0, 1.0)
            }));
            let at = strip.lerp_inside(vec2(hsv.hue / 359.0, 0.5));
            handle(ui, at, Hsv::color(hsv.hue, 1.0, 1.0));

            let button = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 44.0), inner.max);
            done = big_button(ui, button, "Gotowe");
        });
    (rect, done)
}

/// Położenie 0-1 w `rect`, gdy ktoś go właśnie przeciąga.
fn drag(ui: &Ui, rect: Rect, name: &str) -> Option<Pos2> {
    let pos = ui
        .interact(rect, Id::unique(name), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand)
        .interact_pointer_pos()?;
    let at = (pos - rect.min) / rect.size();
    Some(pos2(at.x.clamp(0.0, 1.0), at.y.clamp(0.0, 1.0)))
}

fn handle(ui: &Ui, center: Pos2, fill: Color32) {
    ui.painter()
        .circle(center, 11.0, fill, Stroke::new(3.0, Color32::WHITE));
    ui.painter()
        .circle_stroke(center, 13.0, Stroke::new(1.0, INK));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_daje_znane_kolory() {
        let rgb = |hue, saturation, value| {
            Hsv {
                hue,
                saturation,
                value,
            }
            .rgb()
        };
        assert_eq!(rgb(0.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(rgb(120.0, 1.0, 1.0), [0, 255, 0]);
        assert_eq!(rgb(240.0, 1.0, 1.0), [0, 0, 255]);
        assert_eq!(rgb(77.0, 0.0, 1.0), [255; 3]);
        assert_eq!(rgb(77.0, 0.6, 0.0), [0; 3]);
    }
}
