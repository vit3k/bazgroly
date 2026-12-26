mod autosave;
mod clipboard;
mod gallery;
mod paper;
mod pen;
mod picker;
mod screen;
mod widgets;

use std::sync::Arc;

use bazgroly::{Brush, DEFAULT_TOLERANCE, Drawing, HEIGHT, Rgb, Sample, Store, Tool, WIDTH};
use eframe::egui::{
    self, Color32, CursorIcon, Event, ImageSource, Key, KeyboardShortcut, Modifiers, Pos2, Rect,
    Stroke, StrokeKind, Ui, ViewportCommand, include_image, pos2, vec2,
};

use autosave::Autosave;
use gallery::{Action, Gallery};
use paper::{PaperTexture, View};
use pen::{PenEvent, PenInput, Phase};
use picker::{Picker, Progress};
use screen::Cover;
use widgets::{Hsv, Side};

/// Rozmiar okna, dla którego podano wymiary w makiecie.
const DESIGN: egui::Vec2 = vec2(1280.0, 800.0);

/// Najmniejsza szerokość kolumny narzędzi. Tyle samo zostaje z prawej, żeby kartka była na środku.
const TOOLS: f32 = 76.0;
const TOP_BAR: f32 = 52.0;
const COLOR_BAR: f32 = 62.0;

const SAVE_FAILED: &str = "Nie udało się zapisać rysunku";

const COLORS: [(&str, Rgb); 24] = [
    ("czarny", [0x1d, 0x1d, 0x1f]),
    ("szary", [0x7b, 0x7f, 0x86]),
    ("jasnoszary", [0xc9, 0xcc, 0xd1]),
    ("biały", [0xff, 0xff, 0xff]),
    ("brązowy", [0x6b, 0x3f, 0x24]),
    ("jasnobrązowy", [0xa8, 0x70, 0x3f]),
    ("beżowy", [0xf2, 0xc9, 0xa1]),
    ("bordowy", [0x8e, 0x1b, 0x2c]),
    ("czerwony", [0xe3, 0x26, 0x2e]),
    ("koralowy", [0xff, 0x6b, 0x5e]),
    ("pomarańczowy", [0xff, 0x8a, 0x1f]),
    ("miodowy", [0xff, 0xb5, 0x2e]),
    ("żółty", [0xff, 0xe0, 0x3a]),
    ("limonkowy", [0xc5, 0xe0, 0x63]),
    ("jasnozielony", [0x5f, 0xbf, 0x3a]),
    ("zielony", [0x1f, 0x8a, 0x3b]),
    ("ciemnozielony", [0x0f, 0x5a, 0x3c]),
    ("turkusowy", [0x1f, 0xb5, 0xa8]),
    ("błękitny", [0x5c, 0xc8, 0xf5]),
    ("niebieski", [0x1f, 0x74, 0xe0]),
    ("granatowy", [0x1b, 0x2f, 0x7d]),
    ("fioletowy", [0x7b, 0x3f, 0xc4]),
    ("liliowy", [0xc0, 0x8b, 0xe8]),
    ("różowy", [0xf4, 0x5f, 0xb0]),
];
/// Pozycja własnego koloru, za paletą.
const OWN: usize = COLORS.len();
const BLUE: usize = 19;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Draw(Tool),
    Fill,
}

struct App {
    drawing: Drawing,
    autosave: Autosave,
    /// Pas ekranu zajęty przez kamerę, w punktach okna.
    notch: f32,
    /// Otwarta galeria zasłania kartkę.
    gallery: Option<Gallery>,
    /// Trwające wybieranie albo wczytywanie zdjęcia.
    photo: Option<Picker>,
    /// Dlaczego zdjęcia nie ma na kartce.
    photo_error: Option<&'static str>,
    /// Powstaje w pierwszej klatce, bo wcześniej egui nie zna limitu rozmiaru tekstury.
    texture: Option<PaperTexture>,
    pen: PenInput,
    view: View,
    mode: Mode,
    /// Indeks w `COLORS` albo `OWN`.
    color: usize,
    own_color: Hsv,
    /// Położenie suwaka 0-1.
    size: f32,
    /// Miejsce otwartego panelu własnego koloru. Tam pióro nie rysuje.
    color_panel: Option<Rect>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, cover: Option<Cover>) -> Self {
        let ctx = &cc.egui_ctx;
        egui_extras::install_image_loaders(ctx);
        ctx.set_theme(egui::Theme::Light);
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            // Pióro w ręce dziecka drży i długo stoi na przycisku, a to nadal ma być kliknięcie.
            o.input_options.max_click_dist = 40.0;
            o.input_options.max_click_duration = f64::INFINITY;
        });
        install_font(ctx);
        if let Some(cover) = &cover {
            cover.hide_menu();
            // Od pierwszej klatki, żeby interfejs nie powiększał się na oczach dziecka.
            if let Some(size) = cover.size() {
                ctx.set_zoom_factor(zoom_for(size));
            }
        }
        let (autosave, drawing) = Autosave::start(store(), ctx);
        Self {
            drawing,
            autosave,
            notch: cover.map_or(0.0, |cover| cover.notch),
            gallery: None,
            photo: None,
            photo_error: None,
            texture: None,
            pen: PenInput::new(ctx),
            view: View::fit(Rect::ZERO),
            mode: Mode::Draw(Tool::Paintbrush),
            color: BLUE,
            own_color: Hsv {
                hue: 165.0,
                saturation: 0.55,
                value: 0.75,
            },
            size: 0.35,
            color_panel: None,
        }
    }

    fn rgb(&self) -> Rgb {
        COLORS
            .get(self.color)
            .map_or_else(|| self.own_color.rgb(), |c| c.1)
    }

    /// Średnica pędzla w pikselach kartki. Kwadrat daje dokładniejszy wybór cienkich kresek.
    fn brush_size(&self) -> f32 {
        8.0 + self.size * self.size * 152.0
    }

    /// `event.pos` jest już w punktach egui.
    fn handle_pen(&mut self, event: PenEvent) {
        let at = self.view.to_paper(event.pos);
        let sample = Sample {
            x: at.x,
            y: at.y,
            pressure: event.pressure,
            time: event.time,
        };
        match event.phase {
            Phase::Down => {
                let on_panel = self.color_panel.is_some_and(|r| r.contains(event.pos));
                if on_panel || !self.view.rect().contains(event.pos) {
                    return;
                }
                self.color_panel = None;
                self.photo_error = None;
                let color = self.rgb();
                match self.mode {
                    Mode::Draw(tool) => {
                        let size = self.brush_size();
                        self.drawing
                            .begin_stroke(Brush { tool, color, size }, sample);
                    }
                    Mode::Fill => {
                        let x = (at.x as usize).min(WIDTH - 1);
                        let y = (at.y as usize).min(HEIGHT - 1);
                        self.drawing.fill(x, y, color, DEFAULT_TOLERANCE);
                    }
                }
            }
            Phase::Move => self.drawing.extend_stroke(sample),
            Phase::Up => self.drawing.end_stroke(),
        }
    }

    /// Zwraca `false`, gdy rysunek musiał zostać, bo nie dało się go zapisać.
    fn new_page(&mut self) -> bool {
        self.forget_photo();
        self.drawing.end_stroke();
        let page = self.autosave.new_page(&self.drawing);
        let changed = page.is_some();
        if let Some(page) = page {
            self.drawing = page;
        }
        changed
    }

    /// Bez pytania, bo rysunek jest zapisany. Gdy zapis się nie uda, aplikacja zostaje
    /// z komunikatem, a zamknąć ją można przez Cmd+Q.
    fn exit(&mut self, ui: &Ui) {
        self.drawing.end_stroke();
        if self.autosave.settle(&self.drawing) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn open_gallery(&mut self, ui: &Ui) {
        self.forget_photo();
        self.color_panel = None;
        self.drawing.end_stroke();
        self.autosave.settle(&self.drawing);
        self.gallery = Some(Gallery::open(self.autosave.store(), ui.ctx()));
    }

    /// Zdjęcie wybrane dla tej kartki nie może trafić na inną.
    fn forget_photo(&mut self) {
        self.photo = None;
        self.photo_error = None;
    }

    /// Zdjęcie ze schowka na kartkę.
    fn paste(&mut self, ui: &Ui) {
        if self.photo.is_some() {
            return;
        }
        self.color_panel = None;
        self.photo_error = None;
        match clipboard::photo() {
            Some(source) => self.photo = Some(Picker::paste(source, ui.ctx())),
            None => self.photo_error = Some("W schowku nie ma zdjęcia"),
        }
    }

    fn paste_shortcut(&mut self, ui: &Ui) {
        // egui zamienia Cmd+V na własne zdarzenie, a Ctrl+V na Macu zostawia jako klawisz.
        let pressed = ui.input_mut(|i| {
            let event = |e: &Event| matches!(e, Event::Paste(_) | Event::PasteImage(_));
            i.events.iter().any(event)
                || i.consume_shortcut(&KeyboardShortcut::new(Modifiers::CTRL, Key::V))
        });
        if pressed {
            self.paste(ui);
        }
    }

    /// Kładzie wczytane zdjęcie na kartce. Zwraca, czy okno wyboru jest otwarte.
    fn receive_photo(&mut self) -> bool {
        // Nie przerywamy kreski w połowie.
        if self.drawing.is_drawing() {
            return false;
        }
        match self.photo.as_mut().map(Picker::progress) {
            None | Some(Progress::Loading) => return false,
            Some(Progress::Choosing) => return true,
            Some(Progress::Cancelled) => {}
            Some(Progress::Loaded(Ok(photo))) => {
                self.drawing.set_background(Some(Arc::new(photo)));
            }
            Some(Progress::Loaded(Err(error))) => {
                eprintln!("Nie udało się wczytać zdjęcia: {error}");
                self.photo_error = Some("Nie udało się wczytać zdjęcia");
            }
        }
        self.photo = None;
        false
    }

    fn show_gallery(&mut self, ui: &mut Ui, area: Rect) {
        let Some(gallery) = &mut self.gallery else {
            return;
        };
        let current = self.autosave.current();
        let notice = self.autosave.failed().then_some(SAVE_FAILED);
        match gallery.show(ui, area, current, notice) {
            None => {}
            Some(Action::Back) => self.gallery = None,
            Some(Action::New) => {
                if self.new_page() {
                    self.gallery = None;
                }
            }
            // Ta sama praca zachowuje historię cofania.
            Some(Action::Open(id)) if current == Some(&id) => self.gallery = None,
            Some(Action::Open(id)) => match self.autosave.open(&self.drawing, &id) {
                Ok(drawing) => {
                    self.drawing = drawing;
                    self.gallery = None;
                }
                Err(error) => {
                    eprintln!("Nie udało się otworzyć rysunku: {error}");
                    gallery.message = Some("Nie udało się otworzyć rysunku");
                }
            },
            Some(Action::Delete(id)) => {
                let result = self.autosave.delete(&id);
                gallery.refresh(self.autosave.store());
                match result {
                    Ok(Some(page)) => self.drawing = page,
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("Nie udało się usunąć rysunku: {error}");
                        gallery.message = Some("Nie udało się usunąć rysunku");
                    }
                }
            }
        }
    }

    fn top_bar(&mut self, ui: &Ui, frame: &eframe::Frame, area: Rect) {
        let right = pos2(area.right() - 12.0, area.top() + TOP_BAR / 2.0);
        let (exit_rect, exit) = widgets::bar_button(
            ui,
            right,
            Side::Right,
            include_image!("../assets/icons/exit.svg"),
            "Wyjście",
            true,
        );
        if exit {
            self.exit(ui);
        }
        let (redo_rect, redo) = widgets::bar_button(
            ui,
            pos2(exit_rect.left() - 20.0, right.y),
            Side::Right,
            include_image!("../assets/icons/redo.svg"),
            "Ponów",
            self.drawing.can_redo(),
        );
        let (_, undo) = widgets::bar_button(
            ui,
            pos2(redo_rect.left() - 4.0, right.y),
            Side::Right,
            include_image!("../assets/icons/undo.svg"),
            "Cofnij",
            self.drawing.can_undo(),
        );
        let (gallery_rect, gallery) = widgets::bar_button(
            ui,
            pos2(area.left() + 12.0, right.y),
            Side::Left,
            include_image!("../assets/icons/gallery.svg"),
            "Galeria",
            true,
        );
        if gallery {
            self.open_gallery(ui);
        }
        let (new_page_rect, new_page) = widgets::bar_button(
            ui,
            pos2(gallery_rect.right() + 4.0, right.y),
            Side::Left,
            include_image!("../assets/icons/fresh.svg"),
            "Nowa kartka",
            true,
        );
        if new_page {
            self.new_page();
        }
        let (photo_rect, photo) = widgets::bar_button(
            ui,
            pos2(new_page_rect.right() + 4.0, right.y),
            Side::Left,
            include_image!("../assets/icons/photo.svg"),
            "Zdjęcie",
            self.photo.is_none(),
        );
        if photo {
            self.color_panel = None;
            self.photo_error = None;
            self.photo = Some(Picker::open(frame, ui.ctx()));
        }
        let (_, paste) = widgets::bar_button(
            ui,
            pos2(photo_rect.right() + 4.0, right.y),
            Side::Left,
            include_image!("../assets/icons/paste.svg"),
            "Wklej",
            self.photo.is_none() && cfg!(target_os = "macos"),
        );
        if paste {
            self.paste(ui);
        }
        let center = pos2(area.center().x + 65.0, right.y);
        if self.autosave.failed() {
            widgets::notice(ui, center, SAVE_FAILED);
        } else if let Some(text) = self.photo_error {
            widgets::notice(ui, center, text);
        } else if self.photo.as_ref().is_some_and(Picker::is_loading) {
            widgets::text_at(ui, center, "Wczytuję zdjęcie…", 15.0, widgets::SOFT);
        }
        // Na Macu działa i Cmd, i Ctrl. Skrót z Shiftem pierwszy, bo krótszy też by do niego pasował.
        let pressed = |shift| {
            ui.input_mut(|i| {
                [Modifiers::COMMAND, Modifiers::CTRL]
                    .into_iter()
                    .any(|m| i.consume_shortcut(&KeyboardShortcut::new(m | shift, Key::Z)))
            })
        };
        if pressed(Modifiers::SHIFT) || redo {
            self.drawing.redo();
        } else if pressed(Modifiers::NONE) || undo {
            self.drawing.undo();
        }
    }

    fn tools(&mut self, ui: &Ui, area: Rect) {
        let tools: [(Mode, &str, ImageSource<'static>); 4] = [
            (
                Mode::Draw(Tool::Paintbrush),
                "Pędzel",
                include_image!("../assets/icons/brush.svg"),
            ),
            (
                Mode::Draw(Tool::Crayon),
                "Kredka",
                include_image!("../assets/icons/crayon.svg"),
            ),
            (
                Mode::Draw(Tool::Eraser),
                "Gumka",
                include_image!("../assets/icons/eraser.svg"),
            ),
            (
                Mode::Fill,
                "Wypełnij",
                include_image!("../assets/icons/fill.svg"),
            ),
        ];
        // Tuż przy kartce, także na szerokim ekranie.
        let center = self.view.rect().left() - 44.0;
        let mut top = area.top() + TOP_BAR;
        for (mode, name, icon) in tools {
            let rect = Rect::from_min_size(pos2(center - 32.0, top), vec2(64.0, 64.0));
            if widgets::tool_button(ui, rect, icon, name, self.mode == mode) {
                self.mode = mode;
            }
            top += 70.0;
        }

        let diameter = self.brush_size() * self.view.scale;
        widgets::dot(
            ui,
            pos2(center, top + 42.0),
            diameter,
            widgets::color(self.rgb()),
        );
        let slider = Rect::from_min_max(
            pos2(center - 24.0, top + 78.0),
            pos2(
                center + 24.0,
                (area.bottom() - 72.0).min(top + 78.0 + 240.0),
            ),
        );
        widgets::slider(ui, slider, &mut self.size);
    }

    fn paper(&mut self, ui: &Ui) {
        let texture = self
            .texture
            .get_or_insert_with(|| PaperTexture::new(ui.ctx()));
        texture.update(&mut self.drawing);
        let rect = self.view.rect();
        texture.paint(ui.painter(), rect);
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, widgets::LINE),
            StrokeKind::Outside,
        );
    }

    /// Kółko w rozmiarze pędzla zamiast kursora systemowego.
    fn cursor(&self, ui: &Ui) {
        let Some(pos) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let covered = self.color_panel.is_some_and(|r| r.contains(pos));
        if covered || !self.view.rect().contains(pos) {
            return;
        }
        ui.ctx().set_cursor_icon(CursorIcon::None);
        let diameter = match self.mode {
            Mode::Draw(_) => (self.brush_size() * self.view.scale).max(6.0),
            Mode::Fill => 14.0,
        };
        let painter = ui.painter().with_clip_rect(self.view.rect());
        painter.circle_stroke(pos, diameter / 2.0, Stroke::new(1.0, Color32::WHITE));
        painter.circle_stroke(pos, diameter / 2.0 + 1.0, Stroke::new(1.0, widgets::INK));
    }

    /// Ekran rysowania.
    fn page(&mut self, ui: &Ui, frame: &eframe::Frame, area: Rect) {
        self.view = View::fit(Rect::from_min_max(
            area.min + vec2(TOOLS, TOP_BAR),
            area.max - vec2(TOOLS, COLOR_BAR),
        ));
        self.paste_shortcut(ui);
        self.top_bar(ui, frame, area);
        self.tools(ui, area);
        color_bar(
            ui,
            area,
            &mut self.mode,
            &mut self.color,
            &mut self.own_color,
            &mut self.color_panel,
        );
        self.paper(ui);
        self.cursor(ui);
    }
}

/// Pasek kolorów i panel własnego koloru. Nie jest metodą `App`, żeby dało się go
/// sprawdzić bez okna.
fn color_bar(
    ui: &Ui,
    area: Rect,
    mode: &mut Mode,
    color: &mut usize,
    own_color: &mut Hsv,
    color_panel: &mut Option<Rect>,
) {
    const STEP: f32 = 45.0;
    let first = area.center().x - OWN as f32 * STEP / 2.0;
    let mut chosen = false;
    for i in 0..=OWN {
        let (name, rgb) = COLORS
            .get(i)
            .copied()
            .unwrap_or(("własny kolor", own_color.rgb()));
        let center = pos2(first + i as f32 * STEP, area.bottom() - COLOR_BAR / 2.0);
        let fill = widgets::color(rgb);
        if widgets::swatch(ui, center, name, fill, *color == i, i == OWN) {
            *color = i;
            // Właściwe miejsce wyliczy widgets::color_panel w tej samej klatce.
            *color_panel = (i == OWN).then_some(Rect::NOTHING);
            chosen = true;
        }
    }
    if color_panel.is_some() {
        let corner = area.max - vec2(20.0, 76.0);
        let before = *own_color;
        let (rect, done) = widgets::color_panel(ui, corner, own_color);
        *color_panel = (!done).then_some(rect);
        chosen |= *own_color != before;
    }
    // Gumka nie ma koloru, więc wybranie go znaczy, że dziecko chce malować.
    if chosen && *mode == Mode::Draw(Tool::Eraser) {
        *mode = Mode::Draw(Tool::Paintbrush);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Pióro podaje punkty okna, a egui dzieli je przez swoją skalę.
        let zoom = ctx.zoom_factor();
        let gallery = self.gallery.is_some();
        // Kliknięcia w oknie wyboru pliku też tu przychodzą.
        let choosing = self.receive_photo();
        for event in self.pen.take(&ctx) {
            if gallery || choosing {
                continue;
            }
            let pos: Pos2 = event.pos / zoom;
            self.handle_pen(PenEvent { pos, ..event });
        }

        let screen = ctx.content_rect();
        ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
        let area = screen.with_min_y(screen.top() + self.notch / zoom);
        ui.painter().rect_filled(area, 0.0, widgets::BACKGROUND);
        if gallery {
            self.show_gallery(ui, area);
        } else {
            self.page(ui, frame, area);
        }
        self.autosave.update(&self.drawing, &ctx);

        // Cały interfejs rośnie razem z oknem.
        let wanted = zoom_for(area.size() * zoom);
        if (wanted - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(wanted);
        }
    }

    /// Wywoływane przy zamknięciu okna i przy Cmd+Q.
    fn on_exit(&mut self) {
        self.drawing.end_stroke();
        self.autosave.finish(&self.drawing);
    }
}

/// Skala interfejsu dla okna o podanym rozmiarze w punktach.
fn zoom_for(window: egui::Vec2) -> f32 {
    (window / DESIGN).min_elem().clamp(0.25, 5.0)
}

/// Katalog prac. `BAZGROLY_KATALOG` pozwala testować bez ruszania prawdziwych rysunków.
fn store() -> Option<Store> {
    let folder = std::env::var_os("BAZGROLY_KATALOG")
        .map(std::path::PathBuf::from)
        .or_else(|| Some(dirs::picture_dir()?.join("Bazgroly")))?;
    Some(Store::new(folder))
}

/// Krój systemowy Maca, taki jak w zaakceptowanej makiecie. Bez niego zostaje krój wbudowany w egui.
fn install_font(ctx: &egui::Context) {
    let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNS.ttf") else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    let name = "systemowy".to_owned();
    fonts
        .font_data
        .insert(name.clone(), egui::FontData::from_owned(bytes).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, name);
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(DESIGN)
        .with_min_inner_size(DESIGN / 2.0)
        // Pusta ikona zostawia tę z paczki, zamiast logo egui.
        .with_icon(egui::IconData::default());
    let mut cover = None;
    // `BAZGROLY_OKNO` uruchamia zwykłe okno, do pracy nad kodem.
    if std::env::var_os("BAZGROLY_OKNO").is_none() {
        cover = Cover::find();
    }
    if let Some(cover) = &cover {
        viewport = cover.viewport(viewport);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Bazgroły",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc, cover)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1280.0, 800.0));
    /// Kółko własnego koloru na końcu paska.
    const OWN_SWATCH: Pos2 = pos2(1180.0, 769.0);
    /// Punkt na polu odcieni otwartego panelu.
    const SHADE: Pos2 = pos2(1000.0, 450.0);
    /// Punkt na pasku barw otwartego panelu.
    const HUE: Pos2 = pos2(1000.0, 634.0);

    /// Pasek kolorów bez okna, obsługiwany udawaną myszą.
    struct Bar {
        ctx: egui::Context,
        mode: Mode,
        color: usize,
        own_color: Hsv,
        color_panel: Option<Rect>,
    }

    impl Bar {
        /// Z otwartym panelem i narzędziem wybranym dopiero potem.
        fn with_open_panel(mode: Mode) -> Self {
            let mut bar = Self {
                ctx: egui::Context::default(),
                mode: Mode::Draw(Tool::Paintbrush),
                color: BLUE,
                own_color: Hsv {
                    hue: 165.0,
                    saturation: 0.55,
                    value: 0.75,
                },
                color_panel: None,
            };
            bar.frame(vec![]);
            bar.click(OWN_SWATCH);
            assert_eq!(bar.color, OWN);
            for pos in [SHADE, HUE] {
                assert!(bar.color_panel.is_some_and(|r| r.contains(pos)));
            }
            bar.mode = mode;
            bar
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = egui::RawInput {
                screen_rect: Some(AREA),
                events,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            ctx.run_ui(input, |ui| {
                color_bar(
                    ui,
                    AREA,
                    &mut self.mode,
                    &mut self.color,
                    &mut self.own_color,
                    &mut self.color_panel,
                );
            })
            .drop_without_applying_deltas();
        }

        fn click(&mut self, pos: Pos2) {
            let button = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
        }
    }

    #[test]
    fn zmiana_wlasnego_koloru_wylacza_gumke() {
        for pos in [SHADE, HUE] {
            let mut bar = Bar::with_open_panel(Mode::Draw(Tool::Eraser));
            let before = bar.own_color;
            bar.click(pos);
            assert_ne!(bar.own_color, before);
            assert_eq!(bar.mode, Mode::Draw(Tool::Paintbrush));
        }
    }

    #[test]
    fn gumka_zostaje_gdy_kolor_sie_nie_zmienil() {
        let mut bar = Bar::with_open_panel(Mode::Draw(Tool::Eraser));
        let before = bar.own_color;
        bar.frame(vec![]);
        // Biały brzeg panelu.
        bar.click(pos2(945.0, 415.0));
        assert_eq!(bar.own_color, before);
        assert!(bar.color_panel.is_some());
        assert_eq!(bar.mode, Mode::Draw(Tool::Eraser));
    }

    #[test]
    fn zmiana_wlasnego_koloru_nie_rusza_innych_narzedzi() {
        for mode in [
            Mode::Draw(Tool::Paintbrush),
            Mode::Draw(Tool::Crayon),
            Mode::Fill,
        ] {
            let mut bar = Bar::with_open_panel(mode);
            let before = bar.own_color;
            bar.click(SHADE);
            assert_ne!(bar.own_color, before);
            assert_eq!(bar.mode, mode);
        }
    }
}
