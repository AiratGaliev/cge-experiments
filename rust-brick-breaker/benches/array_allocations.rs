//! Allocation-only probe for the dynamic indexed Array access paths.
//!
//! This executable intentionally sits outside Criterion: a process-wide
//! counting allocator would perturb the latency benchmarks. Property atoms
//! are pre-warmed before counting, so generic-path allocations represent
//! per-access key materialization rather than first-use atom-table growth.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use ogma_runtime::{Heap, HeapConfig, Value};

const SIZES: [u32; 4] = [16, 64, 256, 1024];
const PASSES: u64 = 128;

static TRACK_ALLOCATIONS: AtomicBool = AtomicBool::new(false);
static ALLOCATION_CALLS: AtomicU64 = AtomicU64::new(0);
static DEALLOCATION_CALLS: AtomicU64 = AtomicU64::new(0);
static REALLOCATION_CALLS: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);
static FREED_BYTES: AtomicU64 = AtomicU64::new(0);

struct CountingSystem;

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingSystem = CountingSystem;

// SAFETY: every operation is delegated to System with the original layout
// and pointer; the counters are independent atomics and do not affect memory.
unsafe impl GlobalAlloc for CountingSystem {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged to the system allocator.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() && TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
            ALLOCATION_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged to the system allocator.
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() && TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
            ALLOCATION_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: forwarded unchanged to the system allocator.
        let result = unsafe { System.realloc(pointer, layout, new_size) };
        if !result.is_null() && TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
            REALLOCATION_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOCATION_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        result
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
            DEALLOCATION_CALLS.fetch_add(1, Ordering::Relaxed);
            FREED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { System.dealloc(pointer, layout) };
    }
}

#[derive(Clone, Copy)]
struct AllocationSnapshot {
    allocations: u64,
    reallocations: u64,
    deallocations: u64,
    allocated_bytes: u64,
    freed_bytes: u64,
}

fn measure_allocations(mut operation: impl FnMut()) -> AllocationSnapshot {
    TRACK_ALLOCATIONS.store(false, Ordering::SeqCst);
    ALLOCATION_CALLS.store(0, Ordering::Relaxed);
    DEALLOCATION_CALLS.store(0, Ordering::Relaxed);
    REALLOCATION_CALLS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    FREED_BYTES.store(0, Ordering::Relaxed);

    TRACK_ALLOCATIONS.store(true, Ordering::SeqCst);
    operation();
    TRACK_ALLOCATIONS.store(false, Ordering::SeqCst);

    AllocationSnapshot {
        allocations: ALLOCATION_CALLS.load(Ordering::Relaxed),
        reallocations: REALLOCATION_CALLS.load(Ordering::Relaxed),
        deallocations: DEALLOCATION_CALLS.load(Ordering::Relaxed),
        allocated_bytes: ALLOCATED_BYTES.load(Ordering::Relaxed),
        freed_bytes: FREED_BYTES.load(Ordering::Relaxed),
    }
}

fn report(storage: &str, operation: &str, count: u32, passes: u64, stats: AllocationSnapshot) {
    let operations = u64::from(count) * passes;
    println!(
        "{storage}/{operation}/{count}: operations={operations}, allocs={}, reallocs={}, frees={}, allocated_bytes={}, freed_bytes={}, allocs/op={:.6}, allocated_bytes/op={:.6}",
        stats.allocations,
        stats.reallocations,
        stats.deallocations,
        stats.allocated_bytes,
        stats.freed_bytes,
        stats.allocations as f64 / operations as f64,
        stats.allocated_bytes as f64 / operations as f64,
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Managed Array indexed-access allocation probe (optimized build)");
    println!("The generic path's numeric property keys are pre-interned before measurement.");
    println!("Each case performs {PASSES} passes; no latency measurements are taken.");

    for (storage, first_index) in [("dense", 0_u32), ("sparse", 1024_u32)] {
        for count in SIZES {
            let mut heap = Heap::new(HeapConfig::default())?;
            let scope = heap.open_scope()?;
            let array = heap.allocate_array()?;
            heap.scope_root(scope, array)?;

            for offset in 0..count {
                heap.write_array_element(
                    array,
                    first_index + offset,
                    Value::number(f64::from(offset)),
                )?;
            }

            // Warm the property-atom cache outside the measured section. The
            // conversion itself still runs for every generic access below.
            for offset in 0..count {
                let key = heap.to_property_key(Value::number(f64::from(first_index + offset)))?;
                black_box(heap.get_property(array, key)?);
            }

            let fast_get = measure_allocations(|| {
                let mut checksum = 0.0;
                for _ in 0..PASSES {
                    for offset in 0..count {
                        let value = heap
                            .get_element(array, Value::number(f64::from(first_index + offset)))
                            .expect("fast get succeeds");
                        checksum += value.as_number().expect("numeric element");
                    }
                }
                black_box(checksum);
            });
            report(storage, "fast_get", count, PASSES, fast_get);

            let generic_get = measure_allocations(|| {
                let mut checksum = 0.0;
                for _ in 0..PASSES {
                    for offset in 0..count {
                        let key = heap
                            .to_property_key(Value::number(f64::from(first_index + offset)))
                            .expect("generic key conversion succeeds");
                        let value = heap.get_property(array, key).expect("generic get succeeds");
                        checksum += value.as_number().expect("numeric element");
                    }
                }
                black_box(checksum);
            });
            report(storage, "generic_get", count, PASSES, generic_get);

            let fast_set = measure_allocations(|| {
                for pass in 0..PASSES {
                    for offset in 0..count {
                        heap.set_element(
                            array,
                            Value::number(f64::from(first_index + offset)),
                            Value::number((offset + pass as u32) as f64),
                        )
                        .expect("fast set succeeds");
                    }
                }
            });
            report(storage, "fast_set", count, PASSES, fast_set);

            let generic_set = measure_allocations(|| {
                for pass in 0..PASSES {
                    for offset in 0..count {
                        let key = heap
                            .to_property_key(Value::number(f64::from(first_index + offset)))
                            .expect("generic key conversion succeeds");
                        heap.set_property_or_throw(
                            array,
                            key,
                            Value::number((offset + pass as u32) as f64),
                        )
                        .expect("generic set succeeds");
                    }
                }
            });
            report(storage, "generic_set", count, PASSES, generic_set);

            heap.close_scope(scope)?;
        }
    }

    Ok(())
}
