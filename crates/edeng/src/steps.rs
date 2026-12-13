use std::cell::Cell;

thread_local! {
    static STEPS: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn add(count: usize) {
    STEPS.with(|steps| steps.set(steps.get().wrapping_add(count as u64)));
}

/// The steps this thread has taken. Only the difference of two readings means
/// anything.
pub(crate) fn total() -> u64 {
    STEPS.with(Cell::get)
}
