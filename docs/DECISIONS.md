# Decyzje

Stan na 2026-12-26. Wersje bibliotek sprawdzono tego dnia.

## D1. egui/eframe zamiast SDL3

**Wybór:** Rust, `eframe` 0.38 (używa `winit` 0.30) oraz mały własny odczyt nacisku na macOS.

**Dlaczego:** brak własnej zależności od biblioteki C i mniej kodu interfejsu niż przy SDL3.

**Stan nacisku pióra, sprawdzony w źródłach:**

| | macOS | Windows |
|---|---|---|
| winit 0.30 | brak nacisku z tabletu | jest, jako `Touch.force` |
| egui-winit 0.38 | brak | przekazuje dalej jako `Event::Touch { force }` |
| winit 0.31 beta | nadal brak | jest, jako `TabletTool` |
| SDL3 | jest | jest |

**Odrzucone:**
- **SDL3:** nacisk gotowy na obu systemach, ale biblioteka C i całe UI do napisania. Backend macOS ignoruje pióro bez wcześniejszego zdarzenia „proximity". Pozostaje planem awaryjnym.
- **Slint, iced:** też zwykle korzystają z winit, więc mają ten sam problem na macOS. Źródeł nie sprawdzano.
- **Tauri:** rysowanie przez silnik przeglądarki i spora część kodu w JavaScript.

## D2. Nacisk na macOS przez lokalny monitor NSEvent

**Wybór:** `NSEvent::addLocalMonitorForEventsMatchingMask_handler` z `objc2-app-kit`, tej samej biblioteki, której używa eframe. Szacunkowo 50-100 linii.

**Na co uważać:**
- Maskę ograniczyć do zdarzeń lewego przycisku i ruchu myszy. `subtype` nie jest poprawny dla każdego typu zdarzenia.
- `subtype == TabletPoint` oznacza pióro. W przeciwnym razie to mysz albo gładzik (`Touch`) i stały nacisk. Sam nacisk nie wystarcza do rozpoznania pióra, bo gładzik też go podaje.
- Zbierać **kolejkę próbek** (czas, pozycja, nacisk), a nie tylko ostatni nacisk. egui obsługuje wiele ruchów w jednej klatce, więc pojedyncza wartość dałaby schodkową grubość.
- Pozycja z `locationInWindow` ma początek w lewym dolnym rogu, egui w lewym górnym.
- Wyłączyć sklejanie ruchów: `NSEvent::setMouseCoalescingEnabled(false)`.
- Zwrócić zdarzenie z monitora, inaczej nie dotrze do egui.
- To samo zdarzenie dociera też do egui jako mysz. Kreski na kartce mają powstawać tylko z kolejki monitora, inaczej będą podwójne.
- Przechować zwrócony obiekt monitora przez cały czas działania aplikacji.

**Wynik testu (2026-12-26, `examples/nacisk.rs`): działa, SDL3 nie jest potrzebne.**

- Sprzęt: tablet BOSTO BT-101C (USB `0ed1:7821`). Sterownik BostoTablet 2.9.0, macOS 26.6.2, MacBook z M1 Pro.
- Sterownik oznacza zdarzenia pióra jako `TabletPoint`: wszystkie 29 kresek rozpoznane poprawnie.
- Nacisk od 0,003 do 0,996, 251 różnych wartości, czyli około 256 poziomów.
- Około 200 próbek na sekundę przy szybkich kreskach. Kółka są gładkie, a kreska trafia pod czubek pióra.
- Sterownik zgłasza dotknięcie już od nacisku około 0,3%. Słabszego dotyku aplikacja nie widzi.
- Pierwsze 1-2 próbki po dotknięciu przychodzą jako `MouseMoved` z naciskiem, a nie `LeftMouseDragged`. Trzeba je doliczyć do kreski.
- W kilku szybkich kreskach nacisk skacze między próbkami nawet o 0,5, więc rdzeń powinien go lekko wygładzać.
- Stały nacisk bez pióra sprawdzono na gładziku, nie na osobnej myszy.
- Tablet działał jako kopia ekranu Maca. Praca jako drugi monitor pozostaje do sprawdzenia w zadaniu 6.

## D3. macOS najpierw, Windows docelowo

Dostępny jest laptop z macOS i na nim sprawdzamy pióro. Kod wejścia jest za wspólnym interfejsem, żeby Windows dodać bez przepisywania reszty.

## D4. Rdzeń oddzielony od okna

Pędzle, warstwy, wypełnianie, cofanie i zapis nie zależą od egui ani systemu. Można je testować bez ekranu, a wymiana biblioteki okna nie rusza logiki.

## D5. Wiek 7+

Pierwotnie zakładano 3-8 lat. Po zmianie: podpisy przy ikonach, 24 kolory z próbnikiem i suwak grubości zamiast 12 kolorów i 3 grubości, zwykłe wyjście zamiast przytrzymania 3 s. Systemowe okno wyboru pliku jest dla tego wieku do przyjęcia.

## D6. Nacisk zależny od narzędzia

Pędzel i kredka zmieniają krycie, a gumka grubość. Bez ustawień dla dziecka. Odrzucono zmianę grubości i krycia naraz, bo lekki dotyk dawałby ledwo widoczną kreskę.

Pierwotnie nacisk zmieniał grubość pędzla. Po próbie prawdziwym piórem zmieniono to na krycie, a grubość ustawia tylko suwak. Krzywa krycia jest prawie liniowa, bo przy miękkiej kreska ciemniała za szybko.

## D7. Gumka nie rusza zdjęcia

Zdjęcie i farba to osobne warstwy. Odrzucono wtopienie zdjęcia w kartkę, bo łatwo byłoby je zniszczyć.

## D8. Wypełnianie uwzględnia zdjęcie

Granice wyznaczają farba i zdjęcie, co dobrze działa na kolorowankach z wyraźnym konturem. Znany koszt: na zwykłych zdjęciach krawędzie mogą być poszarpane, stąd tolerancja koloru.

Kredka zostawia w konturze dziurki, przez które kolor zalewał całą kartkę. Dlatego wypełnianie zamyka szczeliny do około 8 px, ale tylko w farbie. W zdjęciu szum dziurawiłby wypełnienie, więc tam granice są dokładne. Z tego samego powodu farba ma mniejszą tolerancję koloru niż zdjęcie: blada kreska też ma zatrzymywać kolor.

## D9. Stała kartka 2560x1600

Prace wyglądają tak samo na każdym komputerze i nadają się do druku. Odrzucono rozmiar zależny od ekranu. Jedna warstwa RGBA to około 16 MB, więc cofanie powinno zapisywać tylko zmienione fragmenty.

## D10. Zdjęcie w całości

Reszta kartki zostaje biała. Odrzucono przycinanie, bo mogłoby uciąć głowy, oraz kartkę o zmiennych proporcjach.

## D11. HEIC przez system

Zdjęcia z iPhone'a to zwykle HEIC, a crate `image` go nie czyta. Na macOS dekoduje ImageIO (`objc2-image-io`).

Na macOS przez ImageIO idą też JPEG i PNG, bo przelicza szeroką paletę zdjęć z iPhone'a na sRGB. Crate `image` tego nie robi, więc na Windows kolory takich zdjęć mogą być trochę bledsze. Oba dekodery przechodzą te same testy orientacji.

## D12. Autozapis i galeria

Dziecko nie musi pamiętać o zapisie ani wymyślać nazw. Usuwanie jest dozwolone, ale do kosza systemowego, więc rodzic może pracę odzyskać.

Na macOS usuwamy przez `NSFileManager`, a nie Findera: bez dodatkowej zgody systemu i bez dźwięku. Koszt: w Koszu może brakować polecenia „Odłóż”, więc plik trzeba przeciągnąć ręcznie.

## D13. Wygląd minimalistyczny

Neutralne tło, ikony liniowe z podpisami i kolory jako kółka, żeby najważniejsza była kartka. Odrzucono styl „pudełko kredek", w którym narzędzia i kolory wyglądały jak przedmioty, bo był zbyt dziecinny.

Przycisk Wklej dodano po akceptacji makiety, na prośbę użytkownika.

## D14. Pełny ekran bez trybu systemowego

Na macOS aplikacja otwiera okno bez ramki w rozmiarze całego ekranu i chowa pasek menu oraz Dock. Odrzucono systemowy pełny ekran: po animacji interfejs jeszcze około sekundy był mały, z czarnym pasem dookoła, a pasek menu mógł wysunąć się na przyciski. Skala interfejsu jest ustawiana przed pierwszą klatką, a pas z kamerą na ekranie MacBooka zostaje czarny.
