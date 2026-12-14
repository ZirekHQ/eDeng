//! The size and load time of a large compiled word list.

mod big_list;

use std::error::Error;
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 10_000_000;
const MAX_LOAD: Duration = Duration::from_millis(50);

#[test]
#[cfg_attr(debug_assertions, ignore = "timed in release builds only")]
fn a_large_list_stays_within_its_limits() -> Result<(), Box<dyn Error>> {
    check(&big_list::tsv(big_list::LARGE))
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed in release builds only")]
fn a_large_list_of_respellings_stays_within_its_limits() -> Result<(), Box<dyn Error>> {
    check(&big_list::rows(big_list::LARGE, str::to_string))
}

fn check(source: &str) -> Result<(), Box<dyn Error>> {
    let bytes = big_list::compile(source)?;
    let started = Instant::now();
    let engine = big_list::load(&bytes)?;
    let load = started.elapsed();
    drop(engine);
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
