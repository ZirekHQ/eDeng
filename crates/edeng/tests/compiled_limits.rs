//! The size and load work of a large compiled word list.

mod big_list;

use std::error::Error;

const MAX_BYTES: usize = 10_000_000;
const MAX_STEPS_PER_BYTE: u64 = 2;

/// One test for all the lists, so that each load is counted alone.
#[test]
fn a_large_list_stays_within_its_limits() -> Result<(), Box<dyn Error>> {
    check(&big_list::tsv(big_list::LARGE))?;
    check(&big_list::rows(big_list::LARGE, str::to_string))?;
    check(&big_list::rows(big_list::LARGE, capitalised))?;
    check(&big_list::rows(big_list::LARGE, accented))?;
    check(&big_list::rows(big_list::LARGE, decomposed))
}

/// Takes the composing buffer of the respelling check.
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

fn check(source: &str) -> Result<(), Box<dyn Error>> {
    let bytes = big_list::compile(source)?;
    let (_, steps) = big_list::load(&bytes)?;
    println!(
        "source {} B, compiled {} B, load {steps} steps",
        source.len(),
        bytes.len()
    );
    assert!(source.len() < MAX_BYTES, "{} B", source.len());
    assert!(bytes.len() < MAX_BYTES);
    let limit = MAX_STEPS_PER_BYTE * bytes.len() as u64;
    assert!(steps < limit, "load took {steps} steps, over {limit}");
    Ok(())
}
