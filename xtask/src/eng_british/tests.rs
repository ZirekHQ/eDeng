use super::*;

type Outcome = Result<(), Box<dyn Error>>;

const HEAD: &str = "licence = \"x\"\nsource = \"x\"\nreduced = []\n[classes]\n";

fn engine() -> Result<Phonemizer, Box<dyn Error>> {
    Ok(Phonemizer::from_toml_named(MANIFEST, &read(MANIFEST)?)?)
}

fn list(rows: &str) -> [String; 1] {
    [format!("written\tsay\tnote\twhen\n{rows}")]
}

/// Whether the rule at `number` converts a sound of the American row.
fn fires(converter: &Converter<'_>, number: usize, word: &str, say: &str) -> bool {
    let Some(word) = Word::new(&converter.aligner, word, say) else {
        return false;
    };
    let rule = converter.rules.get(number);
    let mut places = 0..word.heard.len();
    places.any(|at| {
        let first = converter.rule(&word, at);
        first.zip(rule).is_some_and(|(a, b)| std::ptr::eq(a, b))
    })
}

#[test]
fn each_rule_converts_its_example_words() -> Outcome {
    let lists = eng_align::lists()?;
    let converter = Converter::new(RULES, &lists)?;
    let mut wrong = Vec::new();
    for (number, rule) in converter.rules.iter().enumerate() {
        for [word, want] in &rule.examples {
            let mut rows = eng_align::rows(&lists).filter(|(written, _)| written == word);
            let made = rows.any(|(word, say)| {
                fires(&converter, number, word, say)
                    && converter.convert(word, say).as_ref() == Some(want)
            });
            if !made {
                let say = converter.listed.get(word.as_str()).copied();
                let got = say.and_then(|say| converter.convert(word, &format!("/{say}/")));
                wrong.push(format!("rule {number}: {word}: want {want}, got {got:?}"));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
    Ok(())
}

#[test]
fn the_committed_list_is_what_the_american_list_makes() -> Outcome {
    let (made, committed) = (current_list()?, read(LIST)?);
    let mut rows = made.lines().zip(committed.lines());
    assert_eq!(rows.find(|(made, committed)| made != committed), None);
    assert_eq!(made.len(), committed.len(), "run cargo xtask eng-gb-words");
    Ok(())
}

#[test]
fn a_row_that_is_not_aligned_converts_without_its_letters() -> Outcome {
    let made = converted(&engine()?, &list("bbc\t/bˌibˌisˈi/\nxqo\t/ˈoʊ/\n"), "")?;
    let want = "written\tsay\tnote\twhen\nbbc\t/bˌiːbˌiːsˈiː/\nxqo\t/ˈəʊ/\n";
    assert_eq!(made, want);
    Ok(())
}

#[test]
fn a_reading_with_a_condition_keeps_it_and_comes_first() -> Outcome {
    let rows = "use\t/jˈus/\nuse\t/jˈuz/\t\ttype=verb\n";
    let made = converted(&engine()?, &list(rows), "")?;
    let want = "written\tsay\tnote\twhen\nuse\t/jˈuːz/\t\ttype=verb\nuse\t/jˈuːs/\n";
    assert_eq!(made, want);
    Ok(())
}

#[test]
fn a_noted_row_replaces_the_converted_one_with_its_condition() -> Outcome {
    let rows = "use\t/jˈuz/\t\ttype=verb\nuse\t/jˈus/\n";
    let current = "written\tsay\tnote\twhen\nuse\t/jˈuː/\tby hand\nold\t/ˈəʊld/\n";
    let made = converted(&engine()?, &list(rows), current)?;
    let want = "written\tsay\tnote\twhen\nuse\t/jˈuːz/\t\ttype=verb\nuse\t/jˈuː/\tby hand\n";
    assert_eq!(made, want);
    Ok(())
}

#[test]
fn a_noted_row_also_holds_for_a_british_spelling_without_its_own() -> Outcome {
    let rows = "color\t/kˈʌlɚ/\nfavor\t/fˈeɪvɚ/\n";
    let notes = "colour\t/kˈɒlə/\tby hand\nfavor\t/fˈiːvə/\tby hand\n";
    let made = converted(&engine()?, &list(rows), &format!("{HEADER}\n{notes}"))?;
    let color = "color\t/kˈʌləɹ/\ncolour\t/kˈɒlə/\tby hand\n";
    let favor = "favor\t/fˈiːvə/\tby hand\nfavour\t/fˈiːvə/\n";
    assert_eq!(made, format!("{HEADER}\n{color}{favor}"));
    Ok(())
}

#[test]
fn a_list_with_another_header_is_not_overwritten() -> Outcome {
    let made = converted(&engine()?, &list("a\t/ə/\n"), "written\tsay\n");
    let error = made.err().unwrap_or_default();
    assert!(error.starts_with(&format!("{LIST}:1: ")), "{error}");
    Ok(())
}

#[test]
fn a_row_that_the_british_pack_refuses_is_an_error() -> Outcome {
    let current = "written\tsay\tnote\twhen\ngo\t/ɡˈoʊ/\tAmerican\n";
    let made = converted(&engine()?, &list("a\t/ə/\n"), current);
    let error = made.err().unwrap_or_default();
    assert!(error.starts_with("`go`: "), "{error}");
    Ok(())
}

#[test]
fn a_say_that_is_not_american_phonemes_is_an_error() -> Outcome {
    let made = converted(&engine()?, &list("cat\t/kyt/\n"), "");
    let error = made.err().unwrap_or_default();
    assert!(error.starts_with("`cat`: "), "{error}");
    Ok(())
}

#[test]
fn a_rule_error_names_the_file_and_the_line() {
    let rule = "[[rule]]\nsound = [\"a\"]\nafter = [\"@X\"]\nsay = \"a\"\nexamples = []\n";
    let error = File::read(&format!("{HEAD}{rule}")).err();
    let want = format!("{RULES_PATH}:5: no class `X`");
    assert_eq!(error, Some(want));
    let error = File::read(&format!("{HEAD}[[rule]]\nsounds = 1\n")).err();
    assert!(error.is_some_and(|e| e.contains(RULES_PATH) && e.contains("line 6")));
}

#[test]
fn a_rule_without_an_example_is_an_error() {
    let rule = "[[rule]]\nsound = [\"a\"]\nsay = \"a\"\nexamples = []\n";
    let error = File::read(&format!("{HEAD}{rule}")).err();
    let want = format!("{RULES_PATH}:5: the rule has no example");
    assert_eq!(error, Some(want));
}

#[test]
fn a_rule_file_without_a_licence_or_source_is_an_error() {
    let rule = "[[rule]]\nsound = [\"a\"]\nsay = \"a\"\nexamples = [[\"a\", \"a\"]]\n";
    let text = format!("{HEAD}{rule}");
    assert!(File::read(&text).is_ok());
    for (line, key) in [(1, "licence"), (2, "source")] {
        let entry = format!("{key} = \"x\"\n");
        let blank = text.replace(&entry, &format!("{key} = \" \"\n"));
        let want = format!("{RULES_PATH}:{line}: `{key}` is empty");
        assert_eq!(File::read(&blank).err(), Some(want));
        let error = File::read(&text.replace(&entry, "")).err();
        assert!(error.is_some_and(|e| e.contains(RULES_PATH) && e.contains(key)));
    }
}

#[test]
fn an_unknown_key_of_a_rule_file_is_an_error() {
    let error = File::read(&format!("license = \"x\"\n{HEAD}rule = []\n")).err();
    assert!(error.is_some_and(|e| e.contains("line 1") && e.contains("`license`")));
}

#[test]
fn an_argument_is_a_usage_error() {
    assert!(run(&["words".to_string()]).is_err());
}
