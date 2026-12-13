use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use edeng_testkit::{accuracy, dropped, Accuracy};

const HELD_OUT: &str = "../crates/edeng-kmr/tests/held_out.tsv";
const USAGE: &str = "usage: cargo xtask accuracy [<list> | --base <checkout>]";
const BASE_XTASK: &[&str] = &["run", "--locked", "--quiet", "-p", "xtask", "--"];

/// What one run of the base `xtask` did.
struct Ran {
    ok: bool,
    stdout: String,
    stderr: String,
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    match args {
        [] => report(&held_out()),
        [flag, base] if flag == "--base" => gate(Path::new(base)),
        [list] if !list.starts_with('-') => report(Path::new(list)),
        _ => Err(USAGE.into()),
    }
}

fn report(list: &Path) -> Result<(), Box<dyn Error>> {
    writeln!(io::stdout(), "{}", line(&measure(list)?))?;
    Ok(())
}

fn gate(base: &Path) -> Result<(), Box<dyn Error>> {
    let list = held_out();
    let head = measure(&list)?;
    let base = checkout_accuracy(base, &list)?;
    writeln!(io::stdout(), "{}", verdict(base, head)?)?;
    Ok(())
}

fn held_out() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(HELD_OUT)
}

fn measure(list: &Path) -> Result<Accuracy, Box<dyn Error>> {
    let name = list.display();
    let tsv = fs::read_to_string(list).map_err(|e| format!("{name}: {e}"))?;
    let score = accuracy(&edeng_kmr::phonemizer()?, &tsv);
    Ok(score.map_err(|e| format!("{name}: {e}"))?)
}

/// `None` when the checkout at `base` has no `xtask` crate or no accuracy command.
fn checkout_accuracy(base: &Path, list: &Path) -> Result<Option<Accuracy>, Box<dyn Error>> {
    if !base.is_dir() {
        return Err(format!("no base checkout at {}", base.display()).into());
    }
    if !base.join("xtask/Cargo.toml").is_file() {
        return Ok(None);
    }
    base_accuracy(|args| cargo_xtask(base, args), list)
}

/// Builds inside `base` with its own `CARGO_TARGET_DIR`, so that a shared target
/// directory cannot hand the base run the build of the head.
fn base_command(base: &Path, args: &[&OsStr]) -> Command {
    let mut cargo = Command::new("cargo");
    cargo.args(BASE_XTASK).args(args).current_dir(base);
    cargo.env("CARGO_TARGET_DIR", "target");
    cargo
}

fn cargo_xtask(base: &Path, args: &[&OsStr]) -> Result<Ran, Box<dyn Error>> {
    let output = base_command(base, args).output()?;
    Ok(Ran {
        ok: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Asks for the usage first, so that a missing command is not read from a
/// failed run.
fn base_accuracy(
    cargo: impl Fn(&[&OsStr]) -> Result<Ran, Box<dyn Error>>,
    list: &Path,
) -> Result<Option<Accuracy>, Box<dyn Error>> {
    let usage = cargo(&[])?;
    match offers_accuracy(&usage.stderr) {
        None => Err(format!("the base xtask did not run:\n{}", usage.stderr).into()),
        Some(false) => Ok(None),
        Some(true) => scored(&cargo(&["accuracy".as_ref(), list.as_os_str()])?).map(Some),
    }
}

fn scored(ran: &Ran) -> Result<Accuracy, Box<dyn Error>> {
    let score = parse_line(&ran.stdout).filter(|_| ran.ok);
    let failed = || format!("the base accuracy run failed:\n{}", ran.stderr);
    Ok(score.ok_or_else(failed)?)
}

fn offers_accuracy(usage: &str) -> Option<bool> {
    let commands = usage
        .lines()
        .find_map(|l| l.strip_prefix("usage: cargo xtask <")?.strip_suffix('>'))?;
    Some(commands.split('|').any(|command| command == "accuracy"))
}

fn line(score: &Accuracy) -> String {
    let (reviewed, errors) = (score.reviewed, score.errors);
    if reviewed == 0 {
        return "reviewed 0, word error rate n/a".to_owned();
    }
    let rate = errors as f64 * 100.0 / reviewed as f64;
    format!("reviewed {reviewed}, word error rate {rate:.2}% (errors: {errors})")
}

fn parse_line(output: &str) -> Option<Accuracy> {
    let line = output.lines().find_map(|l| l.strip_prefix("reviewed "))?;
    let (reviewed, rate) = line.split_once(", word error rate ")?;
    let errors = match rate {
        "n/a" => "0",
        _ => rate.split_once("(errors: ")?.1.strip_suffix(')')?,
    };
    Some(Accuracy::new(reviewed.parse().ok()?, errors.parse().ok()?))
}

fn verdict(base: Option<Accuracy>, head: Accuracy) -> Result<String, String> {
    let head_line = format!("head: {}", line(&head));
    let Some(base) = base else {
        let skipped = "base has no accuracy command, so the gate passes";
        return Ok(format!("{head_line}\n{skipped}"));
    };
    let both = format!("base: {}\n{head_line}", line(&base));
    if dropped(&base, &head) {
        return Err(format!("{both}\nthe word error rate rose above the base"));
    }
    Ok(both)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERS: &str = "usage: cargo xtask <accuracy|check>";

    fn ran(ok: bool, stdout: &str, stderr: &str) -> Result<Ran, Box<dyn Error>> {
        let (stdout, stderr) = (stdout.to_owned(), stderr.to_owned());
        Ok(Ran { ok, stdout, stderr })
    }

    /// A base whose usage is `usage` and whose accuracy run is `ok`, `stdout`.
    fn base(usage: &str, ok: bool, stdout: &str) -> Result<Option<Accuracy>, Box<dyn Error>> {
        let cargo = |args: &[&OsStr]| match args {
            [] => ran(false, "", usage),
            _ => ran(ok, stdout, "boom"),
        };
        base_accuracy(cargo, Path::new("list.tsv"))
    }

    #[test]
    fn the_base_builds_in_its_own_target_directory() -> Result<(), Box<dyn Error>> {
        let cargo = base_command(Path::new("base"), &[]);
        let target = (OsStr::new("CARGO_TARGET_DIR"), Some(OsStr::new("target")));
        assert!(cargo.get_envs().any(|env| env == target));
        assert_eq!(cargo.get_current_dir(), Some(Path::new("base")));
        Ok(())
    }

    #[test]
    fn the_line_prints_the_rate() -> Result<(), Box<dyn Error>> {
        let none = line(&Accuracy::new(0, 0));
        assert_eq!(none, "reviewed 0, word error rate n/a");
        let some = line(&Accuracy::new(3, 1));
        assert_eq!(some, "reviewed 3, word error rate 33.33% (errors: 1)");
        Ok(())
    }

    #[test]
    fn a_printed_line_reads_back() -> Result<(), Box<dyn Error>> {
        for score in [Accuracy::new(0, 0), Accuracy::new(2000, 7)] {
            let output = format!("noise\n{}\n", line(&score));
            assert_eq!(parse_line(&output), Some(score));
        }
        assert_eq!(parse_line("reviewed many"), None);
        Ok(())
    }

    #[test]
    fn a_base_with_the_command_is_scored() -> Result<(), Box<dyn Error>> {
        let output = "reviewed 2, word error rate 50.00% (errors: 1)\n";
        assert_eq!(base(OFFERS, true, output)?, Some(Accuracy::new(2, 1)));
        Ok(())
    }

    #[test]
    fn a_base_without_the_command_is_skipped() -> Result<(), Box<dyn Error>> {
        assert_eq!(base("usage: cargo xtask <check|data>", false, "")?, None);
        Ok(())
    }

    #[test]
    fn a_failing_base_run_is_an_error() -> Result<(), Box<dyn Error>> {
        assert!(base(OFFERS, false, "").is_err());
        assert!(base(OFFERS, true, "nothing").is_err());
        assert!(base("error: could not compile", true, "").is_err());
        Ok(())
    }

    #[test]
    fn this_usage_offers_the_command() -> Result<(), Box<dyn Error>> {
        let usage = crate::dispatch(&[]).err().ok_or("no usage")?;
        assert_eq!(offers_accuracy(&usage.to_string()), Some(true));
        Ok(())
    }

    #[test]
    fn a_drop_fails_the_gate() -> Result<(), Box<dyn Error>> {
        let (good, bad) = (Accuracy::new(1000, 0), Accuracy::new(1000, 1));
        assert!(verdict(Some(good), bad).is_err());
        assert!(verdict(Some(bad), good).is_ok());
        Ok(())
    }

    #[test]
    fn a_missing_base_command_passes_and_says_so() -> Result<(), Box<dyn Error>> {
        let message = verdict(None, Accuracy::new(1000, 9))?;
        assert!(message.contains("no accuracy command"), "{message}");
        assert!(message.contains("errors: 9"), "{message}");
        Ok(())
    }

    #[test]
    fn the_committed_list_parses() -> Result<(), Box<dyn Error>> {
        measure(&held_out())?;
        Ok(())
    }
}
