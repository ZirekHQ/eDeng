//! Runs the script of `.github/workflows/cla.yaml` against a fake `gh`.
//! Needs `bash`, `jq` and GNU `base64`, so it runs on Linux only.
#![cfg(target_os = "linux")]

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

type Test = Result<(), Box<dyn Error>>;

const SENTENCE: &str =
    "I have read the Zirek Individual Contributor License Agreement, version 2.0, and I agree to it.";
const PASSED: &[&str] = &["pending", "success"];
const FAILED: &[&str] = &["pending", "failure"];
const NO_RESULT: &[&str] = &["pending"];

struct Scenario {
    commits: Vec<Value>,
    opener: Value,
    base: &'static str,
    base_at_read: &'static str,
    count: Option<usize>,
    others: Vec<Value>,
    late: Vec<Value>,
    comments: Vec<Value>,
    signed: Vec<String>,
    conflicts: u32,
    api_error: bool,
    pull_error: bool,
    failed_listing: Option<u32>,
    event_head_sha: &'static str,
}

struct Outcome {
    code: Option<i32>,
    states: Vec<String>,
    comment: String,
    record: String,
    record_path: String,
    log: String,
}

impl Outcome {
    fn expect(&self, code: i32, states: &[&str]) {
        assert_eq!(
            (self.code, self.states.iter().map(String::as_str).collect()),
            (Some(code), states.to_vec()),
            "{}",
            self.log
        );
    }
}

fn scenario(commits: Vec<Value>) -> Scenario {
    Scenario {
        commits,
        opener: user("alice"),
        base: "main",
        base_at_read: "main",
        count: None,
        others: Vec::new(),
        late: Vec::new(),
        comments: Vec::new(),
        signed: Vec::new(),
        conflicts: 0,
        api_error: false,
        pull_error: false,
        failed_listing: None,
        event_head_sha: "",
    }
}

fn id(login: &str) -> u32 {
    let known = ["alice", "bob", "eve", "austek", "renovate[bot]"];
    let position = known.iter().position(|name| *name == login);
    position.map_or(99, |index| index as u32 + 1)
}

fn user(login: &str) -> Value {
    let kind = if login.ends_with("[bot]") {
        "Bot"
    } else {
        "User"
    };
    json!({"login": login, "id": id(login), "type": kind})
}

/// An address stands for an email that no GitHub account holds.
fn actor(who: &str) -> Value {
    match who {
        "web-flow" => json!({"email": "noreply@github.com", "user": null}),
        email if email.contains('@') => json!({"email": email, "user": null}),
        login => json!({
            "email": format!("{login}@example.org"),
            "user": {"login": login, "databaseId": id(login)},
        }),
    }
}

fn commit_of(authors: &[&str], committer: &str) -> Value {
    let nodes: Vec<Value> = authors.iter().map(|who| actor(who)).collect();
    json!({
        "oid": "abc",
        "committer": actor(committer),
        "authors": {"pageInfo": {"hasNextPage": false}, "nodes": nodes},
    })
}

fn commit(author: &str) -> Value {
    commit_of(&[author], author)
}

fn pull(opener: &Value, base: &str, sha: &str, commits: usize) -> Value {
    json!({"head": {"sha": sha}, "base": {"ref": base}, "commits": commits, "user": opener})
}

fn comment(login: &str, body: &str) -> Value {
    json!({"user": user(login), "body": body, "html_url": "u", "id": 1})
}

fn record(login: &str, version: &str) -> String {
    format!("{version}/{}", id(login))
}

fn workflow() -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/cla.yaml");
    Ok(fs::read_to_string(path)?)
}

fn script(workflow: &str) -> Result<String, Box<dyn Error>> {
    let (_, block) = workflow
        .split_once("        run: |\n")
        .ok_or("no run block")?;
    let lines = block
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line));
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

fn step_env(workflow: &str, key: &str) -> Result<String, Box<dyn Error>> {
    let prefix = format!("          {key}: ");
    let value = workflow
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .ok_or_else(|| format!("no {key} in the step environment"))?;
    Ok(value.trim_matches('"').to_owned())
}

fn fresh_dir() -> Result<PathBuf, Box<dyn Error>> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cla-{}-{number}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn write(dir: &Path, name: &str, content: impl ToString) -> Test {
    Ok(fs::write(dir.join(name), content.to_string())?)
}

fn write_pulls(dir: &Path, s: &Scenario) -> Test {
    let count = s.count.unwrap_or(s.commits.len());
    let this = pull(&s.opener, s.base, "abc", count);
    let open: Vec<&Value> = std::iter::once(&this).chain(&s.others).collect();
    let late: Vec<&Value> = open.iter().copied().chain(&s.late).collect();
    write(dir, "pull.json", &this)?;
    write(dir, "open.json", json!(open))?;
    write(dir, "late.json", json!(late))
}

fn write_scenario(dir: &Path, s: &Scenario) -> Test {
    let nodes: Vec<Value> = s.commits.iter().map(|c| json!({"commit": c})).collect();
    let request = json!({"baseRefName": s.base_at_read, "commits": {"nodes": nodes}});
    let page = json!({"data": {"repository": {"pullRequest": request}}});
    write_pulls(dir, s)?;
    write(dir, "commits.json", page)?;
    write(dir, "comments.json", json!(s.comments))?;
    write(dir, "signed", s.signed.join("\n") + "\n")?;
    write(dir, "conflicts", s.conflicts)?;
    if s.api_error {
        write(dir, "api_error", "")?;
    }
    if s.pull_error {
        write(dir, "pull_error", "")?;
    }
    if let Some(number) = s.failed_listing {
        write(dir, "failed_listing", number)?;
    }
    Ok(())
}

fn command(dir: &Path) -> Result<Command, Box<dyn Error>> {
    let workflow = workflow()?;
    let fakes = "gh() { bash \"$FAKE_GH\" \"$@\"; }\nsleep() { :; }\n";
    let mut command = Command::new("bash");
    command
        .arg("-c")
        .arg(format!("{fakes}{}", script(&workflow)?));
    for key in ["BRANCH", "ALLOWLIST", "CLA_VERSION", "SENTENCE", "MARKER"] {
        command.env(key, step_env(&workflow, key)?);
    }
    command
        .env(
            "FAKE_GH",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cla/gh.sh"),
        )
        .env("SCENARIO", dir)
        .envs([("REPO", "o/r"), ("PR", "1"), ("GH_TOKEN", "none")])
        .envs([("SERVER_URL", "https://github.com"), ("RUN_URL", "run")]);
    Ok(command)
}

/// The content of a file the fake wrote, or nothing when it wrote none.
fn posted(dir: &Path, name: &str) -> std::io::Result<String> {
    match fs::read_to_string(dir.join(name)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

fn run(s: Scenario) -> Result<Outcome, Box<dyn Error>> {
    let dir = fresh_dir()?;
    write_scenario(&dir, &s)?;
    let done = command(&dir)?
        .env("EVENT_HEAD_SHA", s.event_head_sha)
        .output()?;
    let outcome = Outcome {
        code: done.status.code(),
        states: posted(&dir, "states")?.lines().map(str::to_owned).collect(),
        comment: posted(&dir, "comment")?,
        record: posted(&dir, "record")?,
        record_path: posted(&dir, "record_path")?,
        log: String::from_utf8_lossy(&done.stderr).into_owned(),
    };
    fs::remove_dir_all(dir)?;
    Ok(outcome)
}

/// A pull request that a maintainer opened and authored, with `co_author` in a trailer.
fn with_co_author(co_author: &str) -> Scenario {
    Scenario {
        opener: user("austek"),
        ..scenario(vec![commit_of(&["austek", co_author], "austek")])
    }
}

fn by_maintainer() -> Scenario {
    Scenario {
        opener: user("austek"),
        ..scenario(vec![commit("austek")])
    }
}

fn agreeing(body: &str) -> Scenario {
    Scenario {
        comments: vec![comment("alice", body)],
        ..scenario(vec![commit("alice")])
    }
}

fn recorded(keys: Vec<String>) -> Scenario {
    Scenario {
        signed: keys,
        ..scenario(vec![commit("alice")])
    }
}

#[test]
fn the_test_and_the_workflow_hold_the_same_sentence() -> Test {
    assert_eq!(step_env(&workflow()?, "SENTENCE")?, SENTENCE);
    Ok(())
}

#[test]
fn unsigned_author_fails() -> Test {
    run(scenario(vec![commit("alice")]))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn agreement_sentence_passes() -> Test {
    run(agreeing(SENTENCE))?.expect(0, PASSED);
    Ok(())
}

#[test]
fn pasted_quote_passes() -> Test {
    run(agreeing(&format!("> {SENTENCE}\n")))?.expect(0, PASSED);
    Ok(())
}

#[test]
fn sentence_inside_a_reply_fails() -> Test {
    run(agreeing(&format!("> {SENTENCE}\n\nno")))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn comment_of_another_person_fails() -> Test {
    let s = Scenario {
        comments: vec![comment("bob", SENTENCE)],
        ..scenario(vec![commit("alice")])
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn many_agreement_comments_pass() -> Test {
    let repeated = json!({
        "user": user("alice"), "body": SENTENCE, "id": 1,
        "html_url": "https://github.com/o/r/pull/1#issuecomment-".repeat(3),
    });
    let s = Scenario {
        comments: vec![repeated; 3000],
        ..scenario(vec![commit("alice")])
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn record_by_user_id_passes() -> Test {
    run(recorded(vec![record("alice", "2.0")]))?.expect(0, PASSED);
    Ok(())
}

#[test]
fn record_by_login_fails() -> Test {
    run(recorded(vec!["alice".into(), "2.0/alice".into()]))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn record_of_another_version_fails() -> Test {
    run(recorded(vec![record("alice", "1.0")]))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn maintainer_passes() -> Test {
    run(by_maintainer())?.expect(0, PASSED);
    Ok(())
}

#[test]
fn unsigned_opener_fails() -> Test {
    let s = Scenario {
        opener: user("eve"),
        ..by_maintainer()
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn unlinked_author_email_fails() -> Test {
    let s = Scenario {
        signed: vec![record("alice", "2.0")],
        ..scenario(vec![commit("x@example.org")])
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn bot_opener_passes() -> Test {
    let s = Scenario {
        opener: user("renovate[bot]"),
        ..scenario(vec![commit_of(&["renovate[bot]"], "web-flow")])
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn bot_author_of_a_human_pull_request_fails() -> Test {
    let s = Scenario {
        signed: vec![record("alice", "2.0")],
        ..scenario(vec![commit_of(&["renovate[bot]"], "alice")])
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn over_250_commits_fails() -> Test {
    let s = Scenario {
        count: Some(251),
        ..by_maintainer()
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn api_error_leaves_the_status_pending() -> Test {
    let s = Scenario {
        api_error: true,
        ..scenario(vec![commit("alice")])
    };
    run(s)?.expect(1, NO_RESULT);
    Ok(())
}

#[test]
fn failed_pull_read_of_a_pull_request_event_leaves_the_status_pending() -> Test {
    let s = Scenario {
        pull_error: true,
        event_head_sha: "abc",
        ..by_maintainer()
    };
    run(s)?.expect(1, NO_RESULT);
    Ok(())
}

#[test]
fn pull_request_event_posts_pending_once() -> Test {
    let s = Scenario {
        event_head_sha: "abc",
        ..by_maintainer()
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn failed_opener_listing_posts_no_result() -> Test {
    let s = Scenario {
        failed_listing: Some(1),
        others: vec![pull(&user("eve"), "main", "abc", 1)],
        ..by_maintainer()
    };
    run(s)?.expect(1, NO_RESULT);
    Ok(())
}

#[test]
fn failed_opener_recheck_turns_the_status_red() -> Test {
    let s = Scenario {
        failed_listing: Some(2),
        ..by_maintainer()
    };
    run(s)?.expect(0, &["pending", "success", "failure"]);
    Ok(())
}

#[test]
fn moved_head_leaves_the_status_pending() -> Test {
    let mut other = commit("austek");
    if let Some(oid) = other.get_mut("oid") {
        *oid = json!("def");
    }
    let s = Scenario {
        commits: vec![other],
        ..by_maintainer()
    };
    run(s)?.expect(1, NO_RESULT);
    Ok(())
}

#[test]
fn base_changed_before_the_commit_read_leaves_the_status_pending() -> Test {
    let s = Scenario {
        base_at_read: "dev",
        ..by_maintainer()
    };
    run(s)?.expect(1, NO_RESULT);
    Ok(())
}

#[test]
fn other_base_posts_nothing() -> Test {
    let s = Scenario {
        base: "dev",
        ..by_maintainer()
    };
    run(s)?.expect(0, &[]);
    Ok(())
}

#[test]
fn base_changed_after_a_pull_request_event_does_not_stay_pending() -> Test {
    let s = Scenario {
        base: "dev",
        event_head_sha: "abc",
        ..by_maintainer()
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn unsigned_opener_of_the_same_head_fails() -> Test {
    let s = Scenario {
        others: vec![pull(&user("eve"), "main", "abc", 1)],
        ..by_maintainer()
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn opener_of_another_head_is_ignored() -> Test {
    let s = Scenario {
        others: vec![pull(&user("eve"), "main", "zzz", 1)],
        ..by_maintainer()
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn bot_stays_exempt_beside_a_human_pull_request() -> Test {
    let s = Scenario {
        opener: user("austek"),
        others: vec![pull(&user("renovate[bot]"), "main", "abc", 1)],
        ..scenario(vec![commit_of(&["renovate[bot]"], "web-flow")])
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn agreement_is_recorded_for_the_author() -> Test {
    let outcome = run(agreeing(SENTENCE))?;
    let mut record: Value = serde_json::from_str(&outcome.record)?;
    let recorded_at = record
        .as_object_mut()
        .and_then(|fields| fields.remove("recorded_at"));
    assert!(
        recorded_at.is_some_and(|at| at.is_string()),
        "{}",
        outcome.record
    );
    assert_eq!(
        (outcome.record_path.as_str(), record),
        (
            "signatures/2.0/1.json",
            json!({"login": "alice", "user_id": 1, "cla_version": "2.0", "pull_request": 1, "comment": "u"}),
        )
    );
    Ok(())
}

#[test]
fn record_conflict_is_retried() -> Test {
    let s = Scenario {
        conflicts: 2,
        ..agreeing(SENTENCE)
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn endless_record_conflict_leaves_the_status_pending() -> Test {
    let s = Scenario {
        conflicts: 99,
        ..agreeing(SENTENCE)
    };
    run(s)?.expect(1, NO_RESULT);
    Ok(())
}

#[test]
fn unsigned_co_author_fails() -> Test {
    run(with_co_author("bob"))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn signed_co_author_passes() -> Test {
    let s = Scenario {
        signed: vec![record("bob", "2.0")],
        ..with_co_author("bob")
    };
    run(s)?.expect(0, PASSED);
    Ok(())
}

#[test]
fn unlinked_co_author_fails() -> Test {
    run(with_co_author("y@example.org"))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn linked_bot_co_author_passes() -> Test {
    run(with_co_author("renovate[bot]"))?.expect(0, PASSED);
    Ok(())
}

#[test]
fn typed_bot_email_fails() -> Test {
    run(with_co_author("some-app[bot]@users.noreply.github.com"))?.expect(0, FAILED);
    Ok(())
}

#[test]
fn over_100_authors_on_one_commit_fails() -> Test {
    let mut crowded = commit("austek");
    if let Some(more) = crowded.pointer_mut("/authors/pageInfo/hasNextPage") {
        *more = json!(true);
    }
    let s = Scenario {
        commits: vec![crowded],
        ..by_maintainer()
    };
    run(s)?.expect(0, FAILED);
    Ok(())
}

#[test]
fn opener_arriving_during_the_run_turns_the_status_and_comment_red() -> Test {
    let earlier = json!({
        "user": {"login": "github-actions[bot]", "id": 7},
        "body": "<!-- cla-check -->\nold", "html_url": "u", "id": 9,
    });
    let s = Scenario {
        comments: vec![earlier],
        late: vec![pull(&user("eve"), "main", "abc", 1)],
        ..by_maintainer()
    };
    let outcome = run(s)?;
    outcome.expect(0, &["pending", "success", "failure"]);
    assert!(
        outcome
            .comment
            .contains("pull requests with this commit changed or are unreadable"),
        "{}",
        outcome.comment
    );
    assert!(outcome.comment.contains(SENTENCE), "{}", outcome.comment);
    Ok(())
}
