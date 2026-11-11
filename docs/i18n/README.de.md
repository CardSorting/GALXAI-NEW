<!-- [LAYER: UI] -->
# GALXAI: Studien zu selektiver Inferenzwiederverwendung und Kapazität

[English](../../README.md) · [Weitere Sprachen](../../README.md)

> Diese Seite übersetzt die Projektübersicht, den aktuellen Umfang, zentrale Forschungsergebnisse und den Schnellstart. Die ausführliche technische Dokumentation ist derzeit überwiegend auf Englisch.

## Ziel

Untersuchen, wann die sichere Wiederverwendung eines abgeschlossenen Inferenzergebnisses doppelte Provider-Aufrufe reduzieren, weitere Anfragen ermöglichen und den zusätzlichen Aufwand rechtfertigen kann – und wann eine Anfrage direkt ausgeführt werden sollte (Direct). GALXAI ist eine Rust-Demo und ein Offline-Forschungsworkspace, kein bereitgestellter Produktionsdienst.

## Aktueller Umfang

- Lokale Modelle für Mandanten, Shards, Pools, Runs, Warteschlangen, Ereignisse und Ergebnisse.
- Provider-Antworten werden lokal erzeugt; externe Modell-APIs werden nicht aufgerufen.
- Ledger, Warteschlange, Ereignisstrom und Objektspeicher liegen im Prozessspeicher und bleiben nach einem Neustart nicht erhalten.
- Die Berichte verwenden synthetische oder normalisierte Eingaben; sie sind weder Produktions-Telemetrie noch tatsächliche Einsparungen.

## Ein bedingtes Ergebnis

In einem synthetischen Commission-13-Fall mit Seed 42 und begrenzter Provider-Kapazität teilten sich 40 wiederholte Zielanfragen und 40 eindeutige konkurrierende Anfragen einen modellierten Kapazitätspool:

- Direct schloss 7/40 konkurrierende Anfragen und insgesamt 15/80 ab.
- Selective GALX schloss 39/40 konkurrierende Anfragen und insgesamt 79/80 ab; die modellierten GALX-Kosten betrugen $0.003080.
- Full GALX schloss ebenfalls 79/80 ab; die modellierten Kosten betrugen $0.006160.

Die Zahl abgeschlossener Konkurrenzanfragen stieg von 7 auf 39. Der Fall verfehlte jedoch die Grenzwerte für Latenz, Fehler/Fristüberschreitungen und Provider-Auslastung. Das ist eine Kapazitätsverschiebung im Modell, kein gemessener Produktionsdurchsatz. Commission 13 weist **$0 realisierte Einsparungen** aus. In einem separaten High-Churn-Fall von Commission 7 waren die modellierten Direct-Kosten niedriger als bei Full GALX.

Methoden und Grenzen stehen im [Leitfaden zu den Strategiestudien](../knowledgebase/06-execution-strategies-and-candidate-study.md), in der [abschließenden Prüfung der Aussagen](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) und in den [Commission-7-Ergebnissen](../COMMISSION-7-RESEARCH-FINDINGS.md).

## Schnellstart

Erforderlich sind Rust stable und Node.js 20 oder neuer. Für Demo und lokale Studien werden keine Provider-Zugangsdaten und kein `npm install` benötigt.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Weitere Schritte finden Sie in der [Einstiegsanleitung](../GETTING_STARTED.md) und im [Dokumentationsportal](../README.md).
