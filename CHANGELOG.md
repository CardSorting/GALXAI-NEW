<!-- [LAYER: UI] -->
# Changelog

Behavior, interface, and documentation changes are recorded here. Entries describe repository changes and do not imply production deployment or realized customer impact.

## Unreleased

### Added

- Added contributor, security, support, roadmap, and documentation-maintenance guidance with ADR and post-mortem templates.
- Added a GALXAI-specific documentation checker and CI verification gate for required files, Markdown and config/script layer tags, relative links, indexes, and record structure.
- Added structured issue and pull request templates.

### Changed

- Overhauled repository README with open-source presentation standards: hero banners, architecture flowcharts, empirical findings matrices, interactive terminal walkthroughs, REST API reference, and curated documentation links.
- Replaced machine-specific documentation links with repository-relative links and aligned Markdown and config/script layer tags with configured ownership.
- Updated the project map and validation instructions for the current simulation and research modules.
- Clarified that research and economic outputs are modeled unless independently verified in production.

### Research artifacts

- Commission 7–15 reports and presentation artifacts are retained with their input assumptions, source traces, and stated limitations.

## 0.1.0

- Initial federated inference fabric with tenant-owned BYOK shards, workload pools, durable execution runs, and live plus durable result delivery.
- Added strict Joyzoning architecture validation and acceptance coverage for routing, isolation, failure recovery, and streaming.
