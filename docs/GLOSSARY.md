<!-- [LAYER: UI] -->
# Glossary

| Term | Meaning |
|---|---|
| **BYOK** | Bring Your Own Key. A tenant supplies a provider credential; the local model encrypts it and enforces tenant ownership, but no live provider integration is configured. |
| **Capability evidence** | Time-bounded evidence that a shard supports a provider model and required capabilities. |
| **Core** | Application orchestration and execution state machines. It depends on domain contracts, not UI. |
| **D1 ledger** | The ledger contract/model named for Cloudflare D1; current `D1Ledger` state is held in process memory and is not connected to D1. |
| **Execution run** | Lifecycle record for one logical request. It is volatile in the current in-process implementation. |
| **Infrastructure** | Adapter boundary; current ledger, object-store, queue, and provider implementations are local or simulated. |
| **Internal whisper note** | An owner-only private chat message (`is_internal: true`) stored in a CMS chat thread and redacted from visitor `GET`, SSE streams, and public message previews. |
| **JoyRide** | The name is used for a bounded workspace cache and for completed-result reuse in simulation strategies; these are related concepts but separate implementations. |
| **Lease** | A bounded reservation of shard or pool capacity for a run. |
| **PLUMBING** | Stateless, context-free low-level primitives. |
| **Pool** | Tenant-scoped workload routing configuration that references eligible shards. |
| **Shard** | Tenant-owned provider connection, credential envelope, capability evidence, and availability state. |
| **SSE** | Server-Sent Events, used to deliver live execution events to subscribers. |
| **Transactional outbox** | A record committed with a run reservation so dispatch recovery can be modeled. Current ledger and queue are volatile; process-crash durability is not provided. |
| **UI** | HTTP and CLI boundaries that capture intent, render state, and route actions through core. |
| **Unknown run** | A modeled execution with an ambiguous outcome. The local state machine does not auto-retry it; real provider billing behavior is not tested. |
| **Visitor capability token** | An opaque `vis_*` secret minted on CMS chat thread creation whose salted SHA-256 digest (`visitor_token_hash`) authorizes subsequent visitor reads, typing, seen receipts, and CSAT ratings without login accounts. |
| **Workload profile** | A specified request mix and resource constraint used in a benchmark or simulation. It is not a production workload unless measured in production. |
| **Selective bypass** | An offline study policy applying reuse to eligible work and sending other work Direct. Commission 12 and 13 implement different selectors; neither is live routing. |
| **Capacity reassignment** | Model attribution where work avoided for one request population coincides with additional completions in another population sharing a constrained resource. |
| **Synthetic result** | A seeded model output, not a production measurement, provider reservation, or invoice result. |

For state names and API errors, see the [domain model](knowledgebase/02-domain-model-and-state-machine.md) and [API reference](knowledgebase/04-api-reference-and-delivery-modes.md).
