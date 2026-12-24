use super::*;
use crate::eng_align;
use crate::eng_british::{Place, Row};

type Outcome = Result<(), String>;

const HEAD: &str = "licence = \"x\"\nsource = \"x\"\n";

fn spellings() -> Result<Spellings, String> {
    Spellings::new()
}

fn british(word: &str) -> Result<Vec<String>, String> {
    let made = spellings()?.british(word).into_iter();
    Ok(made.map(|(spelling, _)| spelling).collect())
}

fn listed(lists: &[String]) -> Vec<&str> {
    eng_align::rows(lists).map(|(word, _)| word).collect()
}

fn rows(lines: &[&str]) -> Rows {
    let row = |line: &&str| {
        let (word, _, _, when) = cells(line);
        let (text, place) = ((*line).to_string(), Place { path: "", line: 0 });
        (key(word, when), Row { text, place })
    };
    lines.iter().map(row).collect()
}

fn added(lines: &[&str]) -> Result<Vec<String>, String> {
    let rows = spellings()?.add(rows(lines))?;
    Ok(rows.into_values().map(|row| row.text).collect())
}

#[test]
fn each_spelling_makes_its_examples_from_listed_words() -> Outcome {
    let lists = eng_align::lists().map_err(|e| e.to_string())?;
    let words = listed(&lists);
    for spelling in &spellings()?.0 {
        for [british, american] in &spelling.examples {
            assert!(words.contains(&american.as_str()), "{american}");
            let made = spelling.respelled(american);
            assert!(made.contains(british), "{american}: {made:?}");
        }
    }
    Ok(())
}

#[test]
fn each_entry_fits_a_listed_word() -> Outcome {
    let lists = eng_align::lists().map_err(|e| e.to_string())?;
    let words = listed(&lists);
    for spelling in &spellings()?.0 {
        let sites: Vec<_> = words.iter().flat_map(|w| spelling.sites(w)).collect();
        let idle = |entries: &[String], used: fn(&Site<'_>) -> String| {
            let used: BTreeSet<String> = sites.iter().map(used).collect();
            let idle = entries.iter().filter(|entry| !used.contains(*entry));
            idle.cloned().collect::<Vec<_>>()
        };
        let letters: Vec<String> = spelling.letters.values().cloned().collect();
        assert_eq!(idle(&letters, |s| s.british.to_string()), [""; 0]);
        assert_eq!(idle(&spelling.stems, |s| s.stem.to_string()), [""; 0]);
        assert_eq!(idle(&spelling.rest, |s| s.ending().to_string()), [""; 0]);
        let mut open = spelling.except.iter();
        let begins = |e: &String| words.iter().any(|w| format!("{w}{END}").starts_with(e));
        assert_eq!(open.find(|except| !begins(except)), None);
    }
    Ok(())
}

#[test]
fn spellings_apply_together() -> Outcome {
    assert_eq!(british("colorize")?, ["colourize", "colorise", "colourise"]);
    Ok(())
}

#[test]
fn a_possessive_is_spelled_as_its_word() -> Outcome {
    assert_eq!(british("center's")?, ["centre's"]);
    Ok(())
}

#[test]
fn a_word_that_british_writes_the_same_way_keeps_its_spelling() -> Outcome {
    for word in [
        "prize",
        "seize",
        "size",
        "capsize",
        "pfizer",
        "colorado",
        "honorary",
        "humorous",
        "laboratory",
        "vigorous",
        "enter",
        "diameter",
        "controlled",
        "satire",
        "analyzes",
        "humorist",
        "metering",
    ] {
        assert_eq!(british(word)?, [""; 0], "{word}");
    }
    Ok(())
}

#[test]
fn a_british_spelling_gets_every_row_of_the_american_word() -> Outcome {
    let made = added(&["color\t/a/\t\ttype=verb", "color\t/b/"])?;
    let want = [
        "color\t/a/\t\ttype=verb",
        "color\t/b/",
        "colour\t/a/\t\ttype=verb",
        "colour\t/b/",
    ];
    assert_eq!(made, want);
    Ok(())
}

#[test]
fn a_listed_british_spelling_loses_its_own_rows() -> Outcome {
    let made = added(&["miter\t/a/", "mitre\t/b/\t\ttype=noun", "mitre\t/c/"])?;
    assert_eq!(made, ["miter\t/a/", "mitre\t/a/"]);
    Ok(())
}

#[test]
fn a_british_spelling_does_not_take_the_note() -> Outcome {
    let made = added(&["miter\t/a/\tby hand", "color\t/b/\tby hand\ttype=verb"])?;
    let british: Vec<_> = made.iter().filter(|row| !row.contains("by hand")).collect();
    assert_eq!(british, ["colour\t/b/\t\ttype=verb", "mitre\t/a/"]);
    Ok(())
}

#[test]
fn a_british_spelling_of_two_words_with_two_readings_is_an_error() {
    let text = "[[spelling]]\nletters = { k = \"c\", q = \"c\" }\nexamples = [[\"c\", \"k\"]]\n";
    let made =
        Spellings::read(&format!("{HEAD}{text}")).and_then(|s| s.add(rows(&["k\t/a/", "q\t/b/"])));
    let want = format!("{SPELLINGS_PATH}:3: `c` gets two readings");
    assert_eq!(made.err(), Some(want));
}

#[test]
fn a_spelling_without_an_example_is_an_error() {
    let text = "\n[[spelling]]\nletters = { or = \"our\" }\nexamples = []\n";
    let want = format!("{SPELLINGS_PATH}:4: the spelling has no example");
    let made = Spellings::read(&format!("{HEAD}{text}"));
    assert_eq!(made.err(), Some(want));
}

#[test]
fn a_spelling_file_without_a_licence_or_source_is_an_error() {
    let text = format!("{HEAD}spelling = []\n");
    assert!(Spellings::read(&text).is_ok());
    for (line, key) in [(1, "licence"), (2, "source")] {
        let entry = format!("{key} = \"x\"\n");
        let blank = text.replace(&entry, &format!("{key} = \"\"\n"));
        let want = format!("{SPELLINGS_PATH}:{line}: `{key}` is empty");
        assert_eq!(Spellings::read(&blank).err(), Some(want));
        let error = Spellings::read(&text.replace(&entry, "")).err();
        assert!(error.is_some_and(|e| e.contains(SPELLINGS_PATH) && e.contains(key)));
    }
}

#[test]
fn an_unknown_key_names_the_file_and_the_line() {
    let error = Spellings::read("[[spelling]]\nletter = 1\n").err();
    assert!(error.is_some_and(|e| e.contains(SPELLINGS_PATH) && e.contains("line 2")));
}
