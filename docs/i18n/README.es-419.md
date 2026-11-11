<!-- [LAYER: UI] -->
# GALXAI: estudios sobre reutilización selectiva de inferencia y capacidad

[English](../../README.md) · [Otros idiomas](../../README.md)

> Esta página traduce el resumen del proyecto, el alcance actual, los principales resultados y el inicio rápido. La documentación técnica detallada está principalmente en inglés.

## Objetivo

Determinar cuándo reutilizar de forma segura un resultado de inferencia ya completado puede reducir llamadas duplicadas al proveedor, ayudar a completar solicitudes distintas y justificar el costo adicional; también, cuándo conviene ejecutar una solicitud directamente (Direct). GALXAI es una demostración en Rust y un espacio de investigación sin conexión, no un servicio de producción desplegado.

## Alcance actual

- Modelos locales de tenants, shards, pools, ejecuciones, colas, eventos y resultados.
- Las respuestas del proveedor se generan localmente; no se llama a API de modelos externos.
- El ledger, la cola, el flujo de eventos y el almacén de objetos están en la memoria del proceso y no sobreviven a un reinicio.
- Los informes usan datos sintéticos o normalizados; no son telemetría de producción ni ahorros reales.

## Un resultado condicionado

En un caso sintético de Commission 13, con seed 42 y limitado por capacidad del proveedor, 40 solicitudes objetivo repetidas y 40 solicitudes competidoras únicas compartieron un grupo de capacidad modelado:

- Direct completó 7/40 solicitudes competidoras y 15/80 en total.
- Selective GALX completó 39/40 competidoras y 79/80 en total; el costo GALX modelado fue de $0.003080.
- Full GALX también completó 79/80; el costo modelado fue de $0.006160.

Las solicitudes competidoras completadas aumentaron de 7 a 39, pero el caso no cumplió los límites de latencia, fallos/vencimiento ni utilización del proveedor. Es una reasignación de capacidad dentro del modelo, no rendimiento medido en producción. Commission 13 registra **$0 de ahorro realizado**. En otro caso de alto churn de Commission 7, el costo modelado de Direct fue menor que el de Full GALX.

Consulta la [guía del estudio de estrategias](../knowledgebase/06-execution-strategies-and-candidate-study.md), la [validación final de afirmaciones](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) y los [hallazgos de Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md) para conocer métodos y límites.

## Inicio rápido

Necesitas Rust stable y Node.js 20 o posterior. No se requieren credenciales de proveedor ni `npm install` para la demo o los estudios locales.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Consulta la [guía para empezar](../GETTING_STARTED.md) y el [portal de documentación](../README.md) para continuar.
