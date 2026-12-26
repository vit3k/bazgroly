//! Test nacisku tabletu na macOS (zadanie 1). Uruchomienie: `cargo run --example nacisk`.
//!
//! Każde zdarzenie trafia też do `target/nacisk.csv`, żeby dało się je obejrzeć po teście.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Ten test działa tylko na macOS.");
}

#[cfg(target_os = "macos")]
fn main() -> eframe::Result {
    macos::run()
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::collections::{HashSet, VecDeque};
    use std::fs::File;
    use std::io::{BufWriter, Write};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2};
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventSubtype, NSEventType};

    const LOG_LEN: usize = 24;
    const MOUSE_PRESSURE: f32 = 0.5;
    const MIN_WIDTH: f32 = 1.0;
    const MAX_WIDTH: f32 = 40.0;
    const CSV_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/nacisk.csv");

    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Down,
        Drag,
        Up,
        Move,
        TabletPoint,
        Proximity,
    }

    impl Kind {
        fn label(self) -> &'static str {
            match self {
                Kind::Down => "Down",
                Kind::Drag => "Drag",
                Kind::Up => "Up",
                Kind::Move => "Move",
                Kind::TabletPoint => "TabletPoint",
                Kind::Proximity => "Proximity",
            }
        }
    }

    #[derive(Clone, Copy)]
    struct Sample {
        time: f64,
        kind: Kind,
        /// `None` dla zdarzeń, które nie są zdarzeniami myszy: tam `subtype` nie obowiązuje.
        subtype: Option<NSEventSubtype>,
        /// Surowa wartość z systemu. Gładzik z Force Touch też ją podaje, więc sama nie oznacza pióra.
        pressure: f32,
        /// Punkty okna, początek w lewym górnym rogu.
        pos: Pos2,
    }

    impl Sample {
        fn is_pen(&self) -> bool {
            self.subtype == Some(NSEventSubtype::TabletPoint)
        }

        fn subtype_label(&self) -> &'static str {
            match self.subtype {
                None => "-",
                Some(NSEventSubtype::MouseEvent) => "mysz",
                Some(NSEventSubtype::TabletPoint) => "pióro",
                Some(NSEventSubtype::TabletProximity) => "zbliżenie",
                Some(NSEventSubtype::Touch) => "gładzik",
                Some(_) => "inny",
            }
        }
    }

    type Queue = Rc<RefCell<Vec<Sample>>>;

    /// Zbiera próbki tak długo, jak istnieje.
    struct PenMonitor {
        token: Retained<AnyObject>,
        queue: Queue,
    }

    impl PenMonitor {
        fn new(ctx: egui::Context) -> Self {
            let mtm = MainThreadMarker::new().expect("monitor działa na głównym wątku");
            let queue = Queue::default();
            let sink = queue.clone();

            let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                // SAFETY: AppKit przekazuje poprawne zdarzenie na czas wywołania.
                if let Some(sample) = read_sample(unsafe { event.as_ref() }, mtm) {
                    sink.borrow_mut().push(sample);
                    ctx.request_repaint();
                }
                // Zwrócenie zdarzenia przepuszcza je dalej, do egui.
                event.as_ptr()
            });

            let mask = NSEventMask::LeftMouseDown
                | NSEventMask::LeftMouseDragged
                | NSEventMask::LeftMouseUp
                | NSEventMask::MouseMoved
                | NSEventMask::TabletPoint
                | NSEventMask::TabletProximity;
            // SAFETY: blok zawsze zwraca otrzymane, poprawne zdarzenie.
            let token =
                unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) }
                    .expect("nie udało się założyć monitora NSEvent");
            NSEvent::setMouseCoalescingEnabled(false);

            Self { token, queue }
        }

        fn take(&self) -> Vec<Sample> {
            self.queue.take()
        }
    }

    impl Drop for PenMonitor {
        fn drop(&mut self) {
            // SAFETY: token pochodzi z addLocalMonitorForEventsMatchingMask.
            unsafe { NSEvent::removeMonitor(&self.token) };
        }
    }

    fn read_sample(event: &NSEvent, mtm: MainThreadMarker) -> Option<Sample> {
        let kind = match event.r#type() {
            NSEventType::LeftMouseDown => Kind::Down,
            NSEventType::LeftMouseDragged => Kind::Drag,
            NSEventType::LeftMouseUp => Kind::Up,
            NSEventType::MouseMoved => Kind::Move,
            NSEventType::TabletPoint => Kind::TabletPoint,
            NSEventType::TabletProximity => Kind::Proximity,
            _ => return None,
        };
        let is_mouse_event = !matches!(kind, Kind::TabletPoint | Kind::Proximity);

        // Zbliżenie pióra nie ma nacisku ani pozycji.
        let (pressure, pos) = if kind == Kind::Proximity {
            (0.0, Pos2::ZERO)
        } else {
            let view = event.window(mtm)?.contentView()?;
            let point = view.convertPoint_fromView(event.locationInWindow(), None);
            let y = if view.isFlipped() {
                point.y
            } else {
                view.bounds().size.height - point.y
            };
            (event.pressure(), pos2(point.x as f32, y as f32))
        };

        Some(Sample {
            time: event.timestamp(),
            kind,
            subtype: is_mouse_event.then(|| event.subtype()),
            pressure,
            pos,
        })
    }

    struct Line {
        color: Color32,
        /// Pozycja i nacisk.
        points: Vec<(Pos2, f32)>,
    }

    #[derive(Default)]
    struct PenStats {
        last: f32,
        range: Option<(f32, f32)>,
        levels: HashSet<u32>,
    }

    impl PenStats {
        fn add(&mut self, pressure: f32) {
            self.last = pressure;
            let (min, max) = self.range.unwrap_or((pressure, pressure));
            self.range = Some((min.min(pressure), max.max(pressure)));
            self.levels.insert(pressure.to_bits());
        }
    }

    struct App {
        monitor: PenMonitor,
        csv: BufWriter<File>,
        lines: Vec<Line>,
        drawing: bool,
        canvas: Rect,
        log: VecDeque<Sample>,
        pen: PenStats,
        max_per_frame: usize,
        fullscreen: bool,
    }

    impl App {
        fn new(cc: &eframe::CreationContext<'_>) -> std::io::Result<Self> {
            let mut csv = BufWriter::new(File::create(CSV_PATH)?);
            writeln!(csv, "czas,typ,podtyp,nacisk,x,y")?;
            Ok(Self {
                monitor: PenMonitor::new(cc.egui_ctx.clone()),
                csv,
                lines: Vec::new(),
                drawing: false,
                canvas: Rect::NOTHING,
                log: VecDeque::new(),
                pen: PenStats::default(),
                max_per_frame: 0,
                fullscreen: false,
            })
        }

        fn handle(&mut self, s: Sample) {
            if let Err(e) = writeln!(
                self.csv,
                "{:.4},{},{},{:.4},{:.2},{:.2}",
                s.time,
                s.kind.label(),
                s.subtype_label(),
                s.pressure,
                s.pos.x,
                s.pos.y
            ) {
                eprintln!("Nie można zapisać {CSV_PATH}: {e}");
            }
            // Ruch nad kartką zalałby listę, więc widać go tylko w pliku.
            if s.kind != Kind::Move {
                self.log.push_front(s);
                self.log.truncate(LOG_LEN);
            }

            let pressure = if s.is_pen() {
                s.pressure
            } else {
                MOUSE_PRESSURE
            };
            match s.kind {
                Kind::Down if self.canvas.contains(s.pos) => {
                    self.drawing = true;
                    let color = if s.is_pen() {
                        Color32::from_rgb(30, 90, 200)
                    } else {
                        Color32::from_rgb(220, 110, 20)
                    };
                    self.lines.push(Line {
                        color,
                        points: vec![(s.pos, pressure)],
                    });
                }
                Kind::Drag if self.drawing => {
                    if let Some(line) = self.lines.last_mut() {
                        line.points.push((s.pos, pressure));
                    }
                }
                Kind::Up => {
                    self.drawing = false;
                    let _ = self.csv.flush();
                }
                _ => {}
            }
            if s.is_pen() && matches!(s.kind, Kind::Down | Kind::Drag) {
                self.pen.add(s.pressure);
            }
        }

        fn side_panel(&mut self, ui: &mut egui::Ui) {
            ui.heading("Test nacisku");
            ui.label("Niebieska kreska: pióro. Pomarańczowa: mysz lub gładzik.");
            ui.horizontal(|ui| {
                if ui.button("Wyczyść").clicked() {
                    self.lines.clear();
                    self.pen = PenStats::default();
                    self.max_per_frame = 0;
                }
                if ui.button("Pełny ekran").clicked() {
                    self.fullscreen = !self.fullscreen;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                }
            });
            ui.separator();

            match self.pen.range {
                None => {
                    ui.label("Pióro: brak zdarzeń z naciskiem");
                }
                Some((min, max)) => {
                    ui.label(egui::RichText::new(format!("{:.3}", self.pen.last)).size(48.0));
                    ui.add(egui::ProgressBar::new(self.pen.last));
                    ui.label(format!("Zakres: {min:.3} - {max:.3}"));
                    ui.label(format!("Różnych wartości: {}", self.pen.levels.len()));
                }
            }
            ui.label(format!("Najwięcej próbek w klatce: {}", self.max_per_frame));
            ui.separator();

            egui::Grid::new("log").striped(true).show(ui, |ui| {
                for title in ["typ", "podtyp", "nacisk", "pozycja"] {
                    ui.strong(title);
                }
                ui.end_row();
                for s in &self.log {
                    ui.monospace(s.kind.label());
                    ui.monospace(s.subtype_label());
                    ui.monospace(format!("{:.3}", s.pressure));
                    ui.monospace(format!("{:.1}, {:.1}", s.pos.x, s.pos.y));
                    ui.end_row();
                }
            });
        }
    }

    impl eframe::App for App {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let samples = self.monitor.take();
            self.max_per_frame = self.max_per_frame.max(samples.len());
            for sample in samples {
                self.handle(sample);
            }

            egui::Panel::right("panel")
                .exact_size(340.0)
                .show(ui, |ui| self.side_panel(ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::WHITE))
                .show(ui, |ui| {
                    self.canvas = ui.max_rect();
                    let painter = ui.painter_at(self.canvas);
                    for line in &self.lines {
                        paint_line(&painter, line);
                    }
                });
        }
    }

    fn paint_line(painter: &egui::Painter, line: &Line) {
        let width = |pressure: f32| MIN_WIDTH + pressure * (MAX_WIDTH - MIN_WIDTH);
        for &(pos, pressure) in &line.points {
            painter.circle_filled(pos, width(pressure) / 2.0, line.color);
        }
        for pair in line.points.windows(2) {
            let ((a, pa), (b, pb)) = (pair[0], pair[1]);
            painter.line_segment([a, b], Stroke::new(width((pa + pb) / 2.0), line.color));
        }
    }

    pub fn run() -> eframe::Result {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
            ..Default::default()
        };
        eframe::run_native(
            "Bazgroły: test nacisku",
            options,
            Box::new(|cc| {
                // Próbki są w punktach okna, więc skala egui musi zostać równa 1.
                cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
                Ok(Box::new(App::new(cc)?))
            }),
        )
    }
}
