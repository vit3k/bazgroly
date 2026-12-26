# Zadania

Kolejność ma znaczenie: zadanie 1 może zmienić wybór technologii. **[Mac]** oznacza, że wynik da się sprawdzić tylko na Macu z tabletem.

## 1. Test nacisku na Macu

**[Mac]** Mały program w `examples/nacisk.rs`, nie właściwa aplikacja.

- [x] Projekt Cargo z `eframe`
- [x] Monitor `NSEvent` według [D2](DECISIONS.md#d2-nacisk-na-macos-przez-lokalny-monitor-nsevent)
- [x] Na ekranie: kreska o grubości zależnej od nacisku, liczba nacisku, lista ostatnich zdarzeń (typ, podtyp, nacisk, pozycja)
- [x] Zapisać w `docs/DECISIONS.md` model tabletu, wersje macOS i sterownika oraz wynik

**Gotowe, gdy:** nacisk zmienia się płynnie między 0 a 1, szybkie kółko nie jest kanciaste, kreska trafia pod czubek pióra, a mysz rysuje stałą grubością.

**Jeśli nacisku nie ma:**
1. Sprawdzić test w oknie sterownika i uprawnienia Dostępność oraz Monitorowanie wejścia.
2. Sprawdzić inną aplikację, np. Krita.
3. Obejrzeć listę zdarzeń: czy przychodzą osobne zdarzenia `TabletPoint` albo nacisk bez podtypu.
4. Dopiero potem rozważyć SDL3.

## 2. Makieta wyglądu

Makieta: [makieta.html](makieta.html), do otwarcia w przeglądarce. To wzór wyglądu, nie kod aplikacji.

- [x] Układ minimalistyczny: narzędzia, 24 kolory, próbnik, suwak, cofnij/ponów, nowa kartka, zdjęcie, galeria, wyjście
- [x] Widok galerii z usuwaniem przez przytrzymanie
- [x] Akceptacja przed zadaniem 6 (2026-12-26)

## 3. Rdzeń rysowania

Bez egui, z testami jednostkowymi. Działa też na Linuksie.

- [x] Kartka z warstwami tła i farby oraz ich składanie
- [x] Kreska z próbek (pozycja, nacisk), z wygładzaniem pozycji i nacisku oraz krzywą nacisku
- [x] Pędzel, kredka, gumka
- [x] Wypełnianie z tolerancją
- [x] Cofnij i ponów na zmienionych fragmentach

**Gotowe, gdy:** testy potwierdzają, że gumka nie zmienia tła, wypełnianie zatrzymuje się na granicach, a cofnięcie przywraca dokładnie poprzedni obraz.

## 4. Zapis prac

- [x] Zapis i odczyt według układu ze [specyfikacji](SPEC.md#zapis-i-galeria)
- [x] Bezpieczny zapis przez plik tymczasowy, poza wątkiem interfejsu
- [x] Lista prac z miniaturami
- [x] Usuwanie do kosza (crate `trash`)

**Gotowe, gdy:** praca po zapisie i odczycie jest identyczna, a uszkodzona praca nie blokuje galerii.

## 5. Zdjęcia

- [x] Okno wyboru pliku (crate `rfd`)
- [x] JPEG i PNG z orientacją EXIF
- [x] Dopasowanie do kartki bez przycinania
- [x] **[Mac]** Wklejanie ze schowka
- [ ] Dobrać tolerancję wypełniania na prawdziwych zdjęciach
- [x] **[Mac]** HEIC przez ImageIO

**Gotowe, gdy:** pionowe zdjęcie z iPhone'a wczytuje się w całości i nieobrócone.

## 6. Aplikacja

Okno do samego rysowania powstało przed zadaniami 4 i 5.

- [x] Rysowanie na kartce piórem i myszą, przesyłanie do GPU tylko zmienionych fragmentów
- [x] Interfejs rysowania według zaakceptowanej makiety: narzędzia, grubość, kolory, cofnij i ponów
- [x] Autozapis i nowa kartka
- [x] Galeria
- [x] Przycisk Zdjęcie
- [x] Przycisk Wyjście
- [x] **[Mac]** Pełny ekran, wybór ekranu tabletu
- [ ] **[Mac]** Sprawdzić pełny ekran na tablecie jako drugim monitorze
- [x] **[Mac]** Okno wyboru pliku poprawnie działa nad pełnym ekranem

**Gotowe, gdy:** dziecko samo rysuje, wczytuje zdjęcie, zamyka aplikację i wraca do pracy.

## 7. Paczka na macOS

- [x] `Bazgroły.app` z ikoną, uruchamiana z Docka
- [ ] Próba z dzieckiem i lista poprawek

## 8. Windows

Po v1.

- [ ] Nacisk z `Event::Touch { force }`, bez podwójnych kresek z emulowanej myszy
- [ ] Test na prawdziwym tablecie
- [ ] HEIC
- [ ] Wklejanie ze schowka
