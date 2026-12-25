//! Runs the published-format step of `.github/workflows/release.yaml` in a
//! scratch repository, against a fake `curl`.
//! Needs `bash`, `jq` and `git`, so it runs on Linux only.
#![cfg(target_os = "linux")]

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

type Test = Result<(), Box<dyn Error>>;

const STEP: &str = "Check that the published pack format is unchanged";
const LIVE: &str = "schema/language.schema.json";
const RELEASED: &str = "schema/released/0.2.0.schema.json";

const CURL: &str = r#"#!/bin/sh
case " $* " in
*" --fail "*" https://index.crates.io/ed/en/edeng "*) cat index ;;
*) echo "unexpected request: $*" >&2; exit 2 ;;
esac
"#;

struct Repository(PathBuf);

struct Outcome {
    passed: bool,
    log: String,
}

fn script() -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yaml");
    let workflow = fs::read_to_string(path)?;
    let (_, step) = workflow
        .split_once(&format!("- name: {STEP}\n"))
        .ok_or("no such step")?;
    let (_, block) = step.split_once("        run: |\n").ok_or("no run block")?;
    let lines = block.lines().map_while(|line| {
        line.strip_prefix("          ")
            .or(line.is_empty().then_some(""))
    });
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

fn mismatch(version: &str) -> String {
    format!("::error::{RELEASED} differs from the pack format of v{version}")
}

impl Repository {
    fn new(test: &str) -> Result<Self, Box<dyn Error>> {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("release-{test}"));
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(dir.join("schema/released"))?;
        fs::create_dir_all(dir.join("bin"))?;
        let repository = Self(dir);
        repository.write("bin/curl", CURL)?;
        let executable = fs::Permissions::from_mode(0o755);
        fs::set_permissions(repository.0.join("bin/curl"), executable)?;
        repository.git(&["init", "--quiet"])?;
        Ok(repository)
    }

    fn write(&self, name: &str, content: &str) -> Test {
        Ok(fs::write(self.0.join(name), content)?)
    }

    /// A command that sees no git setting or variable of the caller.
    fn command(&self, program: &str) -> Result<Command, Box<dyn Error>> {
        let path = std::env::var("PATH")?;
        let bin = self.0.join("bin");
        let mut command = Command::new(program);
        command
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", format!("{}:{path}", bin.display()))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        for role in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{role}_NAME"), "test");
            command.env(format!("GIT_{role}_EMAIL"), "test@example.org");
        }
        Ok(command)
    }

    fn git(&self, args: &[&str]) -> Test {
        let output = self.command("git")?.args(args).output()?;
        if output.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&output.stderr).into())
    }

    fn tag(&self, version: &str) -> Test {
        self.git(&["add", "schema"])?;
        self.git(&["commit", "--quiet", "--allow-empty", "-m", version])?;
        self.git(&["tag", &format!("v{version}")])
    }

    /// Tags a commit whose live and released format are both `format`.
    fn release(&self, version: &str, format: &str) -> Test {
        self.write(LIVE, format)?;
        self.write(RELEASED, format)?;
        self.tag(version)
    }

    fn publish(&self, versions: &[&str]) -> Test {
        let rows = versions
            .iter()
            .map(|version| format!("{{\"name\":\"edeng\",\"vers\":\"{version}\"}}\n"));
        self.write("index", &rows.collect::<String>())
    }

    fn check(&self, version: &str) -> Result<Outcome, Box<dyn Error>> {
        let output = self
            .command("bash")?
            .args(["-e", "-c", &script()?])
            .env("TAG", format!("v{version}"))
            .output()?;
        let log = [output.stdout, output.stderr].concat();
        Ok(Outcome {
            passed: output.status.success(),
            log: String::from_utf8(log)?,
        })
    }
}

#[test]
fn a_changed_copy_of_a_published_format_stops_the_release() -> Test {
    let repository = Repository::new("changed")?;
    repository.release("0.2.0-alpha.1", "old\n")?;
    repository.publish(&["0.1.0", "0.2.0-alpha.1"])?;
    repository.release("0.2.0-alpha.2", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.2")?;
    assert!(!outcome.passed, "{}", outcome.log);
    assert!(
        outcome.log.contains(&mismatch("0.2.0-alpha.1")),
        "{}",
        outcome.log
    );
    Ok(())
}

#[test]
fn every_published_version_of_the_numbers_counts() -> Test {
    let repository = Repository::new("every")?;
    repository.release("0.2.0-alpha.1", "old\n")?;
    repository.release("0.2.0-alpha.2", "new\n")?;
    repository.release("0.2.0-alpha.3", "new\n")?;
    for published in [
        ["0.2.0-alpha.1", "0.2.0-alpha.2"],
        ["0.2.0-alpha.2", "0.2.0-alpha.1"],
    ] {
        repository.publish(&published)?;
        let outcome = repository.check("0.2.0-alpha.3")?;
        assert!(!outcome.passed, "{published:?}: {}", outcome.log);
        assert!(
            outcome.log.contains(&mismatch("0.2.0-alpha.1")),
            "{}",
            outcome.log
        );
    }
    Ok(())
}

#[test]
fn a_yanked_version_counts() -> Test {
    let repository = Repository::new("yanked")?;
    repository.release("0.2.0-alpha.1", "old\n")?;
    repository.write("index", "{\"vers\":\"0.2.0-alpha.1\",\"yanked\":true}\n")?;
    repository.release("0.2.0-alpha.2", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.2")?;
    assert!(!outcome.passed, "{}", outcome.log);
    assert!(
        outcome.log.contains(&mismatch("0.2.0-alpha.1")),
        "{}",
        outcome.log
    );
    Ok(())
}

#[test]
fn a_build_suffix_is_not_part_of_the_release_numbers() -> Test {
    let repository = Repository::new("build")?;
    repository.release("0.2.0+one", "old\n")?;
    repository.publish(&["0.2.0+one"])?;
    repository.release("0.2.0+two", "new\n")?;
    let outcome = repository.check("0.2.0+two")?;
    assert!(!outcome.passed, "{}", outcome.log);
    assert!(
        outcome.log.contains(&mismatch("0.2.0+one")),
        "{}",
        outcome.log
    );
    Ok(())
}

#[test]
fn an_unchanged_copy_passes() -> Test {
    let repository = Repository::new("unchanged")?;
    repository.release("0.2.0-alpha.1", "same\n")?;
    repository.publish(&["0.2.0-alpha.1"])?;
    repository.release("0.2.0", "same\n")?;
    let outcome = repository.check("0.2.0")?;
    assert!(outcome.passed, "{}", outcome.log);
    Ok(())
}

#[test]
fn the_first_release_of_its_numbers_passes() -> Test {
    let repository = Repository::new("first")?;
    repository.write(LIVE, "old\n")?;
    repository.tag("0.1.0-alpha.1")?;
    repository.publish(&["0.1.0-alpha.1"])?;
    repository.release("0.2.0-alpha.1", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.1")?;
    assert!(outcome.passed, "{}", outcome.log);
    Ok(())
}

#[test]
fn a_published_tag_without_a_released_copy_still_counts() -> Test {
    let repository = Repository::new("no-copy")?;
    repository.write(LIVE, "old\n")?;
    repository.tag("0.2.0-alpha.1")?;
    repository.publish(&["0.2.0-alpha.1"])?;
    repository.release("0.2.0-alpha.2", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.2")?;
    assert!(!outcome.passed, "{}", outcome.log);
    assert!(
        outcome.log.contains(&mismatch("0.2.0-alpha.1")),
        "{}",
        outcome.log
    );
    Ok(())
}

#[test]
fn a_tag_that_was_never_published_does_not_count() -> Test {
    let repository = Repository::new("unpublished")?;
    repository.release("0.2.0-alpha.1", "good\n")?;
    repository.publish(&["0.2.0-alpha.1"])?;
    repository.release("0.2.0-alpha.2", "bad\n")?;
    repository.release("0.2.0-alpha.3", "good\n")?;
    let outcome = repository.check("0.2.0-alpha.3")?;
    assert!(outcome.passed, "{}", outcome.log);
    Ok(())
}

#[test]
fn a_published_version_without_a_tag_stops_the_release() -> Test {
    let repository = Repository::new("no-tag")?;
    repository.publish(&["0.2.0-alpha.1"])?;
    repository.release("0.2.0-alpha.2", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.2")?;
    assert!(!outcome.passed, "{}", outcome.log);
    let error = "::error::The pack format of v0.2.0-alpha.1, which is published, cannot be read";
    assert!(outcome.log.contains(error), "{}", outcome.log);
    Ok(())
}

#[test]
fn an_unreachable_index_stops_the_release() -> Test {
    let repository = Repository::new("no-index")?;
    repository.release("0.2.0-alpha.1", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.1")?;
    assert!(!outcome.passed, "{}", outcome.log);
    let error = "cat: index";
    assert!(outcome.log.contains(error), "{}", outcome.log);
    Ok(())
}

#[test]
fn an_empty_index_stops_the_release() -> Test {
    let repository = Repository::new("empty-index")?;
    repository.publish(&[])?;
    repository.release("0.2.0-alpha.1", "new\n")?;
    let outcome = repository.check("0.2.0-alpha.1")?;
    assert!(!outcome.passed, "{}", outcome.log);
    let error = "crates.io lists no version of edeng";
    assert!(outcome.log.contains(error), "{}", outcome.log);
    Ok(())
}
