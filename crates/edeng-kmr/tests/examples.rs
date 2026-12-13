//! The examples of the Kurmanji pack.

use std::error::Error;

use edeng_testkit::run_examples;

#[test]
fn every_example_of_the_pack_passes() -> Result<(), Box<dyn Error>> {
    let report = run_examples(&edeng_kmr::pack())?;
    assert!(report.checked > 0);
    assert_eq!(report.failures, []);
    Ok(())
}
