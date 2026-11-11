<!-- [LAYER: UI] -->
# Commission 12 Durability and Concurrency Validation

## Evidence available

Existing acceptance tests exercise native thread/async behavior for JoyRide and single-flight, including concurrent leader election, waiter wakeup, leader drop, timeout, shutdown, panic, stale completion, and tenant isolation. Commission 10/11 also added BroccoliDB and CAS mechanism correctness traces.

The BroccoliDB and CAS traces remain in-memory harnesses. Their tests establish coalescing, flush ordering, replay idempotency, integrity checks, tenant namespaces, reference update interleavings, and safe garbage collection in those harnesses. They do not write a durable journal, recover after process death from disk, stress concurrent CAS reference transactions, or validate a persistent garbage collector.

## Commission 12 decision

BroccoliDB and CAS are not required by the minimum candidate. Commission 12 therefore does not promote either simulator into production or disguise a test journal as production durability. Their optional-mechanism gate requires both at least $25 additional modeled net value per reference month and a durable persistence/concurrency validation pass. The current durability gate is false, so Full GALX cannot win minimum-candidate selection even where its raw cost row is marginally lower.

## Required work before enabling either mechanism

Use the actual production store interface and its chosen durable backend. Validate acknowledged writes against restart recovery, interrupted batches, concurrent readers and writers, transaction ordering, duplicate replay, backpressure, and failed persistence recovery. For CAS, validate atomic reference updates and collection against concurrent writers, crashes during reference change, tenant-scoped retrieval, and orphan reclamation. Include fault injection around commit boundaries and compare the durability contract with the backing store’s guarantees.

Until those tests run against a real persistence boundary, BroccoliDB/CAS remain optional research components and are excluded from the production candidate.
