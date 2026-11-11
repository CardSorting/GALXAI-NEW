// [LAYER: CORE]
//! Single-Flight Execution Coordinator.
//!
//! Eliminates thundering-herd duplicate provider executions when concurrent identical
//! requests arrive for the same tenant.
//! Provides narrowly scoped synchronization, bounded waiter timeouts, poison-resilient
//! condition variables, and automatic RAII cleanup on failure or cancellation.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::domain::types::{FabricError, NormalizedResult};
use crate::plumbing::sync::SharedState;

pub const DEFAULT_FLIGHT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub enum FlightOutcome {
    Success(NormalizedResult),
    Failure(FabricError),
    Bypass,
}

struct FlightShared {
    outcome: Option<FlightOutcome>,
    completed: bool,
    waiters_count: usize,
}

#[derive(Clone)]
struct ActiveFlight {
    pub leader_run_id: String,
    pub created_at: Instant,
    pub sync: Arc<(Mutex<FlightShared>, Condvar)>,
}

/// Token held by the flight leader. On drop, ensures the in-flight registration is cleaned up.
pub struct FlightLeaderGuard {
    tenant_id: String,
    key: String,
    coordinator: SingleFlightCoordinator,
    completed: bool,
}

impl FlightLeaderGuard {
    pub fn mark_completed(&mut self) {
        self.completed = true;
    }
}

impl Drop for FlightLeaderGuard {
    fn drop(&mut self) {
        if !self.completed {
            // Leader dropped without calling complete or fail (e.g. panic or cancellation).
            // Notify waiting concurrent requests to bypass and execute independently using
            // their reserved leases rather than terminating them with fatal errors!
            self.coordinator.bypass(&self.tenant_id, &self.key);
        }
    }
}

pub enum FlightJoinResult {
    /// Caller is the leader and must execute the operation, then call complete/fail on the guard.
    Leader(FlightLeaderGuard),
    /// Caller is a waiter and received the coalesced result from the in-flight leader.
    WaitSuccess(NormalizedResult),
    /// Waiter timed out or in-flight leader failed; caller should execute independently.
    BypassOrFailed(Option<FabricError>),
}

/// Single-flight coordination state.
#[derive(Clone, Default)]
pub struct SingleFlightCoordinator {
    flights: SharedState<HashMap<(String, String), ActiveFlight>>,
}

impl SingleFlightCoordinator {
    pub fn new() -> Self {
        Self {
            flights: SharedState::new(HashMap::new()),
        }
    }

    /// Coordinate execution for `(tenant_id, identity_key)`.
    /// If an identical flight is already running, waits for up to `timeout`.
    /// Otherwise, atomically registers caller as the leader.
    pub fn enter_or_wait(
        &self,
        tenant_id: &str,
        identity_key: &str,
        run_id: &str,
        timeout: Duration,
    ) -> FlightJoinResult {
        let key_tuple = (tenant_id.to_string(), identity_key.to_string());

        let (active, is_leader) = {
            let mut guard = self.flights.write();
            if let Some(active) = guard.get(&key_tuple).cloned() {
                // Check if existing flight is excessively stale (> 60s)
                if active.created_at.elapsed() > Duration::from_secs(60) {
                    guard.remove(&key_tuple);
                    // Awaken any waiters currently attached to the stale flight so they bypass rather than hang!
                    {
                        let (lock, cvar) = &*active.sync;
                        let mut state = match lock.lock() {
                            Ok(g) => g,
                            Err(p) => p.into_inner(),
                        };
                        state.outcome = Some(FlightOutcome::Bypass);
                        state.completed = true;
                        cvar.notify_all();
                    }
                    let sync = Arc::new((
                        Mutex::new(FlightShared {
                            outcome: None,
                            completed: false,
                            waiters_count: 0,
                        }),
                        Condvar::new(),
                    ));
                    let flight = ActiveFlight {
                        leader_run_id: run_id.to_string(),
                        created_at: Instant::now(),
                        sync,
                    };
                    guard.insert(key_tuple.clone(), flight.clone());
                    (flight, true)
                } else {
                    (active, false)
                }
            } else {
                let sync = Arc::new((
                    Mutex::new(FlightShared {
                        outcome: None,
                        completed: false,
                        waiters_count: 0,
                    }),
                    Condvar::new(),
                ));
                let flight = ActiveFlight {
                    leader_run_id: run_id.to_string(),
                    created_at: Instant::now(),
                    sync,
                };
                guard.insert(key_tuple.clone(), flight.clone());
                (flight, true)
            }
        };

        if is_leader {
            FlightJoinResult::Leader(FlightLeaderGuard {
                tenant_id: tenant_id.to_string(),
                key: identity_key.to_string(),
                coordinator: self.clone(),
                completed: false,
            })
        } else {
            // Register as waiter
            let (lock, cvar) = &*active.sync;
            let mut state = match lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.waiters_count += 1;

            // Wait for completion or timeout
            while !state.completed {
                let (next_state, wait_result) = match cvar.wait_timeout(state, timeout) {
                    Ok(res) => res,
                    Err(p) => {
                        let poisoned = p.into_inner();
                        (poisoned.0, poisoned.1)
                    }
                };
                state = next_state;
                if wait_result.timed_out() && !state.completed {
                    state.waiters_count = state.waiters_count.saturating_sub(1);
                    return FlightJoinResult::BypassOrFailed(None);
                }
            }
            state.waiters_count = state.waiters_count.saturating_sub(1);

            match &state.outcome {
                Some(FlightOutcome::Success(res)) => FlightJoinResult::WaitSuccess(res.clone()),
                Some(FlightOutcome::Failure(err)) => FlightJoinResult::BypassOrFailed(Some(err.clone())),
                Some(FlightOutcome::Bypass) | None => FlightJoinResult::BypassOrFailed(None),
            }
        }
    }

    /// Complete a flight with successful execution result and notify all waiting requests.
    pub fn complete(&self, tenant_id: &str, identity_key: &str, result: &NormalizedResult) {
        let key_tuple = (tenant_id.to_string(), identity_key.to_string());
        let flight = {
            let mut guard = self.flights.write();
            guard.remove(&key_tuple)
        };

        if let Some(flight) = flight {
            let (lock, cvar) = &*flight.sync;
            let mut state = match lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Success(result.clone()));
            state.completed = true;
            cvar.notify_all();
        }
    }

    /// Notify all waiting requests that the leader succeeded with unshareable side effects
    /// (e.g. tool calls or non-reusable output) and that each waiter should bypass and
    /// execute independently using its own capacity lease.
    pub fn bypass(&self, tenant_id: &str, identity_key: &str) {
        let key_tuple = (tenant_id.to_string(), identity_key.to_string());
        let flight = {
            let mut guard = self.flights.write();
            guard.remove(&key_tuple)
        };

        if let Some(flight) = flight {
            let (lock, cvar) = &*flight.sync;
            let mut state = match lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Bypass);
            state.completed = true;
            cvar.notify_all();
        }
    }

    /// Fail a flight with error and notify all waiting requests.
    pub fn fail(&self, tenant_id: &str, identity_key: &str, error: FabricError) {
        let key_tuple = (tenant_id.to_string(), identity_key.to_string());
        let flight = {
            let mut guard = self.flights.write();
            guard.remove(&key_tuple)
        };

        if let Some(flight) = flight {
            let (lock, cvar) = &*flight.sync;
            let mut state = match lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Failure(error));
            state.completed = true;
            cvar.notify_all();
        }
    }

    /// Count of currently active in-flight executions.
    pub fn active_flights_count(&self) -> usize {
        self.flights.read().len()
    }

    /// Retrieve the leader run ID for an active flight, if present.
    pub fn in_flight_leader(&self, tenant_id: &str, identity_key: &str) -> Option<String> {
        let key_tuple = (tenant_id.to_string(), identity_key.to_string());
        self.flights.read().get(&key_tuple).map(|f| f.leader_run_id.clone())
    }

    /// Retrieve the count of waiters currently awaiting an active flight.
    pub fn waiters_count(&self, tenant_id: &str, identity_key: &str) -> usize {
        let key_tuple = (tenant_id.to_string(), identity_key.to_string());
        if let Some(active) = self.flights.read().get(&key_tuple) {
            let (lock, _) = &*active.sync;
            let state = match lock.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.waiters_count
        } else {
            0
        }
    }
}
