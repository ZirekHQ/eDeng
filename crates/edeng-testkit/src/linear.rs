use std::error::Error;
use std::fmt;
use std::hint::black_box;
use std::time::{Duration, Instant};

/// How many times larger the large input is than the small one.
const STEP: u32 = 16;

/// The geometric middle of the ratios of linear work, near 1, and quadratic work, near `STEP`.
const MAX_RATIO: u32 = 4;

/// Load can slow either side of one round, so the fastest of several rounds counts.
const MIN_ROUNDS: usize = 3;

const MAX_ROUNDS: usize = 5;

/// Work whose time grew faster than its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Superlinear {
    size: usize,
    small: Duration,
    large: Duration,
}

impl fmt::Display for Superlinear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { size, small, large } = self;
        let part = size / STEP as usize;
        write!(
            f,
            "not linear: {STEP} runs of size {part} took {small:?}, one run of size {size} took {large:?}"
        )
    }
}

impl Error for Superlinear {}

/// Checks that the time of `work` grows in proportion to the size of its input.
///
/// Fails when one run on the large input takes more than 4 times as long as the small runs together.
/// Compares one run on `input(size)` with 16 runs on `input(size / 16)`, so other load on the
/// machine slows both sides. Takes the fastest of at least 3 rounds for each side. The time to make
/// an input does not count. `size` is a multiple of 16, large enough that a run takes milliseconds
/// and small enough that quadratic work still ends.
pub fn check_linear<I, T>(
    size: usize,
    input: impl Fn(usize) -> I,
    work: impl Fn(&I) -> T,
) -> Result<(), Superlinear> {
    let small = input(size / STEP as usize);
    let large = input(size);
    judge(size, || {
        (time(STEP, || work(&small)), time(1, || work(&large)))
    })
}

fn time<T>(runs: u32, work: impl Fn() -> T) -> Duration {
    let run = |_| {
        let started = Instant::now();
        let done = black_box(work());
        let taken = started.elapsed();
        drop(done);
        taken
    };
    (0..runs).map(run).sum()
}

/// Passes when the fastest times are in proportion after `MIN_ROUNDS` or any later round.
fn judge(
    size: usize,
    mut measure: impl FnMut() -> (Duration, Duration),
) -> Result<(), Superlinear> {
    let (mut small, mut large) = (Duration::MAX, Duration::MAX);
    for round in 1..=MAX_ROUNDS {
        let (small_now, large_now) = measure();
        small = small.min(small_now);
        large = large.min(large_now);
        if round >= MIN_ROUNDS && large <= small.saturating_mul(MAX_RATIO) {
            return Ok(());
        }
    }
    Err(Superlinear { size, small, large })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    fn judged(rounds: &[(u64, u64)]) -> Result<(), Superlinear> {
        let mut rounds = rounds.iter().cycle();
        judge(1600, || {
            rounds
                .next()
                .map_or((ms(0), ms(0)), |(s, l)| (ms(*s), ms(*l)))
        })
    }

    #[test]
    fn load_on_both_sides_does_not_matter() {
        assert_eq!(judged(&[(10, 11)]), Ok(()));
        assert_eq!(judged(&[(90_000, 118_000)]), Ok(()));
    }

    #[test]
    fn one_slow_round_is_measured_again() {
        assert_eq!(judged(&[(10, 90), (10, 12)]), Ok(()));
    }

    #[test]
    fn one_round_with_a_slow_small_side_does_not_pass_quadratic_work() {
        assert!(judged(&[(100, 160), (10, 160), (90, 160)]).is_err());
    }

    #[test]
    fn quadratic_times_fail_and_both_are_named() {
        let error = judged(&[(10, 160), (12, 150)]).err();
        let message = error.map(|e| e.to_string());
        let want = "not linear: 16 runs of size 100 took 10ms, one run of size 1600 took 150ms";
        assert_eq!(message.as_deref(), Some(want));
    }

    fn numbers(size: usize) -> Vec<usize> {
        (0..size).collect()
    }

    #[test]
    fn a_single_scan_is_linear() {
        let scan = |all: &Vec<usize>| all.iter().map(|n| black_box(*n)).sum::<usize>();
        assert_eq!(check_linear(1_600_000, numbers, scan), Ok(()));
    }

    #[test]
    fn a_scan_for_each_item_is_not_linear() {
        let scan = |all: &Vec<usize>| {
            let before = |n: &usize| all.iter().take(*n).map(|m| black_box(*m)).sum::<usize>();
            all.iter().map(before).sum::<usize>()
        };
        assert!(check_linear(8_000, numbers, scan).is_err());
    }
}
