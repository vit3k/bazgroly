# Budowa aplikacji

Jak działa kod i gdzie czego szukać. Co aplikacja ma robić, opisuje [specyfikacja](SPEC.md), a dlaczego tak, [decyzje](DECISIONS.md).

## Dwie części

- **Rdzeń** (biblioteka, `src/lib.rs`): kartka, kreski, wypełnianie, cofanie, zapis i odczyt zdjęć. Nie wie nic o oknie, więc testuje się go bez ekranu. Z systemu korzysta w dwóch miejscach: przy odczycie zdjęć i przenoszeniu do kosza.
- **Okno** (program, `src/main.rs`): interfejs w egui, pióro, schowek, pełny ekran. Korzysta z rdzenia, nigdy odwrotnie.

| Plik | Za co odpowiada |
|---|---|
| **Rdzeń** | |
| `bitmap.rs` | Obraz RGBA w pamięci, prostokąt, nakładanie koloru na kolor |
| `stroke.rs` | Jedna kreska: nacisk, wygładzanie, pędzel, kredka, gumka |
| `fill.rs` | Szukanie obszaru do wypełnienia i kolorowanie go |
| `drawing.rs` | Praca: tło, farba, historia cofania |
| `photo.rs` | Zdjęcie z pliku lub schowka dopasowane do kartki |
| `store.rs` | Pliki prac na dysku, miniatury, usuwanie do kosza |
| **Okno** | |
| `main.rs` | Stan aplikacji, układ ekranu, reakcje na przyciski i pióro |
| `pen.rs` | Pióro, mysz i gładzik jako jeden strumień zdarzeń |
| `paper.rs` | Kartka na ekranie i przeliczanie współrzędnych |
| `autosave.rs` | Kiedy zapisać i co zrobić, gdy się nie uda |
| `gallery.rs` | Ekran galerii |
| `picker.rs`, `clipboard.rs` | Zdjęcie z okna wyboru i ze schowka |
| `screen.rs` | Wybór ekranu i okno na cały ekran |
| `widgets.rs` | Wygląd przycisków, suwaka, kolorów, miniatur |

## Od pióra do ekranu

```mermaid
flowchart LR
    A[Pióro] --> B[pen.rs<br>kolejka zdarzeń]
    B --> C[paper.rs<br>piksele kartki]
    C --> D[stroke.rs<br>krzywa i nacisk]
    D --> E[drawing.rs<br>warstwa farby]
    E --> F[paper.rs<br>zmieniony fragment]
    F --> G[Ekran]
    E --> H[autosave.rs<br>zapis w tle]
```

1. egui nie podaje nacisku pióra, więc na macOS `pen.rs` podsłuchuje zdarzenia systemu (`NSEvent`) i odkłada je do kolejki. Dzięki temu żadna próbka między klatkami nie ginie. Te same zdarzenia idą dalej do egui, które obsługuje przyciski. Mysz i gładzik mają zawsze pełny nacisk.
2. Na początku klatki `main.rs` opróżnia kolejkę. `View` z `paper.rs` to jedyne miejsce, które zamienia punkty ekranu na piksele kartki.
3. `stroke.rs` wygładza nacisk i prowadzi krzywą między próbkami. W pędzlu i kredce nacisk zmienia krycie, w gumce grubość.
4. `drawing.rs` rysuje na warstwie farby i pamięta, który prostokąt się zmienił.
5. Na kartę graficzną trafia tylko ten prostokąt, nie cała kartka.

Okno odświeża się, gdy coś się dzieje, a nie bez przerwy.

## Kartka

Kartka ma zawsze 2560x1600 pikseli, niezależnie od okna, i dwie warstwy:

- **tło**: zdjęcie albo nic. Żadne narzędzie go nie zmienia,
- **farba**: wszystko, co narysowało dziecko, z przezroczystością.

Dziecko widzi farbę na tle, a tło na bieli. Gumka zmniejsza krycie farby, dlatego odsłania zdjęcie, zamiast je ścierać.

**Kreska** ma własną maskę krycia. Każdy piksel dostaje największe krycie z całej kreski i jest liczony od koloru sprzed jej rozpoczęcia. Dlatego kreska nie ciemnieje tam, gdzie przecina samą siebie, a druga kreska już tak.

**Wypełnianie** zaczyna się w dotkniętym punkcie i obejmuje sąsiednie piksele podobnego koloru na widocznym obrazie, więc zatrzymuje się też na zdjęciu. Farba jest granicą ostrzejszą niż zdjęcie, a małe dziurki w konturze z kredki są zamykane. Kolor trafia na warstwę farby.

**Cofanie** dzieli farbę na kafelki 64x64 i pamięta tylko te, które się zmieniły. Cofnięcie zamienia je miejscami z obecnymi, więc ten sam zapis służy potem do ponowienia. Historia ma 20 kroków, obejmuje też zmianę zdjęcia i nie jest zapisywana na dysku.

## Zapis

`drawing.rs` ma licznik zmian. `autosave.rs` porównuje go w każdej klatce z ostatnio zapisanym i najpóźniej sekundę po zmianie oddaje kopię pracy osobnemu wątkowi, żeby rysowanie nie czekało na dysk. W trakcie kreski zapis czeka na jej koniec.

- Gdy zleceń zbierze się więcej, zapisywane jest najnowsze.
- Nowa kartka, otwarcie innej pracy, wejście do galerii i Wyjście czekają na wynik zapisu.
- Po błędzie jest komunikat i ponowna próba co 5 sekund. Nowa kartka, otwarcie innej pracy i Wyjście zostawiają wtedy rysunek na ekranie, bo to jedyna kopia.
- Każdy plik powstaje obok pod nazwą tymczasową i dopiero gotowy zastępuje poprzedni. `praca.json` jest zapisywany po warstwach: katalog bez niego to niedokończony pierwszy zapis i jest pomijany.

Obok warstw zapisuje się gotowy obraz PNG dla rodzica. Aplikacja go nie czyta. Układ plików jest w [specyfikacji](SPEC.md#zapis-i-galeria).

## Zdjęcia

Okno wyboru otwiera się z głównego wątku, bo tak wymaga macOS, a wczytywanie idzie w tle. Na macOS zdjęcia czyta systemowe ImageIO, które zna HEIC i kolory z iPhone'a. Na innych systemach robi to biblioteka `image`, bez HEIC. Wynik jest zawsze obrazem w rozmiarze kartki, ze zdjęciem w całości na białym tle.

## Interfejs

egui rysuje cały ekran od nowa w każdej klatce i nie przechowuje przycisków: funkcja przycisku rysuje go i od razu zwraca, czy go kliknięto. Stan jest w jednej strukturze `App` w `main.rs`. Jeśli galeria jest otwarta (`gallery` ma wartość), zasłania kartkę.

Wymiary w kodzie są takie jak w makiecie, dla okna 1280x800. Do prawdziwego rozmiaru dopasowuje je jedna skala, `zoom_for`.

## Różnice między systemami

Kod dla macOS jest w `pen.rs`, `clipboard.rs`, `photo.rs`, `screen.rs` i w wyborze sposobu usuwania w `store.rs`. Pierwsze cztery mają obok wersję dla pozostałych systemów o tym samym interfejsie. Drobne warunki są też w `picker.rs` (lista rozszerzeń) i `main.rs` (przycisk Wklej). Poza macOS nie ma jeszcze nacisku, wklejania, HEIC i wyboru ekranu, to zadanie 8 w [zadaniach](TASKS.md).

## Gdzie zmienić

| Co | Gdzie |
|---|---|
| Paleta kolorów | `COLORS` w `main.rs` |
| Zakres grubości | `brush_size` w `main.rs` |
| Reakcja na nacisk | stałe na początku `stroke.rs` |
| Tolerancja wypełniania | `DEFAULT_TOLERANCE` w `fill.rs` |
| Liczba kroków cofania, rozmiar kartki | `UNDO_STEPS`, `WIDTH`, `HEIGHT` w `drawing.rs` |
| Opóźnienie zapisu | `DELAY` w `autosave.rs` |
| Szerokość kolumny narzędzi i pasków | `TOOLS`, `TOP_BAR`, `COLOR_BAR` w `main.rs` |
| Kolory interfejsu | początek `widgets.rs` |

Zmiana rozmiaru kartki wymaga przeniesienia starych prac, bo aplikacja otwiera tylko obrazy o rozmiarze kartki.

## Testy

`cargo test` uruchamia wszystko, bez okna i bez ruszania prawdziwych rysunków.

- `tests/rysowanie.rs`: kreski, gumka, wypełnianie, cofanie,
- `tests/zapis.rs`: zapis, odczyt, uszkodzone pliki, usuwanie,
- testy w plikach `src/`: autozapis, zdjęcia, schowek, współrzędne, wybór ekranu, pasek kolorów.

Nacisk sprawdza się ręcznie na tablecie: `cargo run --example nacisk`.
