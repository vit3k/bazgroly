//! Zdjęcie ze schowka systemowego. Poza macOS jeszcze nie działa (zadanie 8).

use crate::picker::Source;

#[cfg(target_os = "macos")]
pub fn photo() -> Option<Source> {
    macos::read(&objc2_app_kit::NSPasteboard::generalPasteboard())
}

#[cfg(not(target_os = "macos"))]
pub fn photo() -> Option<Source> {
    None
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL};
    use objc2_foundation::{NSString, NSURL};

    use crate::picker::{EXTENSIONS, Source};

    /// Od oryginału do formatów, na które system sam przelicza inne.
    const IMAGES: [&str; 4] = ["public.heic", "public.jpeg", "public.png", "public.tiff"];

    pub fn read(pasteboard: &NSPasteboard) -> Option<Source> {
        // SAFETY: stała systemowa.
        let file_url = unsafe { NSPasteboardTypeFileURL };
        // Plik najpierw, bo Finder dokłada do niego obraz samej ikony.
        if let Some(url) = pasteboard.stringForType(file_url) {
            let path = NSURL::URLWithString(&url)?.to_file_path()?;
            let extension = path.extension()?.to_str()?.to_lowercase();
            return EXTENSIONS
                .contains(&extension.as_str())
                .then_some(Source::File(path));
        }
        IMAGES.iter().find_map(|name| {
            let data = pasteboard.dataForType(&NSString::from_str(name))?;
            Some(Source::Data(data.to_vec()))
        })
    }

    #[cfg(test)]
    mod tests {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use objc2::msg_send;
        use objc2::rc::Retained;
        use objc2_app_kit::NSPasteboardTypeString;
        use objc2_foundation::NSData;

        use super::*;

        /// System trzyma nazwany schowek także po zakończeniu procesu, dopóki go nie zwolnimy.
        struct TestPasteboard(Retained<NSPasteboard>);

        impl Drop for TestPasteboard {
            fn drop(&mut self) {
                // SAFETY: metoda bez argumentów i wyniku. objc2-app-kit jej nie udostępnia.
                unsafe { msg_send![&*self.0, releaseGlobally] }
            }
        }

        /// Osobny schowek, żeby test nie ruszał systemowego. Nazwa jest własna, bo
        /// `pasteboardWithUniqueName` tworzy ją z czasu i równoległe testy dostawały ten sam schowek.
        fn pasteboard(items: &[(&str, &[u8])]) -> TestPasteboard {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("bazgroly-test-{}-{number}", std::process::id());
            let pasteboard =
                TestPasteboard(NSPasteboard::pasteboardWithName(&NSString::from_str(&name)));
            pasteboard.0.clearContents();
            for (name, bytes) in items {
                let data = NSData::with_bytes(bytes);
                assert!(
                    pasteboard
                        .0
                        .setData_forType(Some(&data), &NSString::from_str(name))
                );
            }
            pasteboard
        }

        #[test]
        fn obraz_w_schowku() {
            let source = read(&pasteboard(&[("public.png", b"png"), ("public.jpeg", b"jpeg")]).0);
            assert!(matches!(source, Some(Source::Data(data)) if data == b"jpeg"));
        }

        #[test]
        fn skopiowany_plik_ma_pierwszenstwo_przed_ikona() {
            let folder = tempfile::tempdir().unwrap();
            let file = folder.path().join("Moje zdjęcie.HEIC");
            std::fs::write(&file, b"heic").unwrap();
            let url = NSURL::from_file_path(&file).unwrap();
            let url = url.absoluteString().unwrap().to_string();
            assert!(url.contains("%20"), "{url}");
            let items = [
                ("public.tiff", &b"ikona"[..]),
                ("public.file-url", url.as_bytes()),
            ];
            let Some(Source::File(path)) = read(&pasteboard(&items).0) else {
                panic!("brak pliku");
            };
            // System może inaczej zapisać „ę", więc liczy się, czy plik się otwiera.
            assert_eq!(std::fs::read(path).unwrap(), b"heic");
        }

        #[test]
        fn bez_obrazu_nic_nie_wklejamy() {
            assert!(read(&pasteboard(&[]).0).is_none());
            // SAFETY: stała systemowa.
            let text = unsafe { NSPasteboardTypeString }.to_string();
            assert!(read(&pasteboard(&[(&text, b"tekst")]).0).is_none());
            let url = b"file:///tmp/list.pdf";
            let items = [("public.tiff", &b"ikona"[..]), ("public.file-url", url)];
            assert!(read(&pasteboard(&items).0).is_none());
        }
    }
}
