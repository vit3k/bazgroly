# Bazgroły

Prosta aplikacja do rysowania dla dziecka 7+, inspirowana Tux Paint. Dodaje dwie rzeczy: łatwe wczytanie zdjęcia jako tła i obsługę siły nacisku tabletu graficznego. Rust, najpierw macOS, docelowo też Windows.

**Stan:** ustalona specyfikacja, kodu jeszcze nie ma.

## Dokumenty

- [Specyfikacja](docs/SPEC.md): co ma robić v1
- [Decyzje](docs/DECISIONS.md): co wybrano, dlaczego i co odrzucono
- [Zadania](docs/TASKS.md): kolejność prac i kryteria ukończenia

## Start na Macu

1. Zainstaluj Xcode Command Line Tools: `xcode-select --install`
2. Zainstaluj Rust: <https://rustup.rs>
3. Zainstaluj sterownik tabletu i nadaj mu uprawnienia w Ustawieniach systemowych, w sekcji Prywatność i ochrona: Dostępność, a w razie potrzeby także Monitorowanie wejścia. Potem uruchom Maca ponownie.
4. Sprawdź nacisk w oknie testowym sterownika.
5. Zacznij od [zadania 1](docs/TASKS.md#1-test-nacisku-na-macu). Od jego wyniku zależy reszta.

Praca z Claude Code: uruchom `claude` w katalogu repo i napisz „Przeczytaj docs/ i zrób zadanie 1".
