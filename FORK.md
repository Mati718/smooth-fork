# Zmiany w Smooth Fork

To, co jest pod numerem wersji, staje się opisem jej wydania, a program pokazuje to przed aktualizacją. Zmiany z oryginalnego Smootha
są w [CHANGELOG.md](CHANGELOG.md).

## 0.7.1-2

### Naprawione

- Kropki włączonych aplikacji są znowu pod ikonami, gdy pasek jest na górze ekranu. W 0.7.1-1 były nad nimi.

## 0.7.1-1

Fork stoi teraz na Smoothie 0.7.1. Pełna lista jego nowości jest w [CHANGELOG.md](CHANGELOG.md), większość włącza się w ustawieniach.

### Nowe

- Pasek może stać pionowo przy boku ekranu i mieć wyspy po lewej i prawej stronie.
- Aplikacje na pasku pokazują liczbę nieprzeczytanych i postęp kopiowania, a pliki można na nie upuszczać.
- Kafelki w szybkich ustawieniach można wybierać i układać. „Cisza” i „Nie przeszkadzać” nadal są osobno.
- Tekst piosenki w panelu muzyki, foldery w Starcie, stoper, wirtualne pulpity, wyspa karty graficznej, wyszukiwarka w ustawieniach.
- Lista zadań, notatek i powiadomień rośnie, gdy jest na nią miejsce na ekranie.

### Zmienione

- Lista skopiowanych rzeczy jest na dysku zaszyfrowana. Po powrocie do 0.6 zaczęłaby się od pustej.

### Naprawione

- Pierwsze powiadomienie po uruchomieniu komputera nie pokazuje się już w rogu ekranu w dymku Windows, tylko na pigułce, jak następne.

## 0.6.0-14

### Nowe

- Mikser głośności rozwija się i zwija płynnie: góra panelu odjeżdża, dolny rządek stoi w miejscu, a między nimi kafelki ustępują liście.
- Zmiana zakładki w panelu z notatkami i listą zadań jest animowana: podświetlenie sunie pod wybraną nazwę, a lista wjeżdża z jej strony. Podświetlenie sunie
  też w innych takich przełącznikach, np. w schowku.

## 0.6.0-13

### Naprawione

- Wpisanie „ą” nie kasuje już tekstu w notatkach ani w innych polach. Prawy Alt był brany za Ctrl, więc „ą” zaznaczało całość jak Ctrl+A,
  a „ć” i „ź” kopiowały i wycinały zaznaczony tekst.

## 0.6.0-12

### Nowe

- Obok suwaka głośności jest liczba od 0 do 100, w szybkich ustawieniach i w panelu muzyki. Pigułka i mikser już ją pokazywały.

## 0.6.0-11

### Nowe

- „Szybkie notatki” obok listy zadań i powiadomień. Notatka zostaje, dopóki jej nie usuniesz, także po ponownym uruchomieniu komputera.
  Zapisuje się po naciśnięciu Enter albo po zamknięciu panelu. Kliknięcie w notatkę pozwala ją zmienić, a obok są guziki kopiowania
  i usuwania. Zakładkę można wyłączyć w ustawieniach, na stronie panelu głównego.

## 0.6.0-10

### Naprawione

- Powiadomienie Windows nie miga już w rogu ekranu, zanim pojawi się w pigułce.
- Gdy kilka powiadomień Windows czeka na odpowiedź, np. z Zabezpieczeń Windows, kolejne nie wyciąga ich wszystkich na ekran.

## 0.6.0-9

### Nowe

- Kalendarz ma guzik, który rozwija go z tygodnia na cały miesiąc i z powrotem. Na niskim ekranie listy nad nim ustępują mu miejsca.
- Mikser głośności rozszerza się tak, żeby pokazać wszystkie programy bez przewijania. Tak samo strona „Dźwięk”. Przewija się dopiero,
  gdy lista nie mieści się na ekranie.

## 0.6.0-8

### Naprawione

- „Cisza” zawsze pokazuje powiadomienia w pigułce. Wcześniej, gdy było też włączone „Nie przeszkadzać”, nie było ich widać. Teraz włączenie
  jednego wyłącza drugie.

## 0.6.0-7

### Nowe

- „Cisza” i „Nie przeszkadzać” to teraz dwa osobne kafelki. „Cisza” wyłącza tylko dźwięk powiadomień Windows, a one same dalej się pokazują.
  „Nie przeszkadzać” wyłącza powiadomienia. Kto miał włączoną „Ciszę”, ma teraz włączone „Nie przeszkadzać”.

### Lepsze

- Limity ChatGPT są podpisane „ChatGPT”, a nie „Codex”.

## 0.6.0-6

### Lepsze

- Tryb cichy i skupienie wyciszają też dźwięki powiadomień Windows. Po ich wyłączeniu albo po zamknięciu programu wszystko wraca do
  poprzedniego stanu.

## 0.6.0-5

### Lepsze

- Po zmianie wielkości ikon na pasku odstępy między nimi się dopasowują: małe nie stoją już daleko od siebie, a duże nie są ściśnięte.

## 0.6.0-4

### Nowe

- Aktualizacje pojawiają się w programie: pigułka mówi o nowej wersji, a po kliknięciu „Zaktualizuj” program sam się podmienia. Można to
  wyłączyć w Ustawienia → O programie.

### Lepsze

- Limity ChatGPT są aktualne: Smooth pyta o nie Codex, zamiast czytać stare zapisy. Wyczerpany limit zawsze pokazuje 100%.
- Ukryte dymki Windows już się nie pojawiają, a powiadomienie od razu jest w pigułce. Połączenia i alarmy zachowują swoje przyciski.
- Okna wciągają się także na ekranie, na którym nie ma paska.
