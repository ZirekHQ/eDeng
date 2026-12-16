//! Repository tasks: `cargo xtask check` runs every gate.

mod accuracy;
mod audit;
mod compare;
mod compare_file;
mod eng_tagger;
mod eng_words;
mod schema;
#[cfg(all(test, unix))]
mod temp_dir;
mod trace;

use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::process::{Command, ExitCode, ExitStatus};

struct Step {
    name: &'static str,
    program: &'static str,
    args: &'static [&'static str],
}

impl Step {
    const fn cargo(name: &'static str, args: &'static [&'static str]) -> Self {
        Self {
            name,
            program: "cargo",
            args,
        }
    }

    fn run(&self) -> Result<(), StepFailure> {
        let step = self.name;
        let status = Command::new(self.program)
            .args(self.args)
            .current_dir(schema::root())
            .status()
            .map_err(|source| StepFailure::Spawn { step, source })?;
        if status.success() {
            Ok(())
        } else {
            Err(StepFailure::Exit { step, status })
        }
    }
}

#[derive(Debug)]
enum StepFailure {
    Spawn {
        step: &'static str,
        source: io::Error,
    },
    Exit {
        step: &'static str,
        status: ExitStatus,
    },
}

impl fmt::Display for StepFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn { step, source } => write!(f, "step `{step}` did not start: {source}"),
            Self::Exit { step, status } => write!(f, "step `{step}` failed: {status}"),
        }
    }
}

impl Error for StepFailure {}

const USAGE: &str =
    "usage: cargo xtask <accuracy|check|compare-espeak|compare-file|data|eng-tagger|eng-words|schema|trace>";
const FORMAT: &[&str] = &["fmt", "--all", "--", "--check"];
const LINT: &[&str] = &[
    "clippy",
    "--locked",
    "--all-targets",
    "--",
    "-D",
    "warnings",
];
const TEST: &[&str] = &["test", "--locked", "--release", "--no-fail-fast"];
const FUZZ: &[&str] = &["check", "--locked", "--manifest-path", "fuzz/Cargo.toml"];
const DATA: &[&str] = &["run", "--locked", "--quiet", "-p", "xtask", "--", "data"];
const WASM32: &[&str] = &[
    "build",
    "--locked",
    "--target",
    "wasm32-unknown-unknown",
    "-p",
    "edeng",
    "-p",
    "edeng-normalize",
    "-p",
    "edeng-kmr",
    "-p",
    "edeng-eng",
    "-p",
    "edeng-eng-words",
    "-p",
    "edeng-eng-tagger",
    "-p",
    "edeng-testkit",
];

fn steps() -> Vec<Step> {
    vec![
        Step::cargo("format", FORMAT),
        Step::cargo("lint", LINT),
        Step::cargo("test", TEST),
        Step::cargo("wasm32", WASM32),
        Step::cargo("fuzz", FUZZ),
        Step::cargo("data", DATA),
    ]
}

fn check() -> Result<(), StepFailure> {
    check_steps(&steps())
}

fn check_steps(steps: &[Step]) -> Result<(), StepFailure> {
    steps.iter().try_for_each(Step::run)
}

fn dispatch(args: &[String]) -> Result<(), Box<dyn Error>> {
    let (command, rest) = args.split_first().map_or(("", args), |(c, r)| (c, r));
    match command {
        "accuracy" => accuracy::run(rest),
        "check" => Ok(check()?),
        "compare-espeak" => compare::run(rest),
        "compare-file" => compare_file::run(rest),
        "data" => audit::audit_packs(),
        "eng-tagger" => eng_tagger::run(rest),
        "eng-words" => eng_words::run(rest),
        "schema" => Ok(schema::write_schema()?),
        "trace" => trace::print(rest),
        _ => Err(USAGE.into()),
    }
}

fn arguments(args: impl Iterator<Item = OsString>) -> Result<Vec<String>, &'static str> {
    args.map(|arg| arg.into_string().map_err(|_| USAGE))
        .collect()
}

fn run(args: impl Iterator<Item = OsString>) -> Result<(), Box<dyn Error>> {
    dispatch(&arguments(args)?)
}

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A closed stderr leaves nowhere to report to.
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_non_utf8_argument_is_a_usage_error() {
        use std::os::unix::ffi::OsStringExt;

        let args = [OsString::from("trace"), OsString::from_vec(vec![0xff])];
        assert_eq!(arguments(args.into_iter()), Err(USAGE));
    }

    #[test]
    fn check_runs_every_gate() {
        let names: Vec<_> = steps().iter().map(|s| s.name).collect();
        assert_eq!(names, ["format", "lint", "test", "wasm32", "fuzz", "data"]);
    }

    #[test]
    fn wasm32_builds_every_package_in_crates() -> io::Result<()> {
        let entries =
            std::fs::read_dir(schema::root().join("crates"))?.collect::<io::Result<Vec<_>>>()?;
        let mut packages: Vec<_> = entries
            .iter()
            .filter(|entry| entry.path().join("Cargo.toml").is_file())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        packages.sort();
        let flags = WASM32.windows(2).filter(|pair| pair.first() == Some(&"-p"));
        let mut built: Vec<_> = flags.filter_map(|pair| pair.get(1)).collect();
        built.sort();
        assert_eq!(built, packages.iter().collect::<Vec<_>>());
        Ok(())
    }

    #[test]
    fn a_step_runs_from_the_workspace_root() {
        let step = Step {
            name: "root",
            program: "git",
            args: &["ls-files", "--error-unmatch", "fuzz/Cargo.toml"],
        };
        assert!(check_steps(&[step]).is_ok());
    }

    fn failing_step() -> Step {
        Step {
            name: "broken",
            program: "git",
            args: &["config", "--get", "edeng.no-such-key"],
        }
    }

    #[test]
    fn a_failing_step_stops_the_check() {
        let failing = failing_step();
        let unreachable = Step {
            name: "later",
            program: "no-such-program",
            args: &[],
        };
        let result = check_steps(&[failing, unreachable]);
        assert!(matches!(
            result,
            Err(StepFailure::Exit { step: "broken", .. })
        ));
    }

    #[test]
    fn a_missing_program_is_a_failure() {
        let missing = Step {
            name: "missing",
            program: "no-such-program",
            args: &[],
        };
        let result = check_steps(&[missing]);
        assert!(matches!(
            result,
            Err(StepFailure::Spawn {
                step: "missing",
                ..
            })
        ));
    }
}
