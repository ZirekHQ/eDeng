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
    let committed = read(LIST)?;
    let made = remade(&committed)?;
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
fn noted_rows_with_a_condition_keep_their_order_and_come_first() -> Outcome {
    let rows = "read\t/ɹˈɛd/\t\tnext=a\nread\t/ɹˈid/\n";
    let has = "read\t/ɹˈɛd/\tby hand\tprev=has\n";
    let it = "read\t/ɹˈiːd/\tby hand\tnext=it\n";
    let rest = "read\t/ɹˈɛd/\t\tnext=a\nread\t/ɹˈiːd/\n";
    for noted in [format!("{has}{it}"), format!("{it}{has}")] {
        let want = format!("{HEADER}\n{noted}{rest}");
        for current in [format!("{HEADER}\n{rest}{noted}"), want.clone()] {
            assert_eq!(converted(&engine()?, &list(rows), &current)?, want);
        }
    }
    Ok(())
}

#[test]
fn a_british_spelling_keeps_the_order_of_its_noted_rows() -> Outcome {
    let has = "favor\t/fˈiːvə/\tby hand\tprev=has\n";
    let it = "favor\t/fˈeɪvə/\tby hand\tnext=it\n";
    let own = "favour\t/fˈɒvə/\tby hand\tprev=my\n";
    let current = format!("{HEADER}\n{has}{it}{own}");
    let made = converted(&engine()?, &list("favor\t/fˈeɪvɚ/\n"), &current)?;
    let of_favor = format!("{has}{it}favor\t/fˈeɪvəɹ/\n");
    let made_of_it = "favour\t/fˈiːvə/\t\tprev=has\nfavour\t/fˈeɪvə/\t\tnext=it\n";
    let want = format!("{HEADER}\n{of_favor}{own}{made_of_it}favour\t/fˈeɪvəɹ/\n");
    assert_eq!(made, want);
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
    assert!(error.starts_with(&format!("{LIST}:2: `go`: ")), "{error}");
    Ok(())
}

#[test]
fn a_refused_british_spelling_names_the_row_it_comes_from() -> Outcome {
    let current = format!("{HEADER}\nold\t/ˈəʊld/\nanalyze\t/kˈoʊ/\tAmerican\n");
    let made = converted(&engine()?, &list("a\t/ə/\n"), &current);
    let error = made.err().unwrap_or_default();
    let want = format!("{LIST}:3: `analyse`: ");
    assert!(error.starts_with(&want), "{error}");
    Ok(())
}

#[test]
fn a_british_spelling_keeps_the_place_of_its_row() -> Outcome {
    let current = format!("{HEADER}\nfavor\t/oʊ/\tAmerican\nfavor\t/ə/\tby hand\ttype=verb\n");
    let rows = Spellings::new()?.add(noted(&current)?)?;
    let places = rows.values().map(|row| (row.text.as_str(), row.place.line));
    let want = [
        ("favor\t/ə/\tby hand\ttype=verb", 3),
        ("favor\t/oʊ/\tAmerican", 2),
        ("favour\t/ə/\t\ttype=verb", 3),
        ("favour\t/oʊ/", 2),
    ];
    assert_eq!(places.collect::<Vec<_>>(), want);
    Ok(())
}

#[test]
fn a_second_noted_row_with_the_same_condition_is_an_error() -> Outcome {
    let first = "use\t/jˈuː/\tby hand\n";
    let other = "use\t/jˈuːz/\tby hand\ttype=verb\n";
    assert_eq!(noted(&format!("{HEADER}\n{first}{other}"))?.len(), 2);
    let error = noted(&format!("{HEADER}\n{first}{other}use\t/jˈuːs/\tagain\n")).err();
    let want = format!("{LIST}:4: `use` has a noted row with the same condition on line 2");
    assert_eq!(error, Some(want));
    Ok(())
}

#[test]
fn a_condition_is_the_same_in_another_order_case_or_spacing() {
    let first = "use\t/jˈuː/\tby hand\ttype=verb,next=a\n";
    let want = format!("{LIST}:3: `use` has a noted row with the same condition on line 2");
    for when in [
        "next=a,type=verb",
        "type=verb,next=A",
        " type = verb, next=a",
    ] {
        let error = noted(&format!("{HEADER}\n{first}use\t/jˈuːs/\tagain\t{when}\n")).err();
        assert_eq!(error.as_ref(), Some(&want), "{when}");
    }
}

#[test]
fn a_say_that_is_not_american_phonemes_is_an_error() -> Outcome {
    let first = eng_align::LISTS[0];
    let made = converted(&engine()?, &list("a\t/ə/\ncat\t/kyt/\n"), "");
    let error = made.err().unwrap_or_default();
    assert!(error.starts_with(&format!("{first}:3: `cat`: ")), "{error}");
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
fn a_class_in_the_sounds_of_a_rule_is_an_error() {
    let rule =
        "X = [\"a\"]\n[[rule]]\nsound = [\"@X\"]\nsay = \"a\"\nexamples = [[\"a\", \"a\"]]\n";
    let error = File::read(&format!("{HEAD}{rule}")).err();
    let want = format!("{RULES_PATH}:6: `sound` takes no class, but has `@X`");
    assert_eq!(error, Some(want));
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
