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

struct FlightSync {
    mu: Mutex<FlightShared>,
    cvar: Condvar,
    notify: tokio::sync::Notify,
}

impl FlightSync {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            mu: Mutex::new(FlightShared {
                outcome: None,
                completed: false,
                waiters_count: 0,
            }),
            cvar: Condvar::new(),
            notify: tokio::sync::Notify::new(),
        })
    }

    fn signal_all(&self) {
        self.cvar.notify_all();
        self.notify.notify_waiters();
    }
}

#[derive(Clone)]
struct ActiveFlight {
    pub leader_run_id: String,
    pub created_at: Instant,
    pub sync: Arc<FlightSync>,
}

#[derive(Default)]
struct CoordinatorInner {
    flights: HashMap<(String, String, String), ActiveFlight>,
    is_shutdown: bool,
}

/// Token held by the flight leader. On drop, ensures the in-flight registration is cleaned up.
pub struct FlightLeaderGuard {
    tenant_id: String,
    boundary_scope: String,
    key: String,
    leader_run_id: String,
    sync: Arc<FlightSync>,
    coordinator: SingleFlightCoordinator,
    completed: bool,
}

impl FlightLeaderGuard {
    pub fn leader_run_id(&self) -> &str {
        &self.leader_run_id
    }

    pub fn mark_completed(&mut self) {
        self.completed = true;
    }

    pub fn complete(mut self, result: &NormalizedResult) {
        {
            let mut state = match self.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Success(result.clone()));
                state.completed = true;
                self.sync.signal_all();
            }
        }
        self.coordinator.complete_leader_scoped(
            &self.tenant_id,
            &self.boundary_scope,
            &self.key,
            &self.leader_run_id,
            result,
        );
        self.completed = true;
    }

    pub fn bypass(mut self) {
        {
            let mut state = match self.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Bypass);
                state.completed = true;
                self.sync.signal_all();
            }
        }
        self.coordinator.bypass_leader_scoped(
            &self.tenant_id,
            &self.boundary_scope,
            &self.key,
            &self.leader_run_id,
        );
        self.completed = true;
    }

    pub fn fail(mut self, error: FabricError) {
        {
            let mut state = match self.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Failure(error.clone()));
                state.completed = true;
                self.sync.signal_all();
            }
        }
        self.coordinator.fail_leader_scoped(
            &self.tenant_id,
            &self.boundary_scope,
            &self.key,
            &self.leader_run_id,
            error,
        );
        self.completed = true;
    }
}

impl Drop for FlightLeaderGuard {
    fn drop(&mut self) {
        if !self.completed {
            // Leader dropped without calling complete or fail (e.g. panic or cancellation).
            // Directly awaken any waiting condvars/notifies with Bypass so no waiter hangs,
            // and notify coordinator to remove registration if still active.
            {
                let mut state = match self.sync.mu.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                if !state.completed {
                    state.outcome = Some(FlightOutcome::Bypass);
                    state.completed = true;
                    self.sync.signal_all();
                }
            }
            self.coordinator.bypass_leader_scoped(
                &self.tenant_id,
                &self.boundary_scope,
                &self.key,
                &self.leader_run_id,
            );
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
    flights: SharedState<CoordinatorInner>,
}

impl SingleFlightCoordinator {
    pub fn new() -> Self {
        Self {
            flights: SharedState::new(CoordinatorInner::default()),
        }
    }

    /// Returns true if the coordinator has been shut down.
    pub fn is_shutdown(&self) -> bool {
        self.flights.read().is_shutdown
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
        self.enter_or_wait_with_stale_threshold(
            tenant_id,
            identity_key,
            run_id,
            timeout,
            Duration::from_secs(315),
        )
    }

    fn register_or_get_flight(
        &self,
        tenant_id: &str,
        boundary_scope: &str,
        identity_key: &str,
        run_id: &str,
        stale_threshold: Duration,
    ) -> Option<(ActiveFlight, bool)> {
        let key_tuple = (
            tenant_id.to_string(),
            boundary_scope.to_string(),
            identity_key.to_string(),
        );
        let mut inner = self.flights.write();
        if inner.is_shutdown {
            return None;
        }
        if let Some(active) = inner.flights.get(&key_tuple).cloned() {
            if active.created_at.elapsed() > stale_threshold {
                inner.flights.remove(&key_tuple);
                {
                    let mut state = match active.sync.mu.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    state.outcome = Some(FlightOutcome::Bypass);
                    state.completed = true;
                    active.sync.signal_all();
                }
                let flight = ActiveFlight {
                    leader_run_id: run_id.to_string(),
                    created_at: Instant::now(),
                    sync: FlightSync::new(),
                };
                inner.flights.insert(key_tuple, flight.clone());
                Some((flight, true))
            } else {
                Some((active, false))
            }
        } else {
            let flight = ActiveFlight {
                leader_run_id: run_id.to_string(),
                created_at: Instant::now(),
                sync: FlightSync::new(),
            };
            inner.flights.insert(key_tuple, flight.clone());
            Some((flight, true))
        }
    }

    pub async fn enter_or_wait_async(
        &self,
        tenant_id: &str,
        identity_key: &str,
        run_id: &str,
        timeout: Duration,
    ) -> FlightJoinResult {
        self.enter_or_wait_async_scoped(tenant_id, "", identity_key, run_id, timeout)
            .await
    }

    /// Async non-blocking coordination scoped to `(tenant_id, boundary_scope, identity_key)`.
    pub async fn enter_or_wait_async_scoped(
        &self,
        tenant_id: &str,
        boundary_scope: &str,
        identity_key: &str,
        run_id: &str,
        timeout: Duration,
    ) -> FlightJoinResult {
        let Some((active, is_leader)) = self.register_or_get_flight(
            tenant_id,
            boundary_scope,
            identity_key,
            run_id,
            Duration::from_secs(315),
        ) else {
            return FlightJoinResult::BypassOrFailed(None);
        };
        if is_leader {
            return FlightJoinResult::Leader(FlightLeaderGuard {
                tenant_id: tenant_id.to_string(),
                boundary_scope: boundary_scope.to_string(),
                key: identity_key.to_string(),
                leader_run_id: run_id.to_string(),
                sync: active.sync,
                coordinator: self.clone(),
                completed: false,
            });
        }
        struct WaiterDecrement<'a>(&'a FlightSync);
        impl Drop for WaiterDecrement<'_> {
            fn drop(&mut self) {
                let mut state = match self.0.mu.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                state.waiters_count = state.waiters_count.saturating_sub(1);
            }
        }
        {
            let mut state = match active.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.waiters_count += 1;
        }
        let _waiter_guard = WaiterDecrement(&active.sync);
        let deadline = Instant::now() + timeout;
        loop {
            let notified = active.sync.notify.notified();
            {
                let state = match active.sync.mu.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                if state.completed {
                    return match &state.outcome {
                        Some(FlightOutcome::Success(res)) => {
                            FlightJoinResult::WaitSuccess(res.clone())
                        }
                        Some(FlightOutcome::Failure(err)) => {
                            FlightJoinResult::BypassOrFailed(Some(err.clone()))
                        }
                        Some(FlightOutcome::Bypass) | None => {
                            FlightJoinResult::BypassOrFailed(None)
                        }
                    };
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() || tokio::time::timeout(remaining, notified).await.is_err() {
                return FlightJoinResult::BypassOrFailed(None);
            }
        }
    }

    pub fn enter_or_wait_with_stale_threshold(
        &self,
        tenant_id: &str,
        identity_key: &str,
        run_id: &str,
        timeout: Duration,
        stale_threshold: Duration,
    ) -> FlightJoinResult {
        self.enter_or_wait_with_stale_threshold_scoped(
            tenant_id,
            "",
            identity_key,
            run_id,
            timeout,
            stale_threshold,
        )
    }

    /// Coordinate execution with configurable stale eviction threshold and boundary scope.
    pub fn enter_or_wait_with_stale_threshold_scoped(
        &self,
        tenant_id: &str,
        boundary_scope: &str,
        identity_key: &str,
        run_id: &str,
        timeout: Duration,
        stale_threshold: Duration,
    ) -> FlightJoinResult {
        let Some((active, is_leader)) = self.register_or_get_flight(
            tenant_id,
            boundary_scope,
            identity_key,
            run_id,
            stale_threshold,
        ) else {
            return FlightJoinResult::BypassOrFailed(None);
        };

        if is_leader {
            FlightJoinResult::Leader(FlightLeaderGuard {
                tenant_id: tenant_id.to_string(),
                boundary_scope: boundary_scope.to_string(),
                key: identity_key.to_string(),
                leader_run_id: run_id.to_string(),
                sync: active.sync,
                coordinator: self.clone(),
                completed: false,
            })
        } else {
            let mut state = match active.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.waiters_count += 1;

            let deadline = Instant::now() + timeout;

            // Wait for completion or timeout
            while !state.completed {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    state.waiters_count = state.waiters_count.saturating_sub(1);
                    return FlightJoinResult::BypassOrFailed(None);
                }
                let (next_state, wait_result) =
                    match active.sync.cvar.wait_timeout(state, remaining) {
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
                Some(FlightOutcome::Failure(err)) => {
                    FlightJoinResult::BypassOrFailed(Some(err.clone()))
                }
                Some(FlightOutcome::Bypass) | None => FlightJoinResult::BypassOrFailed(None),
            }
        }
    }

    pub fn complete_leader(
        &self,
        tenant_id: &str,
        identity_key: &str,
        leader_run_id: &str,
        result: &NormalizedResult,
    ) {
        self.complete_leader_scoped(tenant_id, "", identity_key, leader_run_id, result);
    }

    pub fn complete_leader_scoped(
        &self,
        tenant_id: &str,
        boundary_scope: &str,
        identity_key: &str,
        leader_run_id: &str,
        result: &NormalizedResult,
    ) {
        let key_tuple = (
            tenant_id.to_string(),
            boundary_scope.to_string(),
            identity_key.to_string(),
        );
        let flight = {
            let mut inner = self.flights.write();
            if let Some(active) = inner.flights.get(&key_tuple) {
                if active.leader_run_id == leader_run_id {
                    inner.flights.remove(&key_tuple)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(flight) = flight {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Success(result.clone()));
                state.completed = true;
                flight.sync.signal_all();
            }
        }
    }

    pub fn bypass_leader(&self, tenant_id: &str, identity_key: &str, leader_run_id: &str) {
        self.bypass_leader_scoped(tenant_id, "", identity_key, leader_run_id);
    }

    pub fn bypass_leader_scoped(
        &self,
        tenant_id: &str,
        boundary_scope: &str,
        identity_key: &str,
        leader_run_id: &str,
    ) {
        let key_tuple = (
            tenant_id.to_string(),
            boundary_scope.to_string(),
            identity_key.to_string(),
        );
        let flight = {
            let mut inner = self.flights.write();
            if let Some(active) = inner.flights.get(&key_tuple) {
                if active.leader_run_id == leader_run_id {
                    inner.flights.remove(&key_tuple)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(flight) = flight {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Bypass);
                state.completed = true;
                flight.sync.signal_all();
            }
        }
    }

    pub fn fail_leader(
        &self,
        tenant_id: &str,
        identity_key: &str,
        leader_run_id: &str,
        error: FabricError,
    ) {
        self.fail_leader_scoped(tenant_id, "", identity_key, leader_run_id, error);
    }

    pub fn fail_leader_scoped(
        &self,
        tenant_id: &str,
        boundary_scope: &str,
        identity_key: &str,
        leader_run_id: &str,
        error: FabricError,
    ) {
        let key_tuple = (
            tenant_id.to_string(),
            boundary_scope.to_string(),
            identity_key.to_string(),
        );
        let flight = {
            let mut inner = self.flights.write();
            if let Some(active) = inner.flights.get(&key_tuple) {
                if active.leader_run_id == leader_run_id {
                    inner.flights.remove(&key_tuple)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(flight) = flight {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Failure(error));
                state.completed = true;
                flight.sync.signal_all();
            }
        }
    }

    /// Complete a flight with successful execution result and notify all waiting requests.
    pub fn complete(&self, tenant_id: &str, identity_key: &str, result: &NormalizedResult) {
        let key_tuple = (
            tenant_id.to_string(),
            String::new(),
            identity_key.to_string(),
        );
        let flight = {
            let mut inner = self.flights.write();
            inner.flights.remove(&key_tuple)
        };

        if let Some(flight) = flight {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Success(result.clone()));
            state.completed = true;
            flight.sync.signal_all();
        }
    }

    /// Notify all waiting requests that the leader succeeded with unshareable side effects
    /// (e.g. tool calls or non-reusable output) and that each waiter should bypass and
    /// execute independently using its own capacity lease.
    pub fn bypass(&self, tenant_id: &str, identity_key: &str) {
        let key_tuple = (
            tenant_id.to_string(),
            String::new(),
            identity_key.to_string(),
        );
        let flight = {
            let mut inner = self.flights.write();
            inner.flights.remove(&key_tuple)
        };

        if let Some(flight) = flight {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Bypass);
            state.completed = true;
            flight.sync.signal_all();
        }
    }

    /// Fail a flight with error and notify all waiting requests.
    pub fn fail(&self, tenant_id: &str, identity_key: &str, error: FabricError) {
        let key_tuple = (
            tenant_id.to_string(),
            String::new(),
            identity_key.to_string(),
        );
        let flight = {
            let mut inner = self.flights.write();
            inner.flights.remove(&key_tuple)
        };

        if let Some(flight) = flight {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Failure(error));
            state.completed = true;
            flight.sync.signal_all();
        }
    }

    /// Aborts all active single-flight coalesced flights for a suspended/quarantined/fenced boundary.
    pub fn abort_for_scope(&self, tenant_id: &str, boundary_scope: &str, reason: &str) -> usize {
        let drained: Vec<ActiveFlight> = {
            let mut inner = self.flights.write();
            let matching: Vec<(String, String, String)> = inner
                .flights
                .keys()
                .filter(|(t, b, _)| {
                    t == tenant_id && (boundary_scope.is_empty() || b == boundary_scope)
                })
                .cloned()
                .collect();
            matching
                .into_iter()
                .filter_map(|k| inner.flights.remove(&k))
                .collect()
        };
        let count = drained.len();
        for flight in drained {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if !state.completed {
                state.outcome = Some(FlightOutcome::Failure(FabricError::BoundaryUnavailable {
                    boundary: "tenant_application".to_string(),
                    entity_id: boundary_scope.to_string(),
                    state: "fenced".to_string(),
                    detail: reason.to_string(),
                }));
                state.completed = true;
                flight.sync.signal_all();
            }
        }
        count
    }

    /// Gracefully abort all active flights, awakening any active condvar/notify waiters with Bypass
    /// so no thread hangs during coordinator shutdown or runner termination.
    /// Marks coordinator as permanently shut down so new requests bypass immediately.
    pub fn shutdown(&self) -> usize {
        let flights = {
            let mut inner = self.flights.write();
            inner.is_shutdown = true;
            let drained: Vec<ActiveFlight> = inner.flights.drain().map(|(_, v)| v).collect();
            drained
        };
        let count = flights.len();
        for flight in flights {
            let mut state = match flight.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.outcome = Some(FlightOutcome::Bypass);
            state.completed = true;
            flight.sync.signal_all();
        }
        count
    }

    /// Count of currently active in-flight executions.
    pub fn active_flights_count(&self) -> usize {
        self.flights.read().flights.len()
    }

    /// Retrieve the leader run ID for an active flight, if present.
    pub fn in_flight_leader(&self, tenant_id: &str, identity_key: &str) -> Option<String> {
        let key_tuple = (
            tenant_id.to_string(),
            String::new(),
            identity_key.to_string(),
        );
        self.flights
            .read()
            .flights
            .get(&key_tuple)
            .map(|f| f.leader_run_id.clone())
    }

    /// Retrieve the count of waiters currently awaiting an active flight.
    pub fn waiters_count(&self, tenant_id: &str, identity_key: &str) -> usize {
        let key_tuple = (
            tenant_id.to_string(),
            String::new(),
            identity_key.to_string(),
        );
        if let Some(active) = self.flights.read().flights.get(&key_tuple) {
            let state = match active.sync.mu.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            state.waiters_count
        } else {
            0
        }
    }
}
