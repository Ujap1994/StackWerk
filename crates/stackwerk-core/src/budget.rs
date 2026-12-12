//! A memory budget shared by all work in the engine. Large allocations
//! reserve their size first; when the budget is exhausted, work waits or
//! spills to scratch files instead of exhausting the computer's memory.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use thiserror::Error;

/// A reservation did not fit into the budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("{requested} bytes requested, but only {available} of {limit} bytes are free")]
pub struct BudgetExceeded {
    /// Bytes asked for.
    pub requested: usize,
    /// Bytes still free.
    pub available: usize,
    /// The budget.
    pub limit: usize,
}

/// A memory budget in bytes.
#[derive(Debug)]
pub struct MemoryBudget {
    limit: usize,
    used: AtomicUsize,
}

impl MemoryBudget {
    /// A budget of `limit` bytes.
    #[must_use]
    pub fn new(limit: usize) -> Arc<Self> {
        Arc::new(Self {
            limit,
            used: AtomicUsize::new(0),
        })
    }

    /// The budget in bytes.
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Bytes reserved right now.
    #[must_use]
    pub fn used(&self) -> usize {
        self.used.load(Ordering::Acquire)
    }

    /// Bytes still free.
    #[must_use]
    pub fn available(&self) -> usize {
        self.limit - self.used()
    }

    /// Reserves `bytes`; the reservation is released when it is dropped.
    ///
    /// # Errors
    ///
    /// [`BudgetExceeded`] if the bytes do not fit.
    pub fn reserve(self: &Arc<Self>, bytes: usize) -> Result<Reservation, BudgetExceeded> {
        self.used
            .try_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                used.checked_add(bytes).filter(|&total| total <= self.limit)
            })
            .map(|_| Reservation {
                budget: Arc::clone(self),
                bytes,
            })
            .map_err(|used| BudgetExceeded {
                requested: bytes,
                available: self.limit - used,
                limit: self.limit,
            })
    }
}

/// Reserved memory; released on drop.
#[derive(Debug)]
pub struct Reservation {
    budget: Arc<MemoryBudget>,
    bytes: usize,
}

impl Reservation {
    /// Reserved bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.budget.used.fetch_sub(self.bytes, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserves_and_releases() {
        let budget = MemoryBudget::new(100);
        let a = budget.reserve(60).unwrap();
        assert_eq!((a.bytes(), budget.used(), budget.available()), (60, 60, 40));
        let error = budget.reserve(50).unwrap_err();
        assert_eq!(
            error,
            BudgetExceeded {
                requested: 50,
                available: 40,
                limit: 100
            }
        );
        assert_eq!(
            error.to_string(),
            "50 bytes requested, but only 40 of 100 bytes are free"
        );
        drop(a);
        assert_eq!(budget.used(), 0);
        let b = budget.reserve(100).unwrap();
        assert_eq!(budget.limit(), 100);
        drop(b);
    }

    #[test]
    fn never_overflows() {
        let budget = MemoryBudget::new(usize::MAX);
        let _a = budget.reserve(usize::MAX).unwrap();
        assert!(budget.reserve(1).is_err());
    }

    #[test]
    fn is_shared_between_threads() {
        let budget = MemoryBudget::new(1000);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..100 {
                        let r = budget.reserve(100).unwrap();
                        drop(r);
                    }
                });
            }
        });
        assert_eq!(budget.used(), 0);
    }
}
