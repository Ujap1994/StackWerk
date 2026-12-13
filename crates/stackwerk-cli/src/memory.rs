//! A counting allocator: the binary installs it as the global allocator so
//! benchmarks can report the peak heap memory of a command.
//!
//! On macOS, blocks of a megabyte and more come straight from the operating
//! system: the system allocator keeps freed large blocks for reuse, and with
//! frame-sized buffers that are freed and allocated for every frame that
//! cache grows by gigabytes. Mapped directly, freed memory is returned at
//! once. Linux and Windows return large blocks by themselves.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// The system allocator plus byte counters.
pub struct CountingAllocator;

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod raw {
    use super::{GlobalAlloc, Layout, System};

    /// Blocks from this size on are mapped directly.
    const DIRECT: usize = 1 << 20;

    fn direct(layout: Layout) -> bool {
        // Mappings are page aligned, which covers every usual alignment.
        layout.size() >= DIRECT && layout.align() <= 4096
    }

    /// A fresh mapping (zeroed by the system), or null.
    fn map(size: usize) -> *mut u8 {
        // SAFETY: an anonymous private mapping has no preconditions.
        let pointer = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        if pointer == libc::MAP_FAILED {
            std::ptr::null_mut()
        } else {
            pointer.cast()
        }
    }

    pub(super) unsafe fn alloc(layout: Layout, zeroed: bool) -> *mut u8 {
        if direct(layout) {
            map(layout.size())
        } else if zeroed {
            // SAFETY: same contract as the caller's.
            unsafe { System.alloc_zeroed(layout) }
        } else {
            // SAFETY: same contract as the caller's.
            unsafe { System.alloc(layout) }
        }
    }

    pub(super) unsafe fn dealloc(pointer: *mut u8, layout: Layout) {
        if direct(layout) {
            // SAFETY: a block of this layout was mapped by `alloc`.
            unsafe { libc::munmap(pointer.cast(), layout.size()) };
        } else {
            // SAFETY: same contract as the caller's.
            unsafe { System.dealloc(pointer, layout) };
        }
    }
}

#[cfg(not(target_os = "macos"))]
#[allow(unsafe_code)]
mod raw {
    use super::{GlobalAlloc, Layout, System};

    pub(super) unsafe fn alloc(layout: Layout, zeroed: bool) -> *mut u8 {
        if zeroed {
            // SAFETY: same contract as the caller's.
            unsafe { System.alloc_zeroed(layout) }
        } else {
            // SAFETY: same contract as the caller's.
            unsafe { System.alloc(layout) }
        }
    }

    pub(super) unsafe fn dealloc(pointer: *mut u8, layout: Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(pointer, layout) };
    }
}

// SAFETY: every call is forwarded to the system allocator or to fresh
// mappings of the requested size; only atomic counters are updated around it.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: same contract as the caller's.
        let pointer = unsafe { raw::alloc(layout, false) };
        if !pointer.is_null() {
            track(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: same contract as the caller's.
        let pointer = unsafe { raw::alloc(layout, true) };
        if !pointer.is_null() {
            track(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { raw::dealloc(pointer, layout) };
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
        // SAFETY: as above.
        assert!(unsafe { CountingAllocator.alloc_zeroed(huge) }.is_null());
        // Small and large, plain and zeroed, usual and page-sized alignment.
        for (size, align) in [(64, 8), (1 << 20, 8), (3 << 20, 16_384)] {
            let layout = Layout::from_size_align(size, align).unwrap();
            for zeroed in [false, true] {
                // SAFETY: blocks that are written and freed right away.
                unsafe {
                    let pointer = if zeroed {
                        CountingAllocator.alloc_zeroed(layout)
                    } else {
                        CountingAllocator.alloc(layout)
                    };
                    assert!(!pointer.is_null());
                    assert_eq!(pointer.addr() % align, 0);
                    if zeroed {
                        assert_eq!(*pointer.add(size - 1), 0);
                    }
                    pointer.write_bytes(7, size);
                    CountingAllocator.dealloc(pointer, layout);
                }
            }
        }
    }
}
