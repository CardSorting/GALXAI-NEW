// [LAYER: CORE]
//! Synthetic Workload Generator for Zenith Commission 7.
//!
//! Generates deterministic request populations for Workloads A through J
//! using the bit-exact `DeterministicPrng`.

use crate::domain::simulation::{SyntheticRequest, WorkloadPattern};
use crate::plumbing::prng::DeterministicPrng;
use std::collections::BTreeMap;

/// Deterministic workload generator for synthetic experimentation.
pub struct WorkloadGenerator;

impl WorkloadGenerator {
    /// Generate a deterministic sequence of `count` synthetic requests according to `pattern`.
    pub fn generate(
        pattern: WorkloadPattern,
        count: usize,
        seed: u64,
        tenant_count: usize,
    ) -> Vec<SyntheticRequest> {
        let mut rng = DeterministicPrng::new(seed);
        let tenants: Vec<String> = (0..tenant_count.max(1))
            .map(|i| format!("tenant_{:02}", i + 1))
            .collect();

        match pattern {
            WorkloadPattern::UniformRandom => Self::generate_uniform(&mut rng, count, &tenants),
            WorkloadPattern::HighlyRepetitive => {
                Self::generate_repetitive(&mut rng, count, &tenants)
            }
            WorkloadPattern::Zipfian => Self::generate_zipfian(&mut rng, count, &tenants, 1.25),
            WorkloadPattern::Bursty => Self::generate_bursty(&mut rng, count, &tenants),
            WorkloadPattern::ConcurrentHotKeys => {
                Self::generate_hot_keys(&mut rng, count, &tenants)
            }
            WorkloadPattern::MultiTenant => Self::generate_multitenant(&mut rng, count, &tenants),
            WorkloadPattern::LargePayload => {
                Self::generate_large_payload(&mut rng, count, &tenants)
            }
            WorkloadPattern::HighChurn => Self::generate_high_churn(&mut rng, count, &tenants),
            WorkloadPattern::Mixed => Self::generate_mixed(&mut rng, count, &tenants),
            WorkloadPattern::Adversarial => Self::generate_adversarial(&mut rng, count, &tenants),
        }
    }

    /// Workload A: Uniform Random across 5,000 unique keys (near-zero locality).
    fn generate_uniform(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;

        for i in 0..count {
            current_tick += rng.gen_range_u64(1, 4);
            let tenant = rng.choose(tenants).unwrap_or(&tenants[0]).clone();
            let key_idx = rng.gen_range_usize(0, 5000);
            let identity = format!("key_uniform_{key_idx:05}");

            requests.push(SyntheticRequest {
                request_id: format!("req_{i:06}"),
                tenant_id: tenant,
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: rng.gen_range_usize(512, 4096),
                prompt: format!("Execute task {identity}"),
                expected_tokens: rng.gen_range_u64(50, 300) as u32,
                idempotency_key: Some(format!("idem_{i:06}")),
                workspace_id: "ws_default".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_v1_hash".to_string()),
                git_head: Some("git_rev_100".to_string()),
                runtime_version: Some("node_v20".to_string()),
                tool_version: Some("tool_v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload B: Highly Repetitive across 3 hot keys (high locality, max reuse).
    fn generate_repetitive(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;
        let tenant = tenants[0].clone();

        for i in 0..count {
            current_tick += rng.gen_range_u64(1, 3);
            let key_idx = rng.gen_range_usize(0, 2); // only 3 distinct keys
            let identity = format!("key_hot_{key_idx:02}");

            requests.push(SyntheticRequest {
                request_id: format!("req_rep_{i:06}"),
                tenant_id: tenant.clone(),
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: 1024,
                prompt: format!("Repetitive query {identity}"),
                expected_tokens: 150,
                idempotency_key: None,
                workspace_id: "ws_repetitive".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_v1".to_string()),
                git_head: Some("git_rev_main".to_string()),
                runtime_version: Some("rust_1.80".to_string()),
                tool_version: Some("tool_v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload C: Zipfian Distribution across 100 keys with power-law skew.
    fn generate_zipfian(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
        s: f64,
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;
        let tenant = tenants[0].clone();
        let key_population = 100;

        for i in 0..count {
            current_tick += rng.gen_range_u64(1, 5);
            let rank = rng.gen_zipf(key_population, s);
            let identity = format!("key_zipf_{rank:03}");

            requests.push(SyntheticRequest {
                request_id: format!("req_zipf_{i:06}"),
                tenant_id: tenant.clone(),
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: 2048,
                prompt: format!("Zipfian prompt rank {rank}"),
                expected_tokens: 120,
                idempotency_key: None,
                workspace_id: "ws_zipf".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_zipf_v1".to_string()),
                git_head: Some("git_zipf_head".to_string()),
                runtime_version: Some("runtime_standard".to_string()),
                tool_version: Some("tool_standard".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload D: Bursty Traffic (dense clusters followed by long idle intervals).
    fn generate_bursty(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;
        let mut in_burst = false;
        let mut burst_remaining = 0;

        for i in 0..count {
            if burst_remaining == 0 {
                in_burst = !in_burst;
                if in_burst {
                    burst_remaining = rng.gen_range_usize(15, 30);
                    current_tick += rng.gen_range_u64(50, 150); // quiet gap before burst
                } else {
                    burst_remaining = rng.gen_range_usize(3, 8);
                    current_tick += rng.gen_range_u64(20, 60);
                }
            }

            burst_remaining -= 1;
            if in_burst {
                // requests arrive immediately or 1 tick apart
                current_tick += rng.gen_range_u64(0, 1);
            } else {
                current_tick += rng.gen_range_u64(5, 15);
            }

            let tenant = rng.choose(tenants).unwrap_or(&tenants[0]).clone();
            let key_idx = rng.gen_range_usize(0, 10);
            let identity = format!("key_burst_{key_idx:02}");

            requests.push(SyntheticRequest {
                request_id: format!("req_burst_{i:06}"),
                tenant_id: tenant,
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: 4096,
                prompt: format!("Bursty transaction {identity}"),
                expected_tokens: 200,
                idempotency_key: None,
                workspace_id: "ws_burst".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_burst".to_string()),
                git_head: Some("git_burst".to_string()),
                runtime_version: Some("v1".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload E: Concurrent Hot Keys (many simultaneous requests at identical arrival ticks).
    fn generate_hot_keys(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let tenant = tenants[0].clone();
        let mut wave_tick = 10u64;
        let wave_size = 12;

        let mut i = 0;
        while i < count {
            let hot_key = format!("hotkey_concurrent_{:02}", (i / wave_size) % 5);
            let current_wave_count = (count - i).min(wave_size);

            for w in 0..current_wave_count {
                requests.push(SyntheticRequest {
                    request_id: format!("req_hot_{:06}", i + w),
                    tenant_id: tenant.clone(),
                    execution_identity: hot_key.clone(),
                    arrival_tick: wave_tick, // EXACT SAME TICK -> maximum concurrency & single flight
                    payload_bytes: 2048,
                    prompt: format!("Hot key prompt {hot_key} item {w}"),
                    expected_tokens: 180,
                    idempotency_key: None,
                    workspace_id: "ws_hot".to_string(),
                    generation: 1,
                    dependency_fingerprint: Some("dep_hot".to_string()),
                    git_head: Some("git_hot".to_string()),
                    runtime_version: Some("v1".to_string()),
                    tool_version: Some("v1".to_string()),
                    is_side_effecting: false,
                    relevant_file_hashes: None,
                });
            }

            i += current_wave_count;
            wave_tick += rng.gen_range_u64(20, 50); // next wave arrives later
        }
        requests
    }

    /// Workload F: Multi-Tenant Isolation with identical content across tenants.
    fn generate_multitenant(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;

        for i in 0..count {
            current_tick += rng.gen_range_u64(1, 3);
            let tenant = tenants[i % tenants.len()].clone();
            // All tenants use the EXACT same execution identity and prompt
            let shared_key = format!("shared_report_{:02}", i % 5);

            requests.push(SyntheticRequest {
                request_id: format!("req_mt_{i:06}"),
                tenant_id: tenant,
                execution_identity: shared_key.clone(),
                arrival_tick: current_tick,
                payload_bytes: 4096,
                prompt: format!("Multi-tenant isolated prompt {shared_key}"),
                expected_tokens: 150,
                idempotency_key: None,
                workspace_id: "ws_mt".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_mt".to_string()),
                git_head: Some("git_mt".to_string()),
                runtime_version: Some("v1".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload G: Large Payload Distribution testing CAS and data movement.
    fn generate_large_payload(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;
        let tenant = tenants[0].clone();

        // 4 distinct payload sizes: 1KB, 32KB, 256KB, 1MB
        let sizes = [1024, 32 * 1024, 256 * 1024, 1024 * 1024];

        for i in 0..count {
            current_tick += rng.gen_range_u64(2, 6);
            let size = sizes[rng.gen_range_usize(0, sizes.len() - 1)];
            // Repeated payloads for CAS deduplication
            let payload_pool_idx = rng.gen_range_usize(0, 8);
            let identity = format!("key_payload_{payload_pool_idx:02}_{size}");

            requests.push(SyntheticRequest {
                request_id: format!("req_lp_{i:06}"),
                tenant_id: tenant.clone(),
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: size,
                prompt: format!("Large payload processing {identity} with size {size}"),
                expected_tokens: 300,
                idempotency_key: None,
                workspace_id: "ws_lp".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_lp".to_string()),
                git_head: Some("git_lp".to_string()),
                runtime_version: Some("v1".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload H: High-Churn Distribution (rapid identity turnover & eviction).
    fn generate_high_churn(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;
        let tenant = tenants[0].clone();

        for i in 0..count {
            current_tick += rng.gen_range_u64(1, 2);
            // Every request is almost entirely unique, high eviction pressure
            let identity = format!("churn_key_{i:06}_{}", rng.next_u32());

            requests.push(SyntheticRequest {
                request_id: format!("req_churn_{i:06}"),
                tenant_id: tenant.clone(),
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: rng.gen_range_usize(1024, 8192),
                prompt: format!("Churn prompt {identity}"),
                expected_tokens: 100,
                idempotency_key: None,
                workspace_id: "ws_churn".to_string(),
                generation: i as u64,
                dependency_fingerprint: Some(format!("dep_{i}")),
                git_head: Some(format!("git_{i}")),
                runtime_version: Some("v1".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting: false,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload I: Mixed Workload combining repetitive, bursty, hot-keys, and multi-tenant.
    fn generate_mixed(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;

        for i in 0..count {
            let roll = rng.next_f64();
            let tenant = rng.choose(tenants).unwrap_or(&tenants[0]).clone();

            let (identity, arrival_gap, payload_bytes, is_side_effecting) = if roll < 0.35 {
                // 35% highly repetitive hot keys
                (
                    format!("mixed_hot_{}", rng.gen_range_usize(0, 3)),
                    2,
                    2048,
                    false,
                )
            } else if roll < 0.65 {
                // 30% zipfian
                let rank = rng.gen_zipf(50, 1.2);
                (format!("mixed_zipf_{rank}"), 3, 4096, false)
            } else if roll < 0.85 {
                // 20% bursty concurrent
                (
                    format!("mixed_burst_{}", rng.gen_range_usize(0, 2)),
                    0,
                    1024,
                    false,
                )
            } else if roll < 0.95 {
                // 10% large payload
                (
                    format!("mixed_large_{}", rng.gen_range_usize(0, 5)),
                    5,
                    256 * 1024,
                    false,
                )
            } else {
                // 5% side-effecting tool calls (must bypass reuse)
                (format!("mixed_tool_{i}"), 4, 1024, true)
            };

            current_tick += arrival_gap;

            requests.push(SyntheticRequest {
                request_id: format!("req_mix_{i:06}"),
                tenant_id: tenant,
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes,
                prompt: format!("Mixed workload prompt {identity}"),
                expected_tokens: 150,
                idempotency_key: None,
                workspace_id: "ws_mixed".to_string(),
                generation: 1,
                dependency_fingerprint: Some("dep_mix".to_string()),
                git_head: Some("git_mix".to_string()),
                runtime_version: Some("v1".to_string()),
                tool_version: Some("v1".to_string()),
                is_side_effecting,
                relevant_file_hashes: None,
            });
        }
        requests
    }

    /// Workload J: Adversarial Distribution (context drift, stale entries, mutations).
    fn generate_adversarial(
        rng: &mut DeterministicPrng,
        count: usize,
        tenants: &[String],
    ) -> Vec<SyntheticRequest> {
        let mut requests = Vec::with_capacity(count);
        let mut current_tick = 0u64;

        for i in 0..count {
            current_tick += rng.gen_range_u64(1, 3);
            let tenant = rng.choose(tenants).unwrap_or(&tenants[0]).clone();
            let identity = format!("adv_key_{:02}", i % 5);

            // Adversarial drift: every request may change git_head, runtime, or tools
            let git_head = if rng.gen_bool(0.3) {
                Some(format!("git_drift_{i}"))
            } else {
                Some("git_stable".to_string())
            };

            let runtime_ver = if rng.gen_bool(0.2) {
                Some(format!("rt_drift_{i}"))
            } else {
                Some("rt_v1".to_string())
            };

            let mut file_hashes = BTreeMap::new();
            file_hashes.insert(
                "src/main.rs".to_string(),
                if rng.gen_bool(0.25) {
                    format!("hash_mutated_{i}")
                } else {
                    "hash_constant".to_string()
                },
            );

            requests.push(SyntheticRequest {
                request_id: format!("req_adv_{i:06}"),
                tenant_id: tenant,
                execution_identity: identity.clone(),
                arrival_tick: current_tick,
                payload_bytes: 4096,
                prompt: format!("Adversarial prompt {identity}"),
                expected_tokens: 180,
                idempotency_key: None,
                workspace_id: "ws_adv".to_string(),
                generation: (i / 10) as u64,
                dependency_fingerprint: Some("dep_adv".to_string()),
                git_head,
                runtime_version: runtime_ver,
                tool_version: Some("tool_v1".to_string()),
                is_side_effecting: rng.gen_bool(0.15),
                relevant_file_hashes: Some(file_hashes),
            });
        }
        requests
    }
}
