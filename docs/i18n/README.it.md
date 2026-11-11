<!-- [LAYER: UI] -->
# GALXAI: studi sul riuso selettivo dell’inferenza e sulla capacità

[English](../../README.md) · [Altre lingue](../../README.md)

> Questa pagina traduce la panoramica del progetto, l’ambito attuale, i principali risultati e l’avvio rapido. La documentazione tecnica dettagliata è attualmente soprattutto in inglese.

## Obiettivo

Capire quando riutilizzare in sicurezza un risultato di inferenza completato può ridurre le richieste duplicate al provider, aiutare a completare richieste diverse e giustificare il costo aggiuntivo, e quando invece è meglio eseguire una richiesta direttamente (Direct). GALXAI è una demo Rust e un ambiente di ricerca offline, non un servizio di produzione distribuito.

## Ambito attuale

- Modelli locali di tenant, shard, pool, esecuzioni, code, eventi e risultati.
- Le risposte del provider vengono generate localmente; non vengono chiamate API esterne dei modelli.
- Registro, coda, flusso di eventi e archivio di oggetti sono nella memoria del processo e non sopravvivono a un riavvio.
- I rapporti usano dati sintetici o normalizzati; non sono telemetria di produzione né risparmi reali.

## Un risultato condizionato

In un caso sintetico Commission 13 con seed 42 e capacità del provider limitata, 40 richieste ripetute e 40 richieste concorrenti uniche condividono un pool di capacità modellato:

- Direct completa 7/40 richieste concorrenti e 15/80 richieste totali.
- Selective GALX completa 39/40 richieste concorrenti e 79/80 totali; il costo GALX modellato è $0.003080.
- Anche Full GALX completa 79/80; il costo modellato è $0.006160.

Le richieste concorrenti completate passano da 7 a 39, ma il caso non supera le soglie di latenza, errori/scadenze e utilizzo del provider. È una riallocazione di capacità nel modello, non throughput misurato in produzione. Commission 13 riporta **$0 di risparmi realizzati**. In un diverso caso ad alto churn di Commission 7, il costo modellato di Direct è inferiore a quello di Full GALX.

Metodi e limiti sono descritti nella [guida allo studio delle strategie](../knowledgebase/06-execution-strategies-and-candidate-study.md), nella [validazione finale delle affermazioni](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) e nei [risultati di Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md).

## Avvio rapido

Servono Rust stable e Node.js 20 o versioni successive. Per la demo e gli studi locali non servono credenziali del provider né `npm install`.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Per continuare, consulta la [guida introduttiva](../GETTING_STARTED.md) e il [portale della documentazione](../README.md).
