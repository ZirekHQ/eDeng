//! The pack's sound set, examples and golden words.

use std::error::Error;

use edeng::{Input, Note, Phonemizer, Sentence, Span};
use edeng_testkit::run_examples;

const GOLDEN: &str = include_str!("golden_words.tsv");

const VOWELS: [&str; 21] = [
    "iː", "ɪ", "ɛ", "æ", "ɑː", "ɒ", "ɔː", "ʊ", "uː", "ʌ", "ɜː", "ə", "i", "eɪ", "aɪ", "ɔɪ", "əʊ",
    "aʊ", "ɪə", "eə", "ʊə",
];

fn read(word: &str) -> Result<String, Box<dyn Error>> {
    Ok(read_with(&edeng_eng_gb::phonemizer()?, word))
}

fn read_with(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let said: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    said.join(" ").trim_end_matches('.').to_owned()
}

#[test]
fn the_pack_declares_british_english_and_version_1() -> Result<(), Box<dyn Error>> {
    let manifest = edeng_eng_gb::MANIFEST;
    assert!(manifest
        .lines()
        .any(|line| line == r#"language = "eng-GB""#));
    assert_eq!(edeng_eng_gb::phonemizer()?.inventory().version, 1);
    Ok(())
}

#[test]
fn the_vowels_are_the_traditional_british_set() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let vowels: Vec<_> = engine
        .inventory()
        .vowels
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(vowels, VOWELS);
    Ok(())
}

#[test]
fn the_consonants_are_the_american_ones() -> Result<(), Box<dyn Error>> {
    let british = edeng_eng_gb::phonemizer()?;
    let american = edeng_eng::phonemizer()?;
    assert_eq!(
        british.inventory().consonants,
        american.inventory().consonants
    );
    Ok(())
}

#[test]
fn happy_and_cure_keep_their_own_vowels() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("happy")?, "hˈæpi");
    assert_eq!(read("sea")?, "sˈiː");
    assert_eq!(read("cure")?, "kjˈʊə");
    assert_eq!(read("force")?, "fˈɔːs");
    Ok(())
}

#[test]
fn an_r_that_no_vowel_follows_is_dropped() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("farm")?, "fˈɑːm");
    assert_eq!(read("her")?, "hˈɜː");
    assert_eq!(read("care")?, "kˈeə");
    assert_eq!(read("carry")?, "kˈæɹi");
    Ok(())
}

#[test]
fn every_example_of_the_pack_passes() -> Result<(), Box<dyn Error>> {
    let report = run_examples(&edeng_eng_gb::pack())?;
    assert!(report.checked > 0);
    assert_eq!(report.failures, []);
    Ok(())
}

#[test]
fn every_golden_word_matches_with_and_without_the_list() -> Result<(), Box<dyn Error>> {
    let rows: Vec<_> = GOLDEN
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .collect();
    assert!(!rows.is_empty() && rows.len() == GOLDEN.lines().count() - 1);
    let letters = Phonemizer::from_toml_named("language.toml", edeng_eng_gb::MANIFEST)?;
    for (word, want) in rows {
        assert_eq!(read(word)?, want, "{word}");
        assert_eq!(
            read_with(&letters, word),
            want,
            "{word} by the letter rules"
        );
    }
    Ok(())
}

#[test]
fn an_r_links_to_a_vowel_of_the_next_word_only() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("far away")?, "fˈɑːɹ əwˈeɪ");
    assert_eq!(read("far gone")?, "fˈɑː ɡˈɒn");
    assert_eq!(read("far, away")?, "fˈɑː,əwˈeɪ");
    assert_eq!(read("far")?, "fˈɑː");
    Ok(())
}

#[test]
fn an_r_links_no_words_over_a_pause() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("four eggs")?, "fˈɔːɹ ˈɛɡz");
    assert_eq!(read("four; eggs")?, "fˈɔː,ˈɛɡz");
    assert_eq!(read("four. Eggs")?, "fˈɔː. ˈɛɡz");
    Ok(())
}

#[test]
fn an_unwritten_r_is_said_between_a_non_high_vowel_and_a_vowel() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("law and order")?, "lˈɔːɹ ənd ˈɔːdə");
    assert_eq!(read("China and India")?, "tʃˈaɪnəɹ ənd ˈɪndiə");
    assert_eq!(read("spa is")?, "spˈɑːɹ ˈɪz");
    assert_eq!(read("schwa is")?, "ʃwˈɑːɹ ˈɪz");
    assert_eq!(read("Ottawa is")?, "ˈɒtəwəɹ ˈɪz");
    Ok(())
}

#[test]
fn an_unwritten_r_needs_a_vowel_in_the_same_phrase() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("law books")?, "lˈɔː bˈʊks");
    assert_eq!(read("law, and order")?, "lˈɔː,ənd ˈɔːdə");
    assert_eq!(read("law. And order")?, "lˈɔː. ənd ˈɔːdə");
    assert_eq!(read("law - and order")?, "lˈɔː ənd ˈɔːdə");
    assert_eq!(read("law")?, "lˈɔː");
    Ok(())
}

#[test]
fn a_high_vowel_takes_no_unwritten_r() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("sea air")?, "sˈiː ˈeə");
    assert_eq!(read("go on")?, "ɡˈəʊ ˈɒn");
    assert_eq!(read("two eggs")?, "tˈuː ˈɛɡz");
    Ok(())
}

#[test]
fn an_article_takes_no_unwritten_r() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("the apple")?, "ði ˈæpəl");
    assert_eq!(read("saw the apple")?, "sˈɔː ði ˈæpəl");
    assert_eq!(read("state-of-the art")?, "stˈeɪtˈɒvðə ˈɑːt");
    assert_eq!(read("a apple")?, "ə ˈæpəl");
    assert_eq!(read("saw a apple")?, "sˈɔːɹ ə ˈæpəl");
    Ok(())
}

#[test]
fn the_article_ends_in_i_before_a_vowel_sound() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("the hour")?, "ði ˈaʊə");
    assert_eq!(read("The end of the evening")?, "ði ˈɛnd ˈɒv ði ˈiːvnɪŋ");
    assert_eq!(read("the 8 eggs")?, "ði ˈeɪt ˈɛɡz");
    Ok(())
}

#[test]
fn the_article_keeps_its_schwa_before_a_consonant_sound() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("the pear")?, "ðə pˈeə");
    assert_eq!(read("the unit")?, "ðə jˈuːnɪt");
    assert_eq!(read("the one")?, "ðə wˈʌn");
    Ok(())
}

#[test]
fn the_article_keeps_its_schwa_before_a_pause_or_an_unread_mark() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("the")?, "ðə");
    assert_eq!(read("the, apple")?, "ðə,ˈæpəl");
    assert_eq!(read("the. Apple")?, "ðə. ˈæpəl");
    assert_eq!(read("the - apple")?, "ðə ˈæpəl");
    assert_eq!(read("the * apple")?, "ðə ˈæpəl");
    Ok(())
}

#[test]
fn a_name_that_ends_like_the_article_keeps_its_schwa() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("Editha is")?, "ˈɛdɪðə ˈɪz");
    assert_eq!(read("Ertha is")?, "ˈɜːðə ˈɪz");
    Ok(())
}

#[test]
fn an_unwritten_r_is_never_said_inside_a_word() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("law-abiding")?, "lˈɔːəbˈaɪdɪŋ");
    assert!(!read("sawing")?.contains('ɹ'));
    Ok(())
}

#[test]
fn a_listed_camel_case_word_says_its_entry_before_a_hyphen() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("YouTube-like")?, "jˈuːtjˌuːblˈaɪk");
    assert_eq!(read("anti-YouTube")?, read("anti-youtube")?);
    Ok(())
}

#[test]
fn a_hyphenated_compound_reads_as_linked() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let rows = [
        ("far-away", "fˈɑːɹəwˈeɪ"),
        ("far-gone", "fˈɑːɡˈɒn"),
        ("four-door car", "fˈɔːdˈɔː kˈɑː"),
        ("four-door inn", "fˈɔːdˈɔːɹ ˈɪn"),
    ];
    for (text, want) in rows {
        let out = engine.phonemize(&Input::text(text));
        assert_eq!(read_with(&engine, text), want, "{text}");
        assert_eq!(out.skipped, [], "{text}");
    }
    Ok(())
}

#[test]
fn a_bracket_or_quote_keeps_the_linking_r_and_a_break_drops_it() -> Result<(), Box<dyn Error>> {
    for text in ["far (away)", "far 'away'"] {
        assert!(read(text)?.starts_with("fˈɑːɹ"), "{text}");
    }
    for text in ["far… away", "far...away", "far — away", "far / away"] {
        let found = read(text)?;
        assert!(found.starts_with("fˈɑː") && !found.contains('ɹ'), "{text}");
    }
    assert!(read("far & away")?.starts_with("fˈɑːɹ"));
    Ok(())
}

#[test]
fn an_r_does_not_link_over_a_hyphen_between_spaces() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let out = engine.phonemize(&Input::text("far - away"));
    assert_eq!(read("far - away")?, "fˈɑː əwˈeɪ");
    assert_eq!(out.skipped, []);
    Ok(())
}

fn modern(engine: &Phonemizer, text: &str) -> Option<String> {
    let notation = engine.notation("modern")?;
    let out = engine.phonemize(&Input::text(text));
    let said: Vec<String> = out.sentences.iter().map(|s| notation.text(s)).collect();
    Some(said.join(" ").trim_end_matches('.').to_owned())
}

#[test]
fn the_modern_notation_shows_other_symbols_for_the_same_sounds() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let rows = [
        ("boat", "bˈəʊt", "bˈəwt"),
        ("care", "kˈeə", "kˈɛː"),
        ("cat", "kˈæt", "kˈat"),
        ("hot", "hˈɒt", "hˈɔt"),
        ("book", "bˈʊk", "bˈɵk"),
        ("sea", "sˈiː", "sˈɪj"),
        ("moon", "mˈuːn", "mˈʉwn"),
        ("day", "dˈeɪ", "dˈɛj"),
        ("time", "tˈaɪm", "tˈɑjm"),
        ("boy", "bˈɔɪ", "bˈoj"),
        ("cow", "kˈaʊ", "kˈaw"),
        ("saw", "sˈɔː", "sˈoː"),
        ("bird", "bˈɜːd", "bˈəːd"),
        ("deer", "dˈɪə", "dˈɪː"),
        ("cure", "kjˈʊə", "kjˈɵː"),
        ("happy", "hˈæpi", "hˈapi"),
        ("far away", "fˈɑːɹ əwˈeɪ", "fˈɑːɹ əwˈɛj"),
    ];
    for (word, voice, shown) in rows {
        assert_eq!(read_with(&engine, word), voice, "{word}");
        assert_eq!(modern(&engine, word).as_deref(), Some(shown), "{word}");
    }
    Ok(())
}

#[test]
fn the_modern_notation_changes_these_vowels_and_no_other_symbol() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let notation = engine.notation("modern").ok_or("no notation")?;
    let inventory = engine.inventory();
    let mut changed = Vec::new();
    for symbol in inventory.vowels.iter().chain(inventory.consonants) {
        let note = Note::Phonemes(symbol.clone());
        let out = engine.phonemize(&Input::text("x").with_note(Span::new(0, 1), note)?);
        let sentence = out.sentences.first().ok_or("no sentence")?;
        assert_eq!(sentence.text(), format!("{symbol}."));
        if notation.text(sentence) != sentence.text() {
            changed.push(symbol.as_str());
        }
    }
    let want = [
        "iː", "æ", "ɒ", "ɔː", "ʊ", "uː", "ɜː", "eɪ", "aɪ", "ɔɪ", "əʊ", "aʊ", "ɪə", "eə", "ʊə",
    ];
    assert_eq!(changed, want);
    Ok(())
}

#[test]
fn modern_symbols_in_a_caller_list_can_read_as_other_sounds() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let lexicon = engine.parse_lexicon("written\tsay\tnote\nzirek\t/zˈəwk/\t\n");
    let engine = engine.with_lexicon(lexicon.map_err(|e| format!("{e:?}"))?)?;
    let out = engine.phonemize(&Input::text("zirek"));
    let words = out.sentences.iter().flat_map(|s| &s.clauses);
    let parts = words.flat_map(|c| &c.words).flat_map(|w| &w.parts);
    let symbols: Vec<_> = parts.flat_map(|p| &p.phonemes).map(|p| &p.symbol).collect();
    assert_eq!(symbols, ["z", "ə", "w", "k"]);
    Ok(())
}

#[test]
fn a_caller_list_is_written_in_traditional_symbols() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let list = |say: &str| format!("written\tsay\tnote\nzirek\t/{say}/\t\n");
    assert!(engine.parse_lexicon(&list("zˈɵk")).is_err());
    let lexicon = engine.parse_lexicon(&list("zˈəʊk"));
    let engine = engine.with_lexicon(lexicon.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(modern(&engine, "zirek").as_deref(), Some("zˈəwk"));
    Ok(())
}

#[test]
fn a_listed_camel_case_word_in_a_respelling_says_its_entry() -> Result<(), Box<dyn Error>> {
    for word in ["YouTube", "YouTube-like"] {
        let engine = edeng_eng_gb::phonemizer()?;
        let lexicon = engine.parse_lexicon(&format!("written\tsay\tnote\nzzyt\t{word}\t\n"));
        let engine = engine.with_lexicon(lexicon.map_err(|e| format!("{e:?}"))?)?;
        assert_eq!(read_with(&engine, "zzyt"), read(word)?);
    }
    Ok(())
}
