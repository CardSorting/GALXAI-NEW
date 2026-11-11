<!-- [LAYER: UI] -->
# GALXAI: estudos de reutilização seletiva de inferência e capacidade

[English](../../README.md) · [Outros idiomas](../../README.md)

> Esta página traduz a visão geral do projeto, o escopo atual, os principais resultados e o início rápido. A documentação técnica detalhada está principalmente em inglês.

## Objetivo

Descobrir quando reutilizar com segurança um resultado de inferência já concluído pode reduzir chamadas duplicadas ao provedor, ajudar a concluir outras solicitações e justificar o custo adicional — e quando é melhor executar diretamente (Direct). GALXAI é uma demonstração em Rust e um ambiente de pesquisa offline, não um serviço de produção implantado.

## Escopo atual

- Modelos locais de tenants, shards, pools, execuções, filas, eventos e resultados.
- As respostas do provedor são geradas localmente; nenhuma API externa de modelo é chamada.
- Ledger, fila, fluxo de eventos e armazenamento de objetos ficam na memória do processo e não persistem após uma reinicialização.
- Os relatórios usam entradas sintéticas ou normalizadas; não são telemetria de produção nem economia real.

## Um resultado condicionado

Em um caso sintético da Commission 13, com seed 42 e capacidade limitada pelo provedor, 40 solicitações-alvo repetidas e 40 solicitações concorrentes únicas compartilharam um pool de capacidade modelado:

- Direct concluiu 7/40 concorrentes e 15/80 solicitações no total.
- Selective GALX concluiu 39/40 concorrentes e 79/80 no total; o custo GALX modelado foi de $0.003080.
- Full GALX também concluiu 79/80; o custo modelado foi de $0.006160.

As conclusões de solicitações concorrentes subiram de 7 para 39, mas o caso não atingiu os limites de latência, falhas/prazo e utilização do provedor. Isso representa redistribuição de capacidade no modelo, não vazão medida em produção. A Commission 13 registra **$0 em economia realizada**. Em outro caso de alto churn da Commission 7, o custo modelado de Direct foi menor que o de Full GALX.

Consulte o [guia do estudo de estratégias](../knowledgebase/06-execution-strategies-and-candidate-study.md), a [validação final das alegações](../COMMISSION-15-FINAL-CLAIM-VALIDATION.md) e os [resultados da Commission 7](../COMMISSION-7-RESEARCH-FINDINGS.md) para métodos e limites.

## Início rápido

Você precisa do Rust stable e do Node.js 20 ou mais recente. A demonstração e os estudos locais não exigem credenciais de provedor nem `npm install`.

```bash
cargo build
cargo run
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

Veja o [guia de introdução](../GETTING_STARTED.md) e o [portal de documentação](../README.md) para continuar.
