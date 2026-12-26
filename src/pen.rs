//! Pióro, mysz i gładzik jako jeden strumień próbek w punktach okna.
//! Na macOS nacisk pochodzi z monitora `NSEvent`, bo egui go nie przekazuje.

use eframe::egui::Pos2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug)]
pub struct PenEvent {
    pub phase: Phase,
    /// Punkty okna bez skali egui, początek w lewym górnym rogu.
    pub pos: Pos2,
    /// 0-1
    pub pressure: f32,
    /// Sekundy od dowolnego początku.
    pub time: f64,
}

#[cfg(target_os = "macos")]
pub use macos::PenInput;
#[cfg(not(target_os = "macos"))]
pub use other::PenInput;

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::rc::Rc;

    use bazgroly::MOUSE_PRESSURE;
    use block2::RcBlock;
    use eframe::egui::{Context, pos2};
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventSubtype, NSEventType};

    use super::{PenEvent, Phase};

    /// Zbiera zdarzenia tak długo, jak istnieje.
    pub struct PenInput {
        monitor: Retained<AnyObject>,
        queue: Rc<RefCell<Vec<PenEvent>>>,
    }

    impl PenInput {
        pub fn new(ctx: &Context) -> Self {
            let mtm = MainThreadMarker::new().expect("okno działa na głównym wątku");
            let queue = Rc::new(RefCell::new(Vec::new()));
            let (sink, ctx) = (queue.clone(), ctx.clone());

            let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                // SAFETY: AppKit przekazuje poprawne zdarzenie na czas wywołania.
                if let Some(event) = read(unsafe { event.as_ref() }, mtm) {
                    sink.borrow_mut().push(event);
                    ctx.request_repaint();
                }
                // Zdarzenie idzie dalej do egui, które obsługuje przyciski.
                event.as_ptr()
            });
            let mask = NSEventMask::LeftMouseDown
                | NSEventMask::LeftMouseDragged
                | NSEventMask::LeftMouseUp
                | NSEventMask::MouseMoved;
            // SAFETY: blok zawsze zwraca otrzymane, poprawne zdarzenie.
            let monitor =
                unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) }
                    .expect("nie udało się założyć monitora NSEvent");
            NSEvent::setMouseCoalescingEnabled(false);

            Self { monitor, queue }
        }

        pub fn take(&mut self, _ctx: &Context) -> Vec<PenEvent> {
            self.queue.take()
        }
    }

    impl Drop for PenInput {
        fn drop(&mut self) {
            // SAFETY: obiekt pochodzi z addLocalMonitorForEventsMatchingMask.
            unsafe { NSEvent::removeMonitor(&self.monitor) };
        }
    }

    fn read(event: &NSEvent, mtm: MainThreadMarker) -> Option<PenEvent> {
        let is_pen = |event: &NSEvent| event.subtype() == NSEventSubtype::TabletPoint;
        let phase = match event.r#type() {
            NSEventType::LeftMouseDown => Phase::Down,
            NSEventType::LeftMouseDragged => Phase::Move,
            NSEventType::LeftMouseUp => Phase::Up,
            // Sterownik BOSTO zgłasza pierwsze próbki po dotknięciu jako zwykły ruch, ale z naciskiem.
            NSEventType::MouseMoved if is_pen(event) && event.pressure() > 0.0 => Phase::Move,
            _ => return None,
        };
        let view = event.window(mtm)?.contentView()?;
        let point = view.convertPoint_fromView(event.locationInWindow(), None);
        let y = if view.isFlipped() {
            point.y
        } else {
            view.bounds().size.height - point.y
        };
        // Gładzik też podaje nacisk, więc o piórze decyduje podtyp.
        let pressure = if is_pen(event) {
            event.pressure()
        } else {
            MOUSE_PRESSURE
        };
        Some(PenEvent {
            phase,
            pos: pos2(point.x as f32, y as f32),
            pressure,
            time: event.timestamp(),
        })
    }
}

/// Poza macOS na razie sama mysz. Nacisk na Windows to zadanie 8.
#[cfg(not(target_os = "macos"))]
mod other {
    use bazgroly::MOUSE_PRESSURE;
    use eframe::egui::{Context, Event, PointerButton};

    use super::{PenEvent, Phase};

    pub struct PenInput {
        pressed: bool,
    }

    impl PenInput {
        pub fn new(_ctx: &Context) -> Self {
            Self { pressed: false }
        }

        pub fn take(&mut self, ctx: &Context) -> Vec<PenEvent> {
            let zoom = ctx.zoom_factor();
            ctx.input(|input| {
                let mut out = Vec::new();
                for event in &input.events {
                    let (phase, pos) = match *event {
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            ..
                        } => {
                            self.pressed = pressed;
                            (if pressed { Phase::Down } else { Phase::Up }, pos)
                        }
                        Event::PointerMoved(pos) if self.pressed => (Phase::Move, pos),
                        _ => continue,
                    };
                    out.push(PenEvent {
                        phase,
                        pos: pos * zoom,
                        pressure: MOUSE_PRESSURE,
                        time: input.time,
                    });
                }
                out
            })
        }
    }
}
