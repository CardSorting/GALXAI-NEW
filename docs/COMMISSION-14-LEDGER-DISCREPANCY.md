<!-- [LAYER: UI] -->
# Commission 14 Ledger Discrepancy Note

## Finding

The Commission 13 source package has two numeric summaries for the same named provider-limited repetitive-versus-cold-unique comparison. The initial-request count, redundant slot-time, and additional competing completion count agree. The two capacity-attribution fields differ.

| Measure | Commission 13 prose and Commission 14 brief | `COMMISSION-13-RESULTS.json` |
| --- | ---: | ---: |
| Initial provider requests | 80 → 63 | 80 → 63 |
| Redundant provider slot-time | 134,269 → 17,271 ms | 134,269 → 17,271 ms |
| Capacity released | 80,251 slot-ms | 80,595.4 slot-ms |
| Additional useful work consumption | 68,568 slot-ms | 68,666.4 slot-ms |
| Additional competing completions | 32 | 32 |

## Source precedence

The presentation and research synthesis use the per-run values in the saved machine-readable results ledger for their primary comparison: **80,595.4 released** and **68,666.4 consumed**. They retain **80,251** and **68,568** as an alternate prose summary, rather than quietly blending or replacing either pair.

The workspace contains no distinct alternate JSON ledger, run identifier, or benchmark metadata that ties the prose values to a separately reproducible run. The mismatch therefore remains unresolved. Future references should preserve the source label and avoid describing either pair as a production measurement.

## Arithmetic

Within the saved results row, released capacity minus additional useful consumption equals **11,929.0 slot-ms**. This arithmetic is a residual of that ledger's modeled allocation. It is not evidence of a real provider reservation being idle or available for sale.
