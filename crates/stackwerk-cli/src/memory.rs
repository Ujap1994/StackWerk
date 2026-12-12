//! A counting allocator: the binary installs it as the global allocator so
//! benchmarks can report the peak heap memory of a command.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// The system allocator plus byte counters.
pub struct CountingAllocator;

// SAFETY: every call is forwarded to the system allocator unchanged; only
// atomic counters are updated around it.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: same contract as the caller's.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            track(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(pointer, layout) };
    }
}

fn track(bytes: usize) {
    let now = CURRENT.fetch_add(bytes, Ordering::Relaxed) + bytes;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

/// Resets the peak to the current usage; returns the current usage.
pub fn reset_peak() -> usize {
    let now = CURRENT.load(Ordering::Relaxed);
    PEAK.store(now, Ordering::Relaxed);
    now
}

/// The peak heap usage since the last [`reset_peak`], in bytes (0 when the
/// counting allocator is not installed).
#[must_use]
pub fn peak() -> usize {
    PEAK.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(unsafe_code)]
    fn counts_allocations() {
        let base = reset_peak();
        let layout = Layout::from_size_align(1 << 20, 8).unwrap();
        // SAFETY: a plain allocation that is freed right away.
        unsafe {
            let pointer = CountingAllocator.alloc(layout);
            assert!(!pointer.is_null());
            assert!(peak() >= base + (1 << 20));
            CountingAllocator.dealloc(pointer, layout);
        }
        assert!(CURRENT.load(Ordering::Relaxed) <= base + (1 << 20));
        let huge = Layout::from_size_align(isize::MAX.cast_unsigned() / 2, 8).unwrap();
        // SAFETY: the system refuses this size and returns null.
        assert!(unsafe { CountingAllocator.alloc(huge) }.is_null());
    }
}
