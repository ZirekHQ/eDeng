//! Checks which `NOTICE` credits the projects that only the Kurmanji pack holds material from.

use std::error::Error;
use std::fs;
use std::path::Path;

type Test = Result<(), Box<dyn Error>>;

const ESPEAK_LINE: &str = "Material derived from eSpeak NG is only in `crates/edeng-kmr/`.";
const UPSTREAMS: &[&str] = &[
    "github.com/espeak-ng/espeak-ng",
    "github.com/eugenehp/espeak-ng-rs",
    "github.com/ZirekHQ/dengjen",
];

fn notice(path: &str) -> Result<String, std::io::Error> {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
}

#[test]
fn the_root_notice_scopes_espeak_to_the_kurmanji_pack() -> Test {
    let root = notice("../NOTICE")?;
    assert!(root.contains(ESPEAK_LINE));
    for url in UPSTREAMS {
        assert!(!root.contains(url), "{url}");
    }
    Ok(())
}

#[test]
fn the_kurmanji_pack_keeps_the_upstream_credits() -> Test {
    let pack = notice("../crates/edeng-kmr/NOTICE")?;
    for url in UPSTREAMS {
        assert!(pack.contains(url), "{url}");
    }
    Ok(())
}
