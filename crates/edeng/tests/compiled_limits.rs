//! The size and load time of a large compiled word list.

mod big_list;

use std::error::Error;
use std::time::{Duration, Instant};

use edeng::LoadError;

const MAX_BYTES: usize = 10_000_000;
const MAX_LOAD: Duration = Duration::from_millis(50);

/// One test for all four lists, so that no other load runs beside a timed one.
#[test]
#[cfg_attr(debug_assertions, ignore = "timed in release builds only")]
fn a_large_list_stays_within_its_limits() -> Result<(), Box<dyn Error>> {
    check(&big_list::tsv(big_list::LARGE))?;
    check(&big_list::rows(big_list::LARGE, str::to_string))?;
    check(&big_list::rows(big_list::LARGE, capitalised))?;
    check(&big_list::rows(big_list::LARGE, accented))
}

fn capitalised(written: &str) -> String {
    let (first, rest) = written.split_at(1);
    format!("{}{rest}", first.to_uppercase())
}

fn accented(written: &str) -> String {
    format!("{}Ê", capitalised(written))
}

/// The fastest of several loads. A run that other work on the machine slowed
/// does not count.
fn fastest_load(bytes: &[u8]) -> Result<Duration, LoadError> {
    let mut fastest = Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let engine = big_list::load(bytes)?;
        fastest = fastest.min(started.elapsed());
        drop(engine);
    }
    Ok(fastest)
}

fn check(source: &str) -> Result<(), Box<dyn Error>> {
    let bytes = big_list::compile(source)?;
    let load = fastest_load(&bytes)?;
    println!(
        "source {} B, compiled {} B, load {load:?}",
        source.len(),
        bytes.len()
    );
    assert!(source.len() < MAX_BYTES, "{} B", source.len());
    assert!(bytes.len() < MAX_BYTES);
    assert!(load < MAX_LOAD, "{load:?}");
    Ok(())
}
