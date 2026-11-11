<!-- [LAYER: UI] -->
# GALXAI : études sur la réutilisation sélective de l’inférence et la capacité

[English](../../README.md) · [Autres langues](../../README.md)

> Cette page traduit la présentation du projet, son périmètre actuel, ses principaux résultats et le démarrage rapide. La documentation technique détaillée est principalement en anglais.

## Objectif

Déterminer quand la réutilisation sûre d’un résultat d’inférence terminé peut réduire les appels redondants au fournisseur, aider à traiter d’autres requêtes et justifier son surcoût, et quand une requête doit être exécutée directement (Direct). GALXAI est une démonstration Rust et un espace de recherche hors ligne, pas un service de production déployé.

## Périmètre actuel

- Modèles locaux de locataires, shards, pools, exécutions, files d’attente, événements et résultats.
- Les réponses du fournisseur sont générées localement ; aucune API de modèle externe n’est appelée.
- Le registre, la file, le flux d’événements et le stockage d’objets résident en mémoire et ne survivent pas à un redémarrage.
- Les rapports utilisent des entrées synthétiques ou normalisées ; ils ne constituent ni une télémétrie de production ni des économies réelles.

## Un résultat conditionnel

Dans un cas synthétique de la Commission 13 (seed 42, capacité limitée par le fournisseur), 40 requêtes cibles répétées et 40 requêtes concurrentes uniques partagent un pool de capacité modélisé :

- Direct termine 7/40 requêtes concurrentes et 15/80 au total.
- Selective GALX termine 39/40 requêtes concurrentes et 79/80 au total ; son coût GALX modélisé est de $0.003080.
- Full GALX termine aussi 79/80 requêtes ; son coût modélisé est de $0.006160.

Le nombre de requêtes concurrentes terminées passe de 7 à 39, mais le cas ne respecte pas les seuils de latence, d’échec/expiration et d’utilisation du fournisseur. Il s’agit d’une redistribution de capacité dans le modèle, pas d’un débit mesuré en production. La Commission 13 indique **$0 d’économies réalisées**. Dans un autre cas à forte volatilité de la Commission 7, le coût modélisé de Direct était inférieur à celui de Full GALX.

Consultez le [guide de l’étude des stratégies](../knowledgebase/06-execution-strategies-and-candidate-study.md), la [validation finale des affirmations](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) et les [résultats de la Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md) pour les méthodes et limites.

## Démarrage rapide

Rust stable et Node.js 20 ou ultérieur sont requis. Aucun identifiant fournisseur ni `npm install` n’est nécessaire pour la démo ou les études locales.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Consultez le [guide de démarrage](../GETTING_STARTED.md) et le [portail documentaire](../README.md) pour la suite.
