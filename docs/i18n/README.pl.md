<!-- [LAYER: UI] -->
# GALXAI: badania nad selektywnym ponownym użyciem inferencji i przepustowością

[English](../../README.md) · [Inne języki](../../README.md)

> Ta strona tłumaczy opis projektu, obecny zakres, główne wyniki badań i szybki start. Szczegółowa dokumentacja techniczna jest obecnie głównie w języku angielskim.

## Cel

Ustalić, kiedy bezpieczne ponowne użycie ukończonego wyniku inferencji może ograniczyć powtarzające się żądania do dostawcy, pomóc w realizacji innych żądań i uzasadnić dodatkowy koszt — oraz kiedy lepiej wykonać żądanie bezpośrednio (Direct). GALXAI to demonstracja w Rust i środowisko badań offline, a nie wdrożona usługa produkcyjna.

## Obecny zakres

- Lokalne modele tenantów, shardów, pul, uruchomień, kolejek, zdarzeń i wyników.
- Odpowiedzi dostawcy są generowane lokalnie; nie są wywoływane zewnętrzne API modeli.
- Rejestr, kolejka, strumień zdarzeń i magazyn obiektów działają w pamięci procesu i nie przetrwają jego restartu.
- Raporty wykorzystują dane syntetyczne lub znormalizowane; nie są telemetrią produkcyjną ani rzeczywistymi oszczędnościami.

## Warunkowy wynik

W jednym syntetycznym przypadku Commission 13 z seed 42 i ograniczeniem pojemności dostawcy 40 powtarzanych żądań docelowych oraz 40 unikalnych żądań konkurencyjnych korzystało ze wspólnej, modelowanej puli zasobów:

- Direct ukończył 7/40 żądań konkurencyjnych i łącznie 15/80.
- Selective GALX ukończył 39/40 konkurencyjnych i łącznie 79/80; modelowany koszt GALX wyniósł $0.003080.
- Full GALX również ukończył 79/80; modelowany koszt wyniósł $0.006160.

Liczba ukończonych żądań konkurencyjnych wzrosła z 7 do 39, ale przypadek nie spełnił progów opóźnienia, błędów/przekroczeń czasu ani wykorzystania dostawcy. To przesunięcie zasobów w modelu, a nie zmierzona przepustowość produkcyjna. Commission 13 wykazuje **$0 zrealizowanych oszczędności**. W osobnym przypadku dużej zmienności z Commission 7 modelowany koszt Direct był niższy niż Full GALX.

Metody i ograniczenia opisują [przewodnik po badaniu strategii](../knowledgebase/06-execution-strategies-and-candidate-study.md), [końcowa weryfikacja tez](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) oraz [wyniki Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md).

## Szybki start

Wymagane są Rust stable i Node.js 20 lub nowszy. Lokalna demonstracja i badania nie wymagają danych uwierzytelniających dostawcy ani `npm install`.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Więcej informacji zawierają [przewodnik dla początkujących](../GETTING_STARTED.md) i [portal dokumentacji](../README.md).
