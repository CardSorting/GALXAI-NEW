-- [LAYER: INFRASTRUCTURE]
-- Align D1 `execution_runs` table with Rust `ExecutionRun` canonical routing/identity fields.

ALTER TABLE execution_runs ADD COLUMN requested_provider TEXT;
ALTER TABLE execution_runs ADD COLUMN required_capabilities_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE execution_runs ADD COLUMN requested_pool_id TEXT;
