//! Two word lists in one pack, `words.tsv` and `volunteers.tsv`, from synthetic
//! packs and from pack folders on disk.

mod synthetic;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

use edeng::{Input, LoadError, Pack, Phonemizer};
use synthetic::{compile, compiled, load, parsed, source, MANIFEST};

const WORDS: &str = "words.tsv";
const VOLUNTEERS: &str = "volunteers.tsv";

type Fault = (String, usize, String);

fn entry(file: &str) -> String {
    format!("\n[[data]]\nfile = \"{file}\"\nlicence = \"MIT\"\nsource = \"test\"\n")
}

fn manifest(files: &[&str]) -> String {
    let entries: String = files.iter().map(|file| entry(file)).collect();
    format!("{MANIFEST}{entries}")
}

fn both() -> String {
    manifest(&[WORDS, VOLUNTEERS])
}

fn lists(words: &str, volunteers: &str) -> Result<Phonemizer, LoadError> {
    let files = [
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    load(&both(), &files)
}

fn with_when(rows: &str) -> String {
    format!("written\tsay\tnote\twhen\n{rows}")
}

fn said(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(edeng::Sentence::text).collect()
}

fn fault(error: LoadError) -> Fault {
    (error.file, error.line, error.message)
}

fn refusal(result: Result<Phonemizer, LoadError>) -> Option<Fault> {
    result.err().map(fault)
}

fn named(file: &str, line: usize, message: &str) -> Fault {
    (file.to_string(), line, message.to_string())
}

fn compiled_pack(manifest: &str, files: &[(&str, &[u8])]) -> Result<Vec<u8>, Vec<Fault>> {
    let mut all = vec![("language.toml", manifest.as_bytes())];
    all.extend_from_slice(files);
    let compiled = Phonemizer::compile_pack(&Pack::new(&all));
    compiled.map_err(|errors| errors.into_iter().map(fault).collect())
}

fn problems(words: &str, volunteers: &str) -> Vec<Fault> {
    let manifest = both();
    let files = [
        ("language.toml", manifest.as_bytes()),
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    let found = Phonemizer::check_pack(&Pack::new(&files));
    found.into_iter().map(fault).collect()
}

#[test]
fn a_check_of_the_pack_lists_the_faults_of_both_lists() {
    let words = source("ta\t/x/\nke\t/te/\nka\t/z/\n");
    let volunteers = source("te\t/y/\n");
    let bad = |ipa: &str| format!("bad IPA `/{ipa}/`: unknown symbol at byte 0");
    let want = [
        named(WORDS, 2, &bad("x")),
        named(WORDS, 4, &bad("z")),
        named(VOLUNTEERS, 2, &bad("y")),
    ];
    assert_eq!(problems(&words, &volunteers), want);
    assert_eq!(refusal(lists(&words, &volunteers)).as_ref(), want.first());
}

#[test]
fn a_check_of_the_pack_lists_at_most_100_faults_of_its_lists() {
    let words = source(&"ta\t/x/\n".repeat(120));
    assert_eq!(problems(&words, &source("")).len(), 100);
}

#[test]
fn both_lists_are_read() -> Result<(), LoadError> {
    let engine = lists(&source("ta\t/ka/\n"), &source("ke\t/te/\n"))?;
    assert_eq!(said(&engine, "ta ke"), "ka te.");
    Ok(())
}

#[test]
fn a_volunteer_list_loads_alone() -> Result<(), LoadError> {
    let rows = source("ta\t/ka/\n");
    let engine = load(&manifest(&[VOLUNTEERS]), &[(VOLUNTEERS, rows.as_bytes())])?;
    assert_eq!(said(&engine, "ta"), "ka.");
    Ok(())
}

#[test]
fn words_come_first_whatever_the_order_of_the_entries() -> Result<(), LoadError> {
    let words = with_when("ta\t/ke/\t\tprev=ka\n");
    let volunteers = source("ta\t/te/\n");
    let files = [
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    let engine = load(&manifest(&[VOLUNTEERS, WORDS]), &files)?;
    assert_eq!(said(&engine, "ka ta"), "ka ke.");
    assert_eq!(said(&engine, "ta"), "te.");
    Ok(())
}

#[test]
fn a_condition_of_words_wins_over_a_later_condition_of_volunteers() -> Result<(), LoadError> {
    let words = with_when("ta\t/ke/\t\tprev=ka\n");
    let volunteers = with_when("ta\t/te/\t\tnext=ka\n");
    let engine = lists(&words, &volunteers)?;
    assert_eq!(said(&engine, "ka ta ka"), "ka ke ka.");
    assert_eq!(said(&engine, "ta ka"), "te ka.");
    Ok(())
}

#[test]
fn a_word_in_both_files_names_both() {
    let found = refusal(lists(
        &source("ta\t/ka/\n"),
        &source("ke\t/te/\nta\t/te/\n"),
    ));
    let message = "`ta` on line 3 of volunteers.tsv is already on line 2 of words.tsv";
    assert_eq!(found, Some(named(VOLUNTEERS, 3, message)));
}

#[test]
fn a_condition_in_both_files_names_both() {
    let rows = with_when("ta\t/ka/\t\tprev=ka\n");
    let found = refusal(lists(&rows, &rows));
    let message = "`ta` on line 2 of volunteers.tsv is already on line 2 of words.tsv \
        with the same condition";
    assert_eq!(found, Some(named(VOLUNTEERS, 2, message)));
}

#[test]
fn words_are_compared_as_in_one_list() {
    for (first, second) in [("qa", "ka"), ("ta", "tá"), ("Ta", "Ta"), ("k'a", "k’a")] {
        let words = source(&format!("{first}\t/ka/\n"));
        let volunteers = source(&format!("{second}\t/te/\n"));
        let found = refusal(lists(&words, &volunteers));
        assert_eq!(
            found.map(|f| (f.0, f.1)),
            Some((VOLUNTEERS.to_string(), 2)),
            "{second}"
        );
    }
    assert!(lists(&source("Ta\t/ka/\n"), &source("ta\t/te/\n")).is_ok());
}

#[test]
fn a_reading_hidden_by_the_other_file_names_both() {
    let found = refusal(lists(
        &source("ta\t/ka/\n"),
        &with_when("ta\t/te/\t\tprev=ka\n"),
    ));
    let message = "`ta` has a reading on line 2 of words.tsv that always holds, \
        so the one on line 2 of volunteers.tsv is never used";
    assert_eq!(found, Some(named(VOLUNTEERS, 2, message)));
}

#[test]
fn a_fault_inside_one_file_reads_as_before() {
    let twice = source("ta\t/ka/\nta\t/te/\n");
    let message = "`ta` is already on line 2";
    let found = refusal(lists(&source(""), &twice));
    assert_eq!(found, Some(named(VOLUNTEERS, 3, message)));
    assert_eq!(
        refusal(lists(&twice, &source(""))),
        Some(named(WORDS, 3, message))
    );
}

#[test]
fn a_bad_header_of_volunteers_names_it() {
    let found = refusal(lists(&source(""), "written\n"));
    assert_eq!(found.map(|f| (f.0, f.1)), Some((VOLUNTEERS.to_string(), 1)));
}

#[test]
fn a_bad_header_hides_no_faulty_row_and_faults_no_good_one() {
    let rows = "ta\t/ka/\t\tprev=ka\nta\t/te/\t\t\nke\t/x/\t\tprev=ka\n";
    let found = problems(&format!("written\tsay\tnotes\twhen\n{rows}"), &source(""));
    let places: Vec<_> = found.iter().map(|f| (f.0.as_str(), f.1)).collect();
    assert_eq!(places, [(WORDS, 1), (WORDS, 4)]);
}

#[test]
fn a_declared_volunteer_list_must_be_in_the_pack() {
    let found = refusal(load(&both(), &[(WORDS, source("").as_bytes())]));
    let message = "file is missing from the pack";
    assert_eq!(found, Some(named(VOLUNTEERS, 1, message)));
}

#[test]
fn a_list_declared_twice_is_refused_at_the_second_entry() {
    let twice = manifest(&[VOLUNTEERS, VOLUNTEERS]);
    let line = twice.lines().count() - 2;
    let found = refusal(load(&twice, &[(VOLUNTEERS, source("").as_bytes())]));
    let message = "`volunteers.tsv` is listed twice";
    assert_eq!(found, Some(named("language.toml", line, message)));
}

#[test]
fn a_compiled_list_refuses_a_volunteer_list_beside_it() -> Result<(), Box<dyn Error>> {
    let bytes = compile(&source(""))?;
    let rows = source("");
    let files = [
        (VOLUNTEERS, rows.as_bytes()),
        ("words.bin", bytes.as_slice()),
    ];
    let message = "the pack holds both volunteers.tsv and words.bin";
    let found = refusal(load(&both(), &files));
    assert_eq!(found, Some(named("words.bin", 1, message)));
    Ok(())
}

#[test]
fn a_compiled_pack_reads_like_its_two_lists() -> Result<(), Box<dyn Error>> {
    let words = with_when("ta\t/ke/\t\tprev=ka\n");
    let volunteers = source("ta\t/te/\nKe\t/ak/\n");
    let files = [
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    let bytes = compiled_pack(&both(), &files).map_err(|all| format!("{all:?}"))?;
    let compiled = load(&both(), &[("words.bin", &bytes)])?;
    let parsed = load(&both(), &files)?;
    for text in ["ka ta", "ta", "Ke ke"] {
        assert_eq!(said(&compiled, text), said(&parsed, text), "{text}");
    }
    assert_eq!(compiled_pack(&both(), &files), Ok(bytes));
    Ok(())
}

#[test]
fn a_compiled_pack_reads_the_same_with_the_entries_reversed() -> Result<(), Box<dyn Error>> {
    let words = with_when("ta\t/ke/\t\tprev=ka\n");
    let volunteers = source("ta\t/te/\n");
    let files = [
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    let reversed = manifest(&[VOLUNTEERS, WORDS]);
    let bytes = compiled_pack(&reversed, &files).map_err(|all| format!("{all:?}"))?;
    let compiled = load(&reversed, &[("words.bin", &bytes)])?;
    let parsed = load(&reversed, &files)?;
    for text in ["ka ta", "ta"] {
        assert_eq!(said(&compiled, text), said(&parsed, text), "{text}");
    }
    assert_eq!(compiled_pack(&both(), &files), Ok(bytes));
    Ok(())
}

#[test]
fn a_volunteer_list_alone_loads_compiled() -> Result<(), Box<dyn Error>> {
    let rows = source("ta\t/ka/\n");
    let only = manifest(&[VOLUNTEERS]);
    let bytes = compiled_pack(&only, &[(VOLUNTEERS, rows.as_bytes())]);
    let bytes = bytes.map_err(|all| format!("{all:?}"))?;
    let engine = load(&only, &[("words.bin", &bytes)])?;
    assert_eq!(said(&engine, "ta"), "ka.");
    Ok(())
}

#[test]
fn a_pack_with_one_list_compiles_like_its_source() -> Result<(), Box<dyn Error>> {
    let rows = source("AK\t/ak/\nta\t/te/\n");
    let bytes = compiled_pack(&manifest(&[WORDS]), &[(WORDS, rows.as_bytes())]);
    assert_eq!(bytes, Ok(compile(&rows)?));
    let rows = "ta\t/te/\n";
    assert_eq!(said(&compiled(rows)?, "ta"), said(&parsed(rows)?, "ta"));
    Ok(())
}

#[test]
fn a_pack_without_a_declared_list_loads_but_does_not_compile() {
    assert!(load(MANIFEST, &[]).is_ok());
    let message = "words.bin needs a [[data]] entry for words.tsv or volunteers.tsv";
    let want = named("words.bin", 1, message);
    assert_eq!(compiled_pack(MANIFEST, &[]), Err(vec![want]));
}

#[test]
fn compiling_reports_every_line_of_both_files() {
    let words = source("ta\t/x/\nke\t/ka/\n");
    let volunteers = source("ke\t/te/\nt a\t/ka/\n");
    let files = [
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    let errors = compiled_pack(&both(), &files).err().unwrap_or_default();
    let places: Vec<_> = errors.iter().map(|f| (f.0.as_str(), f.1)).collect();
    assert_eq!(places, [(WORDS, 2), (VOLUNTEERS, 2), (VOLUNTEERS, 3)]);
}

#[test]
fn compiling_reports_a_missing_list_and_the_faults_of_the_other() {
    let volunteers = source("ta\t/x/\n");
    let errors = compiled_pack(&both(), &[(VOLUNTEERS, volunteers.as_bytes())]);
    let errors = errors.err().unwrap_or_default();
    let places: Vec<_> = errors.iter().map(|f| (f.0.as_str(), f.1)).collect();
    assert_eq!(places, [(WORDS, 1), (VOLUNTEERS, 2)]);
}

#[test]
fn compiling_refuses_a_data_file_the_engine_does_not_read() {
    let errors = compiled_pack(&manifest(&["word.tsv"]), &[]).err();
    let files = errors.map(|all| all.into_iter().map(|f| f.0).collect::<Vec<_>>());
    assert_eq!(files, Some(vec!["language.toml".to_string()]));
}

/// A new folder that holds `files` only.
fn folder(name: &str, files: &[(&str, &str)]) -> io::Result<PathBuf> {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    match fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => fs::create_dir_all(&folder)?,
    }
    for (file, text) in files {
        fs::write(folder.join(file), text)?;
    }
    Ok(folder)
}

fn compiled_folder(folder: &Path) -> Result<Vec<u8>, Vec<Fault>> {
    let compiled = Phonemizer::compile_folder(folder);
    compiled.map_err(|errors| errors.into_iter().map(fault).collect())
}

/// The file and line of each fault of `folder`.
fn places(folder: &Path) -> Vec<(String, usize)> {
    let errors = compiled_folder(folder).err().unwrap_or_default();
    errors
        .into_iter()
        .map(|(file, line, _)| (file, line))
        .collect()
}

fn inside(folder: &Path, file: &str) -> String {
    format!("{}/{file}", folder.display())
}

/// Compiles a new folder that holds `manifest` and both lists.
fn compiled_folder_of_both(
    manifest: &str,
    words: &str,
    volunteers: &str,
) -> io::Result<Result<Vec<u8>, Vec<Fault>>> {
    let files = [
        ("language.toml", manifest),
        (WORDS, words),
        (VOLUNTEERS, volunteers),
    ];
    Ok(compiled_folder(&folder("both", &files)?))
}

#[test]
fn both_lists_of_a_folder_are_compiled() -> Result<(), Box<dyn Error>> {
    let (manifest, words) = (both(), source("ta\t/ka/\n"));
    let volunteers = source("ke\t/te/\n");
    let lists = [
        (WORDS, words.as_bytes()),
        (VOLUNTEERS, volunteers.as_bytes()),
    ];
    let found = compiled_folder_of_both(&manifest, &words, &volunteers)?;
    assert_eq!(found, compiled_pack(&manifest, &lists));
    assert!(found.is_ok(), "{found:?}");
    Ok(())
}

#[test]
fn a_folder_may_lack_an_undeclared_word_list() -> Result<(), Box<dyn Error>> {
    let (manifest, words) = (manifest(&[WORDS]), source("ta\t/ka/\n"));
    let files = [
        ("language.toml", manifest.as_str()),
        (WORDS, words.as_str()),
    ];
    let found = compiled_folder(&folder("one-list", &files)?);
    assert_eq!(found, Ok(compile(&words)?));
    Ok(())
}

#[test]
fn a_folder_without_a_manifest_is_refused() -> Result<(), Box<dyn Error>> {
    let folder = folder("no-manifest", &[(WORDS, &source("ta\t/ka/\n"))])?;
    let file = inside(&folder, "language.toml");
    let want = named(&file, 1, "file is missing from the pack");
    assert_eq!(compiled_folder(&folder), Err(vec![want]));
    Ok(())
}

#[test]
fn a_fault_names_the_folder_and_the_file() -> Result<(), Box<dyn Error>> {
    let (manifest, words) = (both(), source("ta\t/ka/\n"));
    let files = [
        ("language.toml", manifest.as_str()),
        (WORDS, words.as_str()),
        (VOLUNTEERS, "written\tsay\tnote\nke\n"),
    ];
    let folder = folder("fault", &files)?;
    assert_eq!(places(&folder), [(inside(&folder, VOLUNTEERS), 2)]);
    Ok(())
}

#[test]
fn a_list_that_cannot_be_read_is_refused() -> Result<(), Box<dyn Error>> {
    let folder = folder("unreadable", &[("language.toml", &both())])?;
    fs::create_dir(folder.join(WORDS))?;
    assert_eq!(places(&folder), [(inside(&folder, WORDS), 1)]);
    Ok(())
}

/// Names the folder for [`build_script`] in a child process.
const BUILT: &str = "EDENG_TEST_BUILT_FOLDER";

/// The test that `run_build` starts in a child process. It does nothing when
/// `EDENG_TEST_BUILT_FOLDER` is unset.
#[test]
fn build_script() -> Result<(), String> {
    env::var_os(BUILT).map_or(Ok(()), |folder| {
        Phonemizer::build_folder(Path::new(&folder))
    })
}

/// Runs `build_script` on `folder` in a child process. Sets `OUT_DIR` to `out`
/// when given, and unsets it otherwise.
fn run_build(folder: &Path, out: Option<&Path>) -> io::Result<(bool, String, String)> {
    let mut command = Command::new(env::current_exe()?);
    command.args(["build_script", "--exact", "--nocapture"]);
    command.env(BUILT, folder).env_remove("OUT_DIR");
    command.envs(out.map(|out| ("OUT_DIR", out)));
    let output = command.output()?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let (said, complained) = (text(&output.stdout), text(&output.stderr));
    Ok((output.status.success(), said, complained))
}

/// A folder with one list of `rows`, and an empty folder for the output.
fn built(name: &str, rows: &str) -> io::Result<(PathBuf, PathBuf)> {
    let manifest = manifest(&[WORDS]);
    let files = [("language.toml", manifest.as_str()), (WORDS, rows)];
    let pack = folder(name, &files)?;
    Ok((pack, folder(&format!("{name}-out"), &[])?))
}

#[test]
fn a_build_writes_the_compiled_list_and_names_the_folder_to_watch() -> Result<(), Box<dyn Error>> {
    let (pack, out) = built("build", &source("ta\t/ka/\n"))?;
    let (passed, said, complained) = run_build(&pack, Some(&out))?;
    assert!(passed, "{said}{complained}");
    let watched = format!("cargo::rerun-if-changed={}", pack.display());
    assert!(said.contains(&watched), "{said}");
    let written = fs::read(out.join("words.bin"))?;
    assert_eq!(Ok(written), compiled_folder(&pack));
    Ok(())
}

#[test]
fn a_build_prints_each_fault_on_its_own_line() -> Result<(), Box<dyn Error>> {
    let (pack, out) = built("build-faults", &source("ta\t/x/\nke\t/x/\n"))?;
    let (passed, said, complained) = run_build(&pack, Some(&out))?;
    assert!(!passed, "{said}");
    let faults = compiled_folder(&pack).err().unwrap_or_default();
    assert_eq!(faults.len(), 2);
    for (file, line, message) in faults {
        let want = format!("{file}:{line}: {message}");
        assert!(complained.lines().any(|l| l == want), "{complained}");
    }
    let count = format!("`{}` has 2 faults", pack.display());
    assert!(format!("{said}{complained}").contains(&count), "{said}");
    assert!(!out.join("words.bin").exists());
    Ok(())
}

#[test]
fn a_build_needs_an_output_folder() -> Result<(), Box<dyn Error>> {
    let (pack, _) = built("build-no-out", &source("ta\t/ka/\n"))?;
    let (passed, said, complained) = run_build(&pack, None)?;
    assert!(!passed);
    let output = format!("{said}{complained}");
    assert!(output.contains("`OUT_DIR` is not set"), "{output}");
    Ok(())
}

#[test]
fn a_build_names_the_file_it_cannot_write() -> Result<(), Box<dyn Error>> {
    let (pack, out) = built("build-unwritable", &source("ta\t/ka/\n"))?;
    fs::create_dir(out.join("words.bin"))?;
    let (passed, said, complained) = run_build(&pack, Some(&out))?;
    assert!(!passed);
    let output = format!("{said}{complained}");
    let file = out.join("words.bin").display().to_string();
    assert!(output.contains(&file), "{output}");
    Ok(())
}
