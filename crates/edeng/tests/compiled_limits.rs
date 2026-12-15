//! The size and load time of a large compiled word list.

mod big_list;

use std::error::Error;
use std::time::{Duration, Instant};

use edeng::LoadError;

const MAX_BYTES: usize = 10_000_000;
const MAX_LOAD: Duration = Duration::from_millis(50);
const MAX_DECOMPOSED_LOAD: Duration = Duration::from_millis(500);

/// One test for all the lists, so that no other load runs beside a timed one.
#[test]
#[cfg_attr(debug_assertions, ignore = "timed in release builds only")]
fn a_large_list_stays_within_its_limits() -> Result<(), Box<dyn Error>> {
    check(&big_list::tsv(big_list::LARGE), MAX_LOAD)?;
    check(&big_list::rows(big_list::LARGE, str::to_string), MAX_LOAD)?;
    check(&big_list::rows(big_list::LARGE, capitalised), MAX_LOAD)?;
    check(&big_list::rows(big_list::LARGE, accented), MAX_LOAD)?;
    check(
        &big_list::rows(big_list::LARGE, decomposed),
        MAX_DECOMPOSED_LOAD,
    )
}

/// Takes the buffered check, so it has its own limit.
fn decomposed(written: &str) -> String {
    format!("{}E\u{302}", capitalised(written))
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

fn check(source: &str, limit: Duration) -> Result<(), Box<dyn Error>> {
    let bytes = big_list::compile(source)?;
    let load = fastest_load(&bytes)?;
    println!(
        "source {} B, compiled {} B, load {load:?}",
        source.len(),
        bytes.len()
    );
    assert!(source.len() < MAX_BYTES, "{} B", source.len());
    assert!(bytes.len() < MAX_BYTES);
    assert!(load < limit, "load {load:?} exceeds {limit:?}");
    Ok(())
}
