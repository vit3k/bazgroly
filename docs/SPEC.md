# Specyfikacja v1

Punkty oznaczone *(założenie)* zaproponował Claude i nie były osobno omawiane. Można je zmienić bez podważania reszty.

## Cel

Aplikacja do użytku domowego dla dziecka 7+. Dziecko czyta, więc ikony mają krótkie podpisy po polsku. Obsługa ma być jasna bez instrukcji.

## Platformy i sprzęt

- v1: macOS. Docelowo: Windows. Linux nie jest celem, ale rdzeń ma się na nim budować i testować.
- Tablet z ekranem BOSTO BT-101C.
- Mysz działa w pełni, ze stałą siłą nacisku.
- Dotyk palcem i odrzucanie dłoni: poza v1 *(założenie)*.

## Kartka

- Stały rozmiar 2560x1600 px, skalowana do okna z zachowaniem proporcji.
- Dwie stałe warstwy: **tło** (biel albo zdjęcie) i **farba**. Interfejs nie używa słowa „warstwa".
- Bez zoomu w v1. Przeliczanie współrzędnych ekran-kartka jest w jednym miejscu i od razu przyjmuje skalę oraz przesunięcie, żeby zoom dało się tanio dodać.

## Narzędzia

| Narzędzie | Działanie | Nacisk zmienia |
|---|---|---|
| Pędzel | gładka kreska | krycie |
| Kredka | kreska z fakturą papieru | krycie |
| Gumka | ściera tylko farbę, nigdy zdjęcie | grubość *(założenie)* |
| Wypełnianie | zalewa obszar wybranym kolorem | nic |

- Krycie rośnie prawie równo z naciskiem, żeby łatwo było rysować lekko. Najsłabszy dotyk zostawia bladą, ale widoczną kreskę.
- Suwak płynnej grubości z podglądem.
- Wybranie koloru przy włączonej gumce przełącza na pędzel.
- 24 kolory w palecie oraz próbnik własnego koloru.

### Wypełnianie

- Granice wyznacza obraz widoczny dla dziecka, czyli tło razem z farbą.
- Tolerancja koloru ogranicza poszarpane krawędzie na zdjęciach. Wartość dobrać na prawdziwych zdjęciach.
- Wynik trafia na warstwę farby, więc gumka i cofanie działają na nim normalnie.

## Cofanie

- Cofnij i ponów, minimum 20 kroków *(założenie)*.
- Skróty: Cmd+Z albo Ctrl+Z cofa, z Shiftem ponawia.
- Obejmuje kreski, gumkę, wypełnianie i zmianę tła *(założenie)*.
- Historia nie jest zapisywana na dysku *(założenie)*.

## Zdjęcie jako tło

- Przycisk otwiera systemowe okno wyboru pliku.
- Przycisk Wklej, Cmd+V albo Ctrl+V wkleja ze schowka obraz albo skopiowany plik ze zdjęciem. Gdy go tam nie ma, widać komunikat. Na razie tylko na macOS.
- Formaty: JPEG, PNG, a na macOS także HEIC przez dekoder systemowy. HEIC na Windows później.
- Zdjęcie jest widoczne w całości i wyśrodkowane, reszta kartki pozostaje biała. Małe zdjęcie jest powiększane.
- Orientacja z EXIF jest uwzględniana.
- Nowe zdjęcie podmienia tło, farba zostaje *(założenie)*.
- Oryginalny plik nigdy nie jest zmieniany. Praca trzyma własną kopię tła.
- Nieczytelny plik: krótki komunikat, kartka bez zmian.

## Zapis i galeria

- Po uruchomieniu otwiera się ostatnia praca, a gdy galeria jest pusta, czysta kartka.
- Autozapis bez pytań i nazw: krótko po zakończeniu kreski, przy zmianie pracy i przy wyjściu.
- Gdy zapis się nie uda, u góry widać komunikat, aplikacja próbuje dalej, a Nowa kartka zostawia rysunek na ekranie.
- Uszkodzona praca nie otwiera się przy starcie. Zostaje na dysku, a w galerii ma napis zamiast miniatury.
- Galeria pokazuje miniatury, najnowsze pierwsze. Otwarcie pracy pozwala rysować dalej z zachowaniem podziału na tło i farbę.
- Nowa kartka o nic nie pyta, bieżąca praca zostaje w galerii *(założenie)*. Pustych kartek nie zapisujemy *(założenie)*. Kartka z samym zdjęciem nie jest pusta.
- Dziecko może usunąć pracę przez przytrzymanie przycisku. Praca trafia do kosza systemowego. Trzeba trzymać 1,2 s, krótsze naciśnięcie tylko podpowiada „Przytrzymaj”.
- Galerię przewija się także piórem, przez przeciąganie.

Układ plików *(założenie)*:

```text
~/Pictures/Bazgroly/
  2026-12-26_153012.png          gotowy obraz dla rodzica
  .prace/2026-12-26_153012/
    tlo.png                      tylko gdy jest zdjęcie
    farba.png                    z przezroczystością
    praca.json                   wersja formatu, daty
```

Zapis idzie do pliku tymczasowego, potem zmiana nazwy, żeby awaria nie zniszczyła pracy. Usunięcie przenosi do kosza zarówno PNG, jak i katalog pracy. Żeby praca wróciła do galerii, rodzic przenosi jej katalog z kosza z powrotem do `.prace`.

## Okno i wygląd

- Pełny ekran na najmniejszym ekranie zewnętrznym, czyli na tablecie. Gdy takiego nie ma albo tablet jest kopią ekranu, na głównym.
- Zwykły przycisk wyjścia: jedno kliknięcie, bez pytania, bo praca jest zapisana. Gdy zapis się nie uda, aplikacja zostaje otwarta z komunikatem; zamknie ją Cmd+Q.
- Styl minimalistyczny: neutralne tło, ikony liniowe z podpisami, kolory jako kółka.
- Wyraźny kursor pokazujący aktualną grubość.
- [Makieta](makieta.html) została zaakceptowana 2026-12-26 i obowiązuje przy kodowaniu interfejsu.

## Poza v1

Stemple, magia, dźwięki, tekst, kształty, druk, zoom, dotyk, obsługa wielu warstw, tłumaczenia, publiczne instalatory.
