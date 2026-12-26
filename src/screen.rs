//! Wybór ekranu dla pełnego ekranu: tablet, jeśli jest osobnym monitorem.

#[cfg(target_os = "macos")]
pub use macos::Cover;
#[cfg(not(target_os = "macos"))]
pub use other::Cover;

#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy)]
struct Screen {
    built_in: bool,
    /// Przekątna do kwadratu. Zero, gdy ekran nie podaje rozmiaru.
    size: f64,
}

/// Najmniejszy ekran zewnętrzny, bo obok tabletu może stać zwykły monitor.
/// `None`, gdy zostaje główny.
#[cfg(any(test, target_os = "macos"))]
fn choose(screens: &[Screen]) -> Option<usize> {
    let size = |screen: &Screen| {
        if screen.size > 0.0 {
            screen.size
        } else {
            f64::INFINITY
        }
    };
    screens
        .iter()
        .enumerate()
        .filter(|(_, screen)| !screen.built_in)
        .min_by(|(_, a), (_, b)| size(a).total_cmp(&size(b)))
        .map(|(i, _)| i)
}

/// Okno od razu na cały ekran. Systemowy pełny ekran macOS ma długą animację
/// i wysuwany pasek menu, który zasłaniałby przyciski.
#[cfg(target_os = "macos")]
mod macos {
    use eframe::egui::{Rect, Vec2, ViewportBuilder, pos2, vec2};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationPresentationOptions, NSScreen};
    use objc2_core_graphics::{
        CGDisplayBounds, CGDisplayIsBuiltin, CGDisplayScreenSize, CGError, CGGetActiveDisplayList,
    };

    use super::{Screen, choose};

    pub struct Cover {
        /// Punkty, początek w lewym górnym rogu ekranu głównego.
        rect: Rect,
        /// Wysokość pasa z kamerą, w punktach.
        pub notch: f32,
    }

    impl Cover {
        pub fn find() -> Option<Self> {
            let ids = displays();
            let screens: Vec<_> = ids
                .iter()
                .map(|&id| {
                    let size = CGDisplayScreenSize(id);
                    Screen {
                        built_in: CGDisplayIsBuiltin(id),
                        size: size.width.powi(2) + size.height.powi(2),
                    }
                })
                .collect();
            // System podaje ekran główny jako pierwszy.
            let id = *ids.get(choose(&screens).unwrap_or(0))?;
            let bounds = CGDisplayBounds(id);
            let rect = Rect::from_min_size(
                pos2(bounds.origin.x as f32, bounds.origin.y as f32),
                vec2(bounds.size.width as f32, bounds.size.height as f32),
            );
            let notch = if CGDisplayIsBuiltin(id) { notch() } else { 0.0 };
            Some(Self { rect, notch })
        }

        /// Miejsce na interfejs, bez pasa z kamerą. Znane, zanim okno powstanie.
        pub fn size(&self) -> Option<Vec2> {
            Some(self.rect.size() - vec2(0.0, self.notch))
        }

        pub fn viewport(&self, viewport: ViewportBuilder) -> ViewportBuilder {
            viewport
                .with_decorations(false)
                .with_resizable(false)
                .with_position(self.rect.min)
                .with_inner_size(self.rect.size())
        }

        /// Chowa pasek menu i Dock, dopóki aplikacja jest na wierzchu.
        pub fn hide_menu(&self) {
            let mtm = MainThreadMarker::new().expect("okno działa na głównym wątku");
            NSApplication::sharedApplication(mtm).setPresentationOptions(
                NSApplicationPresentationOptions::HideDock
                    | NSApplicationPresentationOptions::HideMenuBar,
            );
        }
    }

    fn displays() -> Vec<u32> {
        let mut ids = vec![0; 16];
        let mut count = 0;
        // SAFETY: bufor ma podaną długość, a system wpisze najwyżej tyle numerów.
        let result =
            unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
        ids.truncate(if result == CGError::Success {
            count as usize
        } else {
            0
        });
        ids
    }

    /// Wcięcie ma tylko ekran wbudowany, więc wystarczy największe ze wszystkich.
    fn notch() -> f32 {
        let mtm = MainThreadMarker::new().expect("okno działa na głównym wątku");
        NSScreen::screens(mtm)
            .iter()
            .map(|screen| screen.safeAreaInsets().top as f32)
            .fold(0.0, f32::max)
    }
}

/// Na Windows na razie zwykły pełny ekran, wybór ekranu to zadanie 8.
#[cfg(not(target_os = "macos"))]
mod other {
    use eframe::egui::{Vec2, ViewportBuilder};

    pub struct Cover {
        pub notch: f32,
    }

    impl Cover {
        pub fn find() -> Option<Self> {
            Some(Self { notch: 0.0 })
        }

        pub fn size(&self) -> Option<Vec2> {
            None
        }

        pub fn viewport(&self, viewport: ViewportBuilder) -> ViewportBuilder {
            viewport.with_fullscreen(true)
        }

        pub fn hide_menu(&self) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pelny_ekran_trafia_na_tablet() {
        let mac = Screen {
            built_in: true,
            size: 13.0,
        };
        let external = |size| Screen {
            built_in: false,
            size,
        };
        assert_eq!(choose(&[]), None);
        assert_eq!(choose(&[mac]), None);
        assert_eq!(choose(&[mac, external(10.0)]), Some(1));
        assert_eq!(choose(&[external(10.0), mac]), Some(0));
        assert_eq!(choose(&[external(27.0), mac, external(10.0)]), Some(2));
        assert_eq!(choose(&[mac, external(0.0), external(27.0)]), Some(2));
        assert_eq!(choose(&[mac, external(0.0)]), Some(1));
    }
}
