# Bazgroły

Prosta aplikacja do rysowania dla dziecka 7+, inspirowana Tux Paint. Dodaje dwie rzeczy: łatwe wczytanie zdjęcia jako tła i obsługę siły nacisku tabletu graficznego. Rust, najpierw macOS, docelowo też Windows.

**Stan:** test nacisku na macOS zaliczony, wygląd zaakceptowany, działa okno do rysowania z autozapisem, galerią i zdjęciem jako tłem.

## Dokumenty

- [Specyfikacja](docs/SPEC.md): co ma robić v1
- [Decyzje](docs/DECISIONS.md): co wybrano, dlaczego i co odrzucono
- [Budowa](docs/BUDOWA.md): jak działa kod i gdzie czego szukać
- [Zadania](docs/TASKS.md): kolejność prac i kryteria ukończenia
- [Makieta](docs/makieta.html): zaakceptowany wygląd, otwórz plik w przeglądarce

## Start na Macu

1. Zainstaluj Xcode Command Line Tools: `xcode-select --install`
2. Zainstaluj Rust: <https://rustup.rs>
3. Zainstaluj sterownik tabletu i nadaj mu uprawnienia w Ustawieniach systemowych, w sekcji Prywatność i ochrona: Dostępność, a w razie potrzeby także Monitorowanie wejścia. Potem uruchom Maca ponownie.
4. Sprawdź nacisk w oknie testowym sterownika.
5. Sprawdź nacisk w programie testowym: `cargo run --example nacisk`. Dalsze prace opisują [zadania](docs/TASKS.md).
6. Uruchom aplikację: `cargo run --release`. Rysunki zapisują się w `~/Pictures/Bazgroly`, inny katalog do testów ustawia zmienna `BAZGROLY_KATALOG`. Aplikacja działa na pełnym ekranie, a `BAZGROLY_OKNO=1 cargo run --release` otwiera zwykłe okno.

## Aplikacja w Docku

`./macos/paczka.sh` buduje `target/Bazgroły.app`. Przeciągnij ją do katalogu Aplikacje, a stamtąd do Docka. Po zmianach w kodzie zbuduj paczkę ponownie i podmień aplikację.

Paczka jest na tego Maca: nie ma podpisu Apple, więc na innym komputerze system ją zablokuje.

Ikona powstała z `assets/ikona.svg`. Po zmianie rysunku trzeba osobno przygotować `assets/ikona.icns`, skrypt tego nie robi.

Praca z Claude Code: uruchom `claude` w katalogu repo i napisz „Przeczytaj docs/ i zrób następne zadanie".
