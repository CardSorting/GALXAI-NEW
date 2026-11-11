<!-- [LAYER: UI] -->
# GALXAI: estudis sobre reutilització selectiva de la inferència i capacitat

[English](../../README.md) · [Altres llengües](../../README.md)

> Aquesta pàgina tradueix la presentació del projecte, l’abast actual, els resultats principals i l’inici ràpid. La documentació tècnica detallada és principalment en anglès.

## Objectiu

Esbrinar quan reutilitzar de manera segura un resultat d’inferència completat pot reduir les crides duplicades al proveïdor, ajudar a completar peticions diferents i justificar-ne el cost addicional; i quan convé executar una petició directament (Direct). GALXAI és una demostració en Rust i un espai de recerca fora de línia, no un servei de producció desplegat.

## Abast actual

- Models locals de tenants, shards, pools, execucions, cues, esdeveniments i resultats.
- Les respostes del proveïdor es generen localment; no es criden API externes de models.
- El ledger, la cua, el flux d’esdeveniments i el magatzem d’objectes són a la memòria del procés i no persisteixen després de reiniciar-lo.
- Els informes fan servir dades sintètiques o normalitzades; no són telemetria de producció ni estalvis reals.

## Un resultat condicionat

En un cas sintètic de Commission 13 amb seed 42 i capacitat limitada pel proveïdor, 40 peticions objectiu repetides i 40 peticions competidores úniques comparteixen un conjunt de capacitat modelat:

- Direct completa 7/40 peticions competidores i 15/80 en total.
- Selective GALX completa 39/40 peticions competidores i 79/80 en total; el cost GALX modelat és de $0.003080.
- Full GALX també completa 79/80; el cost modelat és de $0.006160.

Les peticions competidores completades augmenten de 7 a 39, però el cas no supera els límits de latència, errors/terminis i ús del proveïdor. És una redistribució de capacitat dins del model, no rendiment mesurat en producció. Commission 13 registra **$0 d’estalvi realitzat**. En un cas separat d’alta rotació de Commission 7, el cost modelat de Direct era inferior al de Full GALX.

Consulta la [guia de l’estudi d’estratègies](../knowledgebase/06-execution-strategies-and-candidate-study.md), la [validació final de les afirmacions](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) i els [resultats de Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md) per conèixer els mètodes i els límits.

## Inici ràpid

Cal Rust stable i Node.js 20 o posterior. La demostració i els estudis locals no necessiten credencials del proveïdor ni `npm install`.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Per continuar, consulta la [guia d’inici](../GETTING_STARTED.md) i el [portal de documentació](../README.md).
