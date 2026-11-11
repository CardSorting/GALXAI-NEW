// [LAYER: CORE]
//! Single-Flight Request Coordination Simulation Subsystem.
//!
//! Models leader election, waiter coalescing, leader failover, condvar timeout,
//! late completion races, and graceful shutdown according to native GALX single-flight semantics.

use std::collections::HashMap;

/// Outcome of entering the single-flight coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SingleFlightEntryResult {
    /// Request became the leader responsible for executing the work.
    ElectedLeader { leader_run_id: String },
    /// Request attached as a waiter to an existing in-flight leader.
    JoinedWait { leader_run_id: String },
    /// Request bypassed single-flight (side-effecting or shut down).
    Bypass,
}

#[derive(Debug, Clone)]
struct ActiveFlightSim {
    leader_run_id: String,
    created_tick: u64,
    waiters: Vec<String>, // waiter request_ids
}

/// Simulated single-flight coordinator.
#[derive(Debug, Default)]
pub struct SingleFlightSimulator {
    flights: HashMap<(String, String), ActiveFlightSim>,
    is_shutdown: bool,
    timeout_ticks: u64,

    pub leaders_elected: u64,
    pub waiters_joined: u64,
    pub duplicate_executions_avoided: u64,
    pub bypasses: u64,
    pub total_waiter_ticks: u64,
    pub failovers_triggered: u64,
}

impl SingleFlightSimulator {
    pub fn new(timeout_ticks: u64) -> Self {
        Self {
            flights: HashMap::new(),
            is_shutdown: false,
            timeout_ticks,
            leaders_elected: 0,
            waiters_joined: 0,
            duplicate_executions_avoided: 0,
            bypasses: 0,
            total_waiter_ticks: 0,
            failovers_triggered: 0,
        }
    }

    /// Check for any flights that exceeded `timeout_ticks` and evict them.
    /// Returns vector of `(leader_run_id, waiters)` evicted so the simulator engine
    /// can awaken and failover waiters.
    pub fn check_timeouts(&mut self, current_tick: u64) -> Vec<(String, Vec<String>)> {
        let mut timed_out_keys = Vec::new();
        for (k, flight) in &self.flights {
            if current_tick.saturating_sub(flight.created_tick) > self.timeout_ticks {
                timed_out_keys.push(k.clone());
            }
        }
        timed_out_keys.sort();

        let mut evicted = Vec::with_capacity(timed_out_keys.len());
        for k in timed_out_keys {
            if let Some(flight) = self.flights.remove(&k) {
                self.failovers_triggered += 1;
                self.bypasses += flight.waiters.len() as u64;
                evicted.push((flight.leader_run_id, flight.waiters));
            }
        }
        evicted
    }

    /// Check if an active flight is currently registered for the given tenant and key.
    pub fn has_flight(&self, tenant_id: &str, key: &str) -> bool {
        self.flights
            .contains_key(&(tenant_id.to_string(), key.to_string()))
    }

    /// Enter coordination or wait on active leader.
    pub fn enter_or_wait(
        &mut self,
        tenant_id: &str,
        key: &str,
        request_id: &str,
        current_tick: u64,
        is_side_effecting: bool,
    ) -> SingleFlightEntryResult {
        if self.is_shutdown || is_side_effecting {
            self.bypasses += 1;
            return SingleFlightEntryResult::Bypass;
        }

        // Clean up any stale in-flight leaders before attempting coordination
        let _ = self.check_timeouts(current_tick);

        let map_key = (tenant_id.to_string(), key.to_string());

        if let Some(flight) = self.flights.get_mut(&map_key) {
            flight.waiters.push(request_id.to_string());
            self.waiters_joined += 1;
            SingleFlightEntryResult::JoinedWait {
                leader_run_id: flight.leader_run_id.clone(),
            }
        } else {
            let leader_run_id = format!("run_leader_{request_id}");
            self.flights.insert(
                map_key,
                ActiveFlightSim {
                    leader_run_id: leader_run_id.clone(),
                    created_tick: current_tick,
                    waiters: Vec::new(),
                },
            );
            self.leaders_elected += 1;
            SingleFlightEntryResult::ElectedLeader { leader_run_id }
        }
    }

    /// Leader successfully completes. Returns list of coalesced waiter request IDs.
    pub fn complete_leader(
        &mut self,
        tenant_id: &str,
        key: &str,
        leader_run_id: &str,
        current_tick: u64,
    ) -> Vec<String> {
        let map_key = (tenant_id.to_string(), key.to_string());
        if let Some(flight) = self.flights.get(&map_key) {
            // Respect Finding 1 from Commission 6: verify leader_run_id to prevent obsolete leader eviction
            if flight.leader_run_id == leader_run_id {
                let removed = self.flights.remove(&map_key).unwrap();
                let count = removed.waiters.len() as u64;
                self.duplicate_executions_avoided += count;
                self.total_waiter_ticks +=
                    count * current_tick.saturating_sub(removed.created_tick);
                return removed.waiters;
            }
        }
        Vec::new()
    }

    /// Leader panics or disappears. Awaken all waiters via bypass failover.
    pub fn failover_leader(
        &mut self,
        tenant_id: &str,
        key: &str,
        leader_run_id: &str,
    ) -> Vec<String> {
        let map_key = (tenant_id.to_string(), key.to_string());
        if let Some(flight) = self.flights.get(&map_key) {
            if flight.leader_run_id == leader_run_id {
                let removed = self.flights.remove(&map_key).unwrap();
                self.failovers_triggered += 1;
                self.bypasses += removed.waiters.len() as u64;
                return removed.waiters;
            }
        }
        Vec::new()
    }

    /// Coordinator shutdown. Evicts all active flights, forcing remaining waiters to bypass.
    pub fn shutdown(&mut self) -> usize {
        self.is_shutdown = true;
        let mut total_awakened = 0;
        for (_, flight) in self.flights.drain() {
            total_awakened += flight.waiters.len();
            self.bypasses += flight.waiters.len() as u64;
        }
        total_awakened
    }
}
