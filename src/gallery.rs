//! Ekran galerii według docs/makieta.html.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

use bazgroly::{Bitmap, HEIGHT, Store, WIDTH, Work, WorkId};
use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::scroll_area::{DragScroll, ScrollSource};
use eframe::egui::{
    Color32, ColorImage, Context, Rect, ScrollArea, Sense, TextureHandle, TextureOptions, Ui,
    UiBuilder, include_image, pos2, vec2,
};

use crate::widgets;

const HEADER: f32 = 76.0;
const MARGIN: f32 = 32.0;
const COLUMNS: usize = 3;
const COLUMN_GAP: f32 = 24.0;
/// Data i przycisk pod miniaturą.
const CAPTION: f32 = 52.0;
const ROW_GAP: f32 = 20.0;
/// Tyle sekund trzeba trzymać, żeby usunąć.
const HOLD: f64 = 1.2;

pub enum Action {
    Back,
    New,
    Open(WorkId),
    Delete(WorkId),
}

enum Thumbnail {
    Ready(TextureHandle),
    Broken,
}

pub struct Gallery {
    works: Vec<Work>,
    thumbnails: HashMap<WorkId, Thumbnail>,
    /// Czytamy po jednej, zawsze pierwszą widoczną.
    loading: bool,
    wanted: Sender<WorkId>,
    loaded: Receiver<(WorkId, Option<Bitmap>)>,
    /// Trzymany przycisk usuwania i chwila wciśnięcia.
    hold: Option<(WorkId, f64)>,
    /// Praca, której przycisk puszczono za wcześnie.
    hint: Option<WorkId>,
    pub message: Option<&'static str>,
}

impl Gallery {
    pub fn open(store: Option<&Store>, ctx: &Context) -> Self {
        let (wanted, inbox) = channel::<WorkId>();
        let (outbox, loaded) = channel();
        if let Some(store) = store.cloned() {
            let ctx = ctx.clone();
            // Kończy się po zamknięciu galerii, razem z `wanted`.
            std::thread::spawn(move || {
                for id in inbox {
                    let thumbnail = store.thumbnail(&id).ok();
                    if outbox.send((id, thumbnail)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self {
            works: store.map(Store::works).unwrap_or_default(),
            thumbnails: HashMap::new(),
            loading: false,
            wanted,
            loaded,
            hold: None,
            hint: None,
            message: None,
        }
    }

    pub fn refresh(&mut self, store: Option<&Store>) {
        self.works = store.map(Store::works).unwrap_or_default();
        self.message = None;
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        current: Option<&WorkId>,
        notice: Option<&str>,
    ) -> Option<Action> {
        while let Ok((id, bitmap)) = self.loaded.try_recv() {
            self.loading = false;
            let thumbnail = bitmap.map_or(Thumbnail::Broken, |bitmap| {
                Thumbnail::Ready(texture(ui.ctx(), &bitmap))
            });
            self.thumbnails.insert(id, thumbnail);
        }

        let mut action = None;
        let middle = area.top() + HEADER / 2.0;
        let title = pos2(area.left() + MARGIN, middle);
        widgets::text_from(ui, title, "Galeria", 26.0, 600.0, widgets::INK);
        let back = Rect::from_min_size(
            pos2(area.right() - MARGIN - 180.0, middle - 22.0),
            vec2(180.0, 44.0),
        );
        if widgets::big_button(ui, back, "Wróć do rysowania") {
            action = Some(Action::Back);
        }
        if let Some(text) = notice.or(self.message) {
            widgets::notice(ui, pos2(area.center().x, middle), text);
        }

        let list = Rect::from_min_max(pos2(area.left(), area.top() + HEADER), area.max);
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ScrollArea::vertical()
                .auto_shrink(false)
                // Pióro jest dla systemu myszą, a przewijać ma się nim jak palcem.
                .scroll_source(ScrollSource {
                    drag: DragScroll::Always,
                    ..Default::default()
                })
                .show(ui, |ui| {
                    if let Some(chosen) = self.tiles(ui, list.width(), current) {
                        action = Some(chosen);
                    }
                });
        });
        action
    }

    fn tiles(&mut self, ui: &mut Ui, width: f32, current: Option<&WorkId>) -> Option<Action> {
        let columns = COLUMNS as f32;
        let tile = (width - 2.0 * MARGIN - (columns - 1.0) * COLUMN_GAP) / columns;
        let picture = vec2(tile, tile * HEIGHT as f32 / WIDTH as f32);
        let step = vec2(tile + COLUMN_GAP, picture.y + CAPTION + ROW_GAP);
        let rows = (self.works.len() + 1).div_ceil(COLUMNS) as f32;
        let size = vec2(width, 6.0 + rows * step.y - ROW_GAP + MARGIN);
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        let place = |i: usize| {
            let cell = vec2((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            Rect::from_min_size(all.min + vec2(MARGIN, 6.0) + cell * step, picture)
        };

        let mut action = None;
        let fresh = include_image!("../assets/icons/fresh.svg");
        if widgets::new_tile(ui, place(0), fresh, "Nowa kartka") {
            action = Some(Action::New);
        }

        let now = ui.input(|i| i.time);
        let today = Local::now().date_naive();
        let mut held = None;
        let mut wanted = None;
        for (i, work) in self.works.iter().enumerate() {
            let rect = place(i + 1);
            let caption = rect.with_max_y(rect.bottom() + CAPTION);
            if !ui.is_rect_visible(caption) {
                continue;
            }
            let id = &work.id;
            let day = day(work.modified.date_naive(), today);
            let (image, text) = match self.thumbnails.get(id) {
                Some(Thumbnail::Ready(texture)) => (Some(texture.id()), ""),
                Some(Thumbnail::Broken) => (None, "Tego rysunku nie da się otworzyć"),
                None => {
                    wanted = wanted.or(Some(id));
                    (None, "")
                }
            };
            let name = format!("Otwórz rysunek, {day}");
            let broken = matches!(self.thumbnails.get(id), Some(Thumbnail::Broken));
            if widgets::work_tile(ui, rect, id, &name, image, text, current == Some(id)) && !broken
            {
                action = Some(Action::Open(id.clone()));
            }

            let line = rect.bottom() + 6.0 + 23.0;
            let left = pos2(rect.left(), line);
            widgets::text_from(ui, left, &day, 15.0, 500.0, widgets::SOFT);
            let since = self.hold.as_ref().filter(|(held, _)| held == id);
            let progress = since.map_or(0.0, |(_, since)| (now - since) / HOLD);
            let label = if since.is_some() {
                "Trzymaj…"
            } else if self.hint.as_ref() == Some(id) {
                "Przytrzymaj"
            } else {
                "Usuń"
            };
            let trash = include_image!("../assets/icons/trash.svg");
            let right = pos2(rect.right(), line);
            if widgets::hold_button(ui, right, id, trash, label, progress as f32) {
                held = Some((id.clone(), since.map_or(now, |(_, since)| *since)));
            }
        }

        if !self.loading
            && let Some(id) = wanted
        {
            self.loading = self.wanted.send(id.clone()).is_ok();
        }
        self.hold(ui, held, now).or(action)
    }

    /// Zwraca usunięcie, gdy przycisk trzymano dość długo.
    fn hold(&mut self, ui: &Ui, held: Option<(WorkId, f64)>, now: f64) -> Option<Action> {
        match (&held, self.hold.take()) {
            (None, Some((id, _))) => self.hint = Some(id),
            (Some(_), None) => self.hint = None,
            _ => {}
        }
        let (id, since) = held?;
        if now - since >= HOLD {
            return Some(Action::Delete(id));
        }
        ui.ctx().request_repaint();
        self.hold = Some((id, since));
        None
    }
}

fn texture(ctx: &Context, bitmap: &Bitmap) -> TextureHandle {
    let pixels = bitmap.pixels().iter();
    let image = ColorImage::new(
        [bitmap.width(), bitmap.height()],
        pixels
            .map(|&[r, g, b, _]| Color32::from_rgb(r, g, b))
            .collect(),
    );
    ctx.load_texture("miniatura", image, TextureOptions::LINEAR)
}

fn day(date: NaiveDate, today: NaiveDate) -> String {
    const MONTHS: [&str; 12] = [
        "stycznia",
        "lutego",
        "marca",
        "kwietnia",
        "maja",
        "czerwca",
        "lipca",
        "sierpnia",
        "września",
        "października",
        "listopada",
        "grudnia",
    ];
    if date == today {
        return "dzisiaj".to_owned();
    }
    if Some(date) == today.pred_opt() {
        return "wczoraj".to_owned();
    }
    let text = format!("{} {}", date.day(), MONTHS[date.month0() as usize]);
    if date.year() == today.year() {
        text
    } else {
        format!("{text} {}", date.year())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daty_sa_czytelne_dla_dziecka() {
        let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let today = date(2027, 1, 1);
        assert_eq!(day(today, today), "dzisiaj");
        assert_eq!(day(date(2026, 12, 31), today), "wczoraj");
        assert_eq!(day(date(2027, 5, 3), date(2027, 5, 9)), "3 maja");
        assert_eq!(day(date(2026, 12, 26), today), "26 grudnia 2026");
    }
}
