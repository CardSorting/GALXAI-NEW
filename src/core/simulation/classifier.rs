// [LAYER: CORE]
//! Predictive Workload Observation and Probabilistic Classification Module.
//!
//! Maintains bounded sliding observation windows, extracts multi-dimensional statistical
//! features (key reuse, temporal locality, Zipfian concentration, entropy, volatility,
//! arrival burstiness), and estimates probabilistic workload distributions with explicit
//! decision-overhead CPU and memory accounting.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::domain::predictive::{
    DecisionOverheadAccounting, ProbabilisticClassification, WorkloadFeatures,
};
use crate::domain::simulation::{SyntheticRequest, WorkloadPattern};

#[derive(Debug, Clone)]
struct WindowSample {
    key: String,
    tenant_id: String,
    payload_fingerprint: u64,
    arrival_tick: u64,
    payload_bytes: usize,
    had_concurrent_flight: bool,
    had_fault: bool,
}

/// Bounded sliding-window workload classifier.
#[derive(Debug, Clone)]
pub struct WorkloadClassifier {
    window_capacity: usize,
    samples: VecDeque<WindowSample>,
    key_frequencies: HashMap<String, usize>,
    tenant_frequencies: HashMap<String, usize>,
    payload_frequencies: HashMap<u64, usize>,
    active_in_flight_keys: HashSet<String>,
    last_observation_tick: Option<u64>,
    pub overhead: DecisionOverheadAccounting,
}

impl WorkloadClassifier {
    /// Create a new classifier with the specified observation window capacity.
    pub fn new(window_capacity: usize) -> Self {
        let cap = window_capacity.clamp(5, 500);
        Self {
            window_capacity: cap,
            samples: VecDeque::with_capacity(cap),
            key_frequencies: HashMap::new(),
            tenant_frequencies: HashMap::new(),
            payload_frequencies: HashMap::new(),
            active_in_flight_keys: HashSet::new(),
            last_observation_tick: None,
            overhead: DecisionOverheadAccounting::default(),
        }
    }

    /// Observe a new request arrival and record its characteristics.
    pub fn observe_arrival(&mut self, req: &SyntheticRequest, is_in_flight: bool) {
        self.overhead.observation_cpu_units += 1 + ((req.prompt.len() as u64 + 1023) / 1024);
        self.overhead.policy_evaluations += 1;

        if let Some(previous_tick) = self.last_observation_tick {
            self.overhead.memory_tracking_byte_ticks =
                self.overhead.memory_tracking_byte_ticks.saturating_add(
                    self.overhead
                        .memory_tracking_bytes
                        .saturating_mul(req.arrival_tick.saturating_sub(previous_tick)),
                );
        }
        self.last_observation_tick = Some(req.arrival_tick);

        if is_in_flight {
            self.active_in_flight_keys
                .insert(req.execution_identity.clone());
        }

        let mut payload_fingerprint = 0xcbf29ce484222325u64;
        for byte in req.prompt.as_bytes() {
            payload_fingerprint ^= *byte as u64;
            payload_fingerprint = payload_fingerprint.wrapping_mul(0x100000001b3);
        }
        let sample = WindowSample {
            key: format!("{}:{}", req.tenant_id, req.execution_identity),
            tenant_id: req.tenant_id.clone(),
            payload_fingerprint,
            arrival_tick: req.arrival_tick,
            payload_bytes: req.payload_bytes,
            had_concurrent_flight: is_in_flight,
            had_fault: false,
        };

        // If window is at capacity, pop oldest sample and decrement frequencies
        if self.samples.len() >= self.window_capacity {
            if let Some(old) = self.samples.pop_front() {
                if let Some(cnt) = self.key_frequencies.get_mut(&old.key) {
                    *cnt = cnt.saturating_sub(1);
                    if *cnt == 0 {
                        self.key_frequencies.remove(&old.key);
                    }
                }
                if let Some(cnt) = self.tenant_frequencies.get_mut(&old.tenant_id) {
                    *cnt = cnt.saturating_sub(1);
                    if *cnt == 0 {
                        self.tenant_frequencies.remove(&old.tenant_id);
                    }
                }
                if let Some(cnt) = self.payload_frequencies.get_mut(&old.payload_fingerprint) {
                    *cnt = cnt.saturating_sub(1);
                    if *cnt == 0 {
                        self.payload_frequencies.remove(&old.payload_fingerprint);
                    }
                }
            }
        }

        *self
            .key_frequencies
            .entry(format!("{}:{}", req.tenant_id, req.execution_identity))
            .or_insert(0) += 1;
        *self
            .tenant_frequencies
            .entry(req.tenant_id.clone())
            .or_insert(0) += 1;
        *self
            .payload_frequencies
            .entry(payload_fingerprint)
            .or_insert(0) += 1;
        self.samples.push_back(sample);

        // Account for memory tracking bytes
        self.overhead.memory_tracking_bytes = ((self.samples.len() * 64)
            + (self.key_frequencies.len() * 48)
            + (self.tenant_frequencies.len() * 32)
            + (self.payload_frequencies.len() * 24))
            as u64;
    }

    /// Close the final memory-time interval when the virtual simulation ends.
    pub fn finish(&mut self, final_tick: u64) {
        if let Some(previous_tick) = self.last_observation_tick.take() {
            self.overhead.memory_tracking_byte_ticks =
                self.overhead.memory_tracking_byte_ticks.saturating_add(
                    self.overhead
                        .memory_tracking_bytes
                        .saturating_mul(final_tick.saturating_sub(previous_tick)),
                );
        }
    }

    /// Record when an in-flight key finishes execution.
    pub fn release_flight(&mut self, key: &str) {
        self.active_in_flight_keys.remove(key);
    }

    /// Record an execution outcome fault.
    pub fn record_fault(&mut self) {
        if let Some(back) = self.samples.back_mut() {
            back.had_fault = true;
        }
    }

    /// Extract statistical features from the current bounded window.
    pub fn extract_features(&mut self) -> WorkloadFeatures {
        self.overhead.feature_extraction_cpu_units += 2;
        let n = self.samples.len();
        if n == 0 {
            return WorkloadFeatures::default();
        }

        let unique_keys = self.key_frequencies.len();
        let unique_tenants = self.tenant_frequencies.len();

        // 1. Key Reuse Probability
        let mut seen_keys = HashSet::new();
        let mut repeat_count = 0usize;
        for s in &self.samples {
            if !seen_keys.insert(&s.key) {
                repeat_count += 1;
            }
        }
        let key_reuse_probability = if n > 1 {
            (repeat_count as f64) / ((n - 1) as f64)
        } else {
            0.0
        };

        let mut seen_payloads = HashSet::new();
        let payload_repeats = self
            .samples
            .iter()
            .filter(|sample| !seen_payloads.insert(sample.payload_fingerprint))
            .count();
        let payload_reuse_probability = if n > 1 {
            payload_repeats as f64 / (n - 1) as f64
        } else {
            0.0
        };

        // 2. Temporal Locality (mean of 1 / distance for repeat occurrences)
        let mut last_seen_index: HashMap<&str, usize> = HashMap::new();
        let mut locality_sum = 0.0f64;
        let mut locality_count = 0usize;
        for (idx, s) in self.samples.iter().enumerate() {
            if let Some(prev) = last_seen_index.get(s.key.as_str()) {
                let dist = idx.saturating_sub(*prev);
                if dist > 0 {
                    locality_sum += 1.0 / (dist as f64);
                    locality_count += 1;
                }
            }
            last_seen_index.insert(&s.key, idx);
        }
        let temporal_locality_score = if locality_count > 0 {
            (locality_sum / locality_count as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // 3. Hot-Key Concentration (top 10% keys frequency share)
        let mut freqs: Vec<usize> = self.key_frequencies.values().copied().collect();
        freqs.sort_unstable_by(|a, b| b.cmp(a));
        let top_k_count = ((unique_keys as f64 * 0.10).ceil() as usize).max(1);
        let top_k_sum: usize = freqs.iter().take(top_k_count).sum();
        let hot_key_concentration = (top_k_sum as f64) / (n as f64);
        let tenant_concentration =
            self.tenant_frequencies.values().copied().max().unwrap_or(0) as f64 / n as f64;

        // 4. Normalized Shannon Entropy [0.0, 1.0]
        let mut entropy = 0.0f64;
        let n_f64 = n as f64;
        for &f in &freqs {
            if f > 0 {
                let p = (f as f64) / n_f64;
                entropy -= p * p.ln();
            }
        }
        let max_entropy = (unique_keys as f64).ln().max(1e-9);
        let frequency_entropy = if unique_keys > 1 {
            (entropy / max_entropy).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // 5. Workload Volatility (rate of newly introduced keys in 2nd half of window)
        let half = n / 2;
        let volatility_rate = if half > 0 {
            let first_half_keys: HashSet<&str> = self
                .samples
                .iter()
                .take(half)
                .map(|s| s.key.as_str())
                .collect();
            let mut new_keys_in_second_half = 0usize;
            for s in self.samples.iter().skip(half) {
                if !first_half_keys.contains(s.key.as_str()) {
                    new_keys_in_second_half += 1;
                }
            }
            (new_keys_in_second_half as f64) / ((n - half) as f64)
        } else {
            1.0
        };

        // 6. Arrival Burstiness (coefficient of variation of inter-arrival ticks)
        let mut inter_arrivals = Vec::with_capacity(n.saturating_sub(1));
        for i in 1..n {
            let delta = self.samples[i]
                .arrival_tick
                .saturating_sub(self.samples[i - 1].arrival_tick);
            inter_arrivals.push(delta as f64);
        }
        let arrival_burstiness = if inter_arrivals.len() > 1 {
            let mean = inter_arrivals.iter().sum::<f64>() / inter_arrivals.len() as f64;
            if mean > 0.0 {
                let variance = inter_arrivals
                    .iter()
                    .map(|d| (d - mean).powi(2))
                    .sum::<f64>()
                    / inter_arrivals.len() as f64;
                (variance.sqrt() / mean).clamp(0.0, 10.0)
            } else {
                // If mean delta is 0 (all simultaneous arrivals), burstiness is high
                2.5
            }
        } else {
            0.0
        };

        // 7. Concurrency Overlap Rate
        let mut last_key_arrival: HashMap<&str, u64> = HashMap::new();
        let mut concurrent_count = 0usize;
        for sample in &self.samples {
            let inferred_overlap = last_key_arrival
                .get(sample.key.as_str())
                .map(|last_tick| sample.arrival_tick.saturating_sub(*last_tick) < 45)
                .unwrap_or(false);
            if sample.had_concurrent_flight || inferred_overlap {
                concurrent_count += 1;
            }
            last_key_arrival.insert(sample.key.as_str(), sample.arrival_tick);
        }
        let concurrency_overlap_rate = (concurrent_count as f64) / n_f64;

        // 8. Payload Statistics
        let payload_sum: usize = self.samples.iter().map(|s| s.payload_bytes).sum();
        let mean_payload_bytes = (payload_sum as f64) / n_f64;
        let payload_var = self
            .samples
            .iter()
            .map(|s| {
                let diff = s.payload_bytes as f64 - mean_payload_bytes;
                diff * diff
            })
            .sum::<f64>()
            / n_f64;

        // 9. Observed Fault Rate
        let fault_count = self.samples.iter().filter(|s| s.had_fault).count();
        let observed_fault_rate = (fault_count as f64) / n_f64;

        WorkloadFeatures {
            window_size: self.window_capacity,
            unique_key_count: unique_keys,
            unique_tenant_count: unique_tenants,
            total_requests: n,
            key_reuse_probability,
            temporal_locality_score,
            hot_key_concentration,
            payload_reuse_probability,
            tenant_concentration,
            frequency_entropy,
            volatility_rate,
            arrival_burstiness,
            concurrency_overlap_rate,
            mean_payload_bytes,
            payload_variance: payload_var,
            observed_fault_rate,
        }
    }

    /// Classify the workload probabilistically across Workloads A through J.
    pub fn classify(&mut self) -> ProbabilisticClassification {
        self.overhead.classification_cpu_units += 3;
        self.overhead.reclassifications += 1;
        let features = self.extract_features();

        let mut scores: BTreeMap<WorkloadPattern, f64> = BTreeMap::new();

        // 1. Uniform Random (Workload A): High entropy, near-zero reuse, low concentration, high volatility
        let d_uniform = (1.0 - features.frequency_entropy).powi(2)
            + features.key_reuse_probability.powi(2)
            + features.hot_key_concentration.powi(2)
            + (1.0 - features.volatility_rate).powi(2);
        scores.insert(WorkloadPattern::UniformRandom, (-d_uniform * 2.5).exp());

        // 2. Highly Repetitive (Workload B): High reuse, low entropy, high concentration, low volatility
        let d_repetitive = (1.0 - features.key_reuse_probability).powi(2)
            + features.frequency_entropy.powi(2)
            + (1.0 - features.hot_key_concentration).powi(2)
            + features.volatility_rate.powi(2);
        scores.insert(
            WorkloadPattern::HighlyRepetitive,
            (-d_repetitive * 2.5).exp(),
        );

        // 3. Zipfian (Workload C): Moderate/high concentration, moderate entropy, moderate reuse
        let d_zipf = (0.60 - features.hot_key_concentration).powi(2)
            + (0.65 - features.frequency_entropy).powi(2)
            + (0.45 - features.key_reuse_probability).powi(2);
        scores.insert(WorkloadPattern::Zipfian, (-d_zipf * 3.0).exp());

        // 4. Bursty (Workload D): Clustered arrival intervals (high burstiness CV)
        let d_bursty = if features.arrival_burstiness > 0.8 {
            0.1
        } else {
            (0.8 - features.arrival_burstiness).powi(2) * 2.0
        };
        scores.insert(WorkloadPattern::Bursty, (-d_bursty * 2.5).exp());

        // 5. Concurrent Hot Keys (Workload E): High concurrency overlap
        let d_hotkeys = if features.concurrency_overlap_rate > 0.25 {
            (1.0 - features.concurrency_overlap_rate).powi(2) * 0.5
        } else {
            (0.5 - features.concurrency_overlap_rate).powi(2) * 2.5
        };
        scores.insert(WorkloadPattern::ConcurrentHotKeys, (-d_hotkeys * 2.5).exp());

        // 6. Multi-Tenant (Workload F): Multiple tenants active in window
        let tenant_count = features.unique_tenant_count;
        let d_tenant: f64 = if tenant_count >= 2 { 0.1 } else { 1.5 };
        scores.insert(WorkloadPattern::MultiTenant, (-d_tenant * 2.5).exp());

        // 7. Large Payload (Workload G): Average payload > 10 KB
        let d_payload = if features.mean_payload_bytes > 8192.0 {
            0.05
        } else {
            (8192.0 - features.mean_payload_bytes).max(0.0) / 4096.0
        };
        scores.insert(WorkloadPattern::LargePayload, (-d_payload * 2.5).exp());

        // 8. High Churn (Workload H): High volatility, low reuse, high entropy
        let d_churn = (1.0 - features.volatility_rate).powi(2)
            + features.key_reuse_probability.powi(2)
            + (0.8 - features.frequency_entropy).powi(2);
        scores.insert(WorkloadPattern::HighChurn, (-d_churn * 2.5).exp());

        // 9. Mixed (Workload I): Intermediate values across features
        let d_mixed = (0.5 - features.key_reuse_probability).powi(2)
            + (0.5 - features.frequency_entropy).powi(2)
            + (0.5 - features.volatility_rate).powi(2);
        scores.insert(WorkloadPattern::Mixed, (-d_mixed * 2.0).exp());

        // 10. Adversarial (Workload J): Elevated fault rate
        let d_adv: f64 = if features.observed_fault_rate > 0.05 {
            0.05
        } else {
            1.8
        };
        scores.insert(WorkloadPattern::Adversarial, (-d_adv * 2.5).exp());

        // Normalize probabilities
        let total_score: f64 = scores.values().sum();
        let mut probabilities = BTreeMap::new();
        let mut best_pattern = WorkloadPattern::UniformRandom;
        let mut best_prob = 0.0f64;

        for (pattern, score) in scores {
            let prob = if total_score > 0.0 {
                score / total_score
            } else {
                0.1
            };
            if prob > best_prob {
                best_prob = prob;
                best_pattern = pattern;
            }
            probabilities.insert(format!("{:?}", pattern), prob);
        }

        ProbabilisticClassification {
            primary_pattern: best_pattern,
            confidence: best_prob.clamp(0.0, 1.0),
            probabilities,
            features,
        }
    }
}
