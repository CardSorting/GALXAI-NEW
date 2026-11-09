// [LAYER: PLUMBING]
//! Poison-resilient synchronization primitives and bounded execution guards.
//!
//! Standard `std::sync::RwLock::read().unwrap()` and `.write().unwrap()` calls are a critical
//! reliability hazard in multi-tenant servers: if a single thread panics while holding a lock,
//! the lock becomes permanently poisoned and cascades panics across all subsequent tenant requests.
//!
//! `SharedState<T>` recovers the inner guard via `PoisonError::into_inner()` while tracking
//! poison recovery events for observability.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Thread-safe, poison-resilient wrapper around `Arc<RwLock<T>>`.
#[derive(Debug)]
pub struct SharedState<T> {
    inner: Arc<RwLock<T>>,
    poison_recoveries: Arc<AtomicU64>,
}

impl<T: Default> Default for SharedState<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> Clone for SharedState<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            poison_recoveries: Arc::clone(&self.poison_recoveries),
        }
    }
}

impl<T> SharedState<T> {
    pub fn new(value: T) -> Self {
        Self {
            inner: Arc::new(RwLock::new(value)),
            poison_recoveries: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Acquires a read lock, recovering gracefully if a prior holder panicked.
    pub fn read(&self) -> RwLockReadGuard<'_, T> {
        match self.inner.read() {
            Ok(guard) => guard,
            Err(poisoned) => {
                self.poison_recoveries.fetch_add(1, Ordering::Relaxed);
                poisoned.into_inner()
            }
        }
    }

    /// Acquires a write lock, recovering gracefully if a prior holder panicked.
    pub fn write(&self) -> RwLockWriteGuard<'_, T> {
        match self.inner.write() {
            Ok(guard) => guard,
            Err(poisoned) => {
                self.poison_recoveries.fetch_add(1, Ordering::Relaxed);
                poisoned.into_inner()
            }
        }
    }

    /// Returns the number of times a poisoned lock was recovered on this state instance.
    pub fn poison_recovery_count(&self) -> u64 {
        self.poison_recoveries.load(Ordering::Relaxed)
    }
}

