//! A listed word without a condition says its British entry.

use std::collections::BTreeSet;
use std::error::Error;
use std::{fs, io};

use edeng::{Input, Phonemizer, Sentence};

const LIST: &str = include_str!("../pack/words.tsv");
const LIMIT: usize = 10 * 1024 * 1024;
const MARKS: [char; 2] = ['ˈ', 'ˌ'];
const VOWEL_STARTS: &str = "iɪɛæɑɒɔʊuʌɜəea";

fn read(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let said: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    let joined = said.join(" ");
    joined.strip_suffix('.').unwrap_or(&joined).to_owned()
}

/// `say` without each `ɹ` that no vowel follows.
fn dropped(say: &str) -> String {
    let heard = |(at, sound): (usize, char)| {
        let mut rest = say.chars().skip(at + 1).skip_while(|c| MARKS.contains(c));
        let kept = sound != 'ɹ' || rest.next().is_some_and(|c| VOWEL_STARTS.contains(c));
        kept.then_some(sound)
    };
    say.chars().enumerate().filter_map(heard).collect()
}

/// The word and the sounds of a row that has no condition and is no respelling.
fn entry(row: &str) -> Option<(&str, &str)> {
    let cells: Vec<_> = row.split('\t').collect();
    let (word, say) = (cells.first()?, cells.get(1)?);
    let sounds = say.strip_prefix('/')?.strip_suffix('/')?;
    cells
        .get(3)
        .is_none_or(|when| when.is_empty())
        .then_some((*word, sounds))
}

/// The volunteer list of the pack, or nothing without the file.
fn volunteers() -> io::Result<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/pack/volunteers.tsv");
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

/// Each filled row of `list` after its header, with its place in `file`.
fn rows<'a>(file: &'a str, list: &'a str) -> impl Iterator<Item = (String, &'a str)> {
    let numbered = list.lines().enumerate().skip(1);
    let filled = numbered.filter(|(_, row)| !row.is_empty());
    filled.map(move |(at, row)| (format!("{file}:{}", at + 1), row))
}

#[test]
fn an_entry_is_a_row_with_sounds_and_no_condition() {
    assert_eq!(entry("boat\t/bˈəʊt/"), Some(("boat", "bˈəʊt")));
    assert_eq!(entry("boat\t/bˈəʊt/\t\t"), Some(("boat", "bˈəʊt")));
    assert_eq!(entry("boat\t/bˈəʊt/\t\tprev=a"), None);
    assert_eq!(entry("boat\tbote\t"), None);
}

#[test]
fn every_listed_word_says_its_entry() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let volunteered = volunteers()?;
    let listed = rows("words.tsv", LIST).chain(rows("volunteers.tsv", &volunteered));
    let entries: Vec<_> = listed
        .filter_map(|(place, row)| Some((place, entry(row)?)))
        .collect();
    assert!(entries.len() > 100_000, "{}", entries.len());
    let said = entries
        .iter()
        .map(|(place, (word, say))| (place, read(&engine, word), dropped(say)));
    let differs: Vec<_> = said.filter(|(_, got, want)| got != want).take(20).collect();
    assert_eq!(differs, []);
    Ok(())
}

#[test]
fn a_word_whose_british_form_follows_by_rule_says_it() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (word, want) in [
        ("farther", "fˈɑːðə"),
        ("boat", "bˈəʊt"),
        ("drawing", "dɹˈɔːɪŋ"),
        ("sawing", "sˈɔːɪŋ"),
        ("stop", "stˈɒp"),
        ("father", "fˈɑːðə"),
        ("marry", "mˈæɹi"),
        ("merry", "mˈɛɹi"),
        ("mary", "mˈeəɹi"),
        ("hurry", "hˈʌɹi"),
        ("furry", "fˈɜːɹi"),
        ("student", "stjˈuːdənt"),
        ("duke", "djˈuːk"),
        ("news", "njˈuːz"),
        ("villeneuve", "vˈɪlɪnuːv"),
        ("secretary", "sˈɛkɹətəɹi"),
        ("territory", "tˈɛɹɪtəɹi"),
        ("hostile", "hˈɒstaɪl"),
    ] {
        assert_eq!(read(&engine, word), want, "{word}");
    }
    Ok(())
}

#[test]
fn a_possessive_without_its_own_row_says_its_word_and_the_ending() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (text, want) in [
        ("percent's", "pəsˈɛnts"),
        ("kilometre's", "kəlˈɒmətəz"),
        ("metre's", "mˈiːtəz"),
        ("million's", "mˈɪljənz"),
        ("litre's", "lˈiːtəz"),
        ("litre’s", "lˈiːtəz"),
        ("microfiche's", "mˈaɪkɹəʊfˌiːtʃɪz"),
    ] {
        assert_eq!(read(&engine, text), want, "{text}");
    }
    for (text, word) in [
        ("5%'s vote", "pəsˈɛnts"),
        ("1 km's end", "kəlˈɒmətəz"),
        ("1200 million's end", "mˈɪljənz"),
    ] {
        let said = read(&engine, text);
        assert!(said.contains(word), "{text}: {said}");
    }
    Ok(())
}

#[test]
fn a_british_spelling_says_the_reading_of_the_american_one() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (british, american, want) in [
        ("colour", "color", "kˈʌlə"),
        ("centre", "center", "sˈɛntə"),
        ("realise", "realize", "ɹˈiːəlˌaɪz"),
        ("catalogue", "catalog", "kˈætəlɒɡ"),
        ("anaemia", "anemia", "ənˈiːmiə"),
        ("travelling", "traveling", "tɹˈævəlɪŋ"),
        ("mitre", "miter", "mˈaɪtə"),
        ("jewellery", "jewelry", "dʒˈuːəlɹi"),
        ("manoeuvre", "maneuver", "mənˈuːvə"),
        ("manoeuvrable", "maneuverable", "mənˈuːvəɹəbəl"),
        ("outmanoeuvred", "outmaneuvered", "aʊtmənˈuːvəd"),
    ] {
        assert_eq!(read(&engine, american), want, "{american}");
        assert_eq!(read(&engine, british), want, "{british}");
    }
    Ok(())
}

#[test]
fn a_british_spelling_with_a_sense_of_its_own_says_that_sense() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (word, want) in [
        ("micrometer", "maɪkɹˈɒmətə"),
        ("micrometre", "mˈaɪkɹəʊmˌiːtə"),
        ("paralyses", "pəɹˈæləsˌiːz"),
        ("reanalyses", "ɹˌiːənˈæləsˌiːz"),
    ] {
        assert_eq!(read(&engine, word), want, "{word}");
    }
    Ok(())
}

#[test]
fn an_unstressed_ending_has_its_british_vowel() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (word, want) in [
        ("infirmity", "ɪnfˈɜːməti"),
        ("celebrities", "səlˈɛbɹətiz"),
        ("city", "sˈɪti"),
        ("military", "mˈɪlɪtəɹi"),
        ("monitor", "mˈɒnɪtə"),
        ("village", "vˈɪlɪdʒ"),
        ("manager", "mˈænɪdʒə"),
        ("mileage", "mˈaɪlɪdʒ"),
        ("dowager", "dˈaʊədʒə"),
        ("agenda", "ədʒˈɛndə"),
        ("privilege", "pɹˈɪvlɪdʒ"),
        ("needed", "nˈiːdɪd"),
        ("wicked", "wˈɪkɪd"),
        ("hatreds", "hˈeɪtɹɪdz"),
        ("hundred", "hˈʌndɹəd"),
        ("hundreds", "hˈʌndɹədz"),
        ("explicitly", "ɪksplˈɪsɪtli"),
        ("jupiter's", "dʒˈuːpɪtəz"),
        ("boxes", "bˈɒksɪz"),
        ("roses", "ɹˈəʊzɪz"),
        ("george's", "dʒˈɔːdʒɪz"),
        ("lisa's", "lˈiːsəz"),
        ("biggest", "bˈɪɡɪst"),
        ("interest", "ˈɪntɹəst"),
        ("noninterest", "nɒnˈɪntɹəst"),
        ("interested", "ˈɪntɹəstɪd"),
        ("honesty", "ˈɒnɪsti"),
        ("majesty", "mˈædʒəsti"),
        ("rabbit", "ɹˈæbɪt"),
        ("limited", "lˈɪmɪtɪd"),
        ("inevitable", "ˌɪnˈɛvɪtəbəl"),
        ("rapid", "ɹˈæpɪd"),
        ("justice", "dʒˈʌstɪs"),
        ("officer", "ˈɒfɪsə"),
        ("banana", "bənˈænə"),
    ] {
        assert_eq!(read(&engine, word), want, "{word}");
    }
    Ok(())
}

#[test]
fn a_final_a_has_its_british_vowel() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (word, want) in [
        ("schwa", "ʃwˈɑː"),
        ("wah's", "wˈɑːz"),
        ("shema", "ʃɪmˈɑː"),
        ("kumbaya", "kˌʊmbaɪjˈɑː"),
        ("gaga", "ɡˈɑːɡə"),
        ("fatwa", "fˈɑːtwə"),
        ("hezbullah", "hˈɛzbɑːlə"),
        ("hezbullah's", "hˈɛzbɑːləz"),
        ("hoopla", "hˈuːplˌɑː"),
        ("papa", "pˈɑːpə"),
        ("ottawa", "ˈɒtəwə"),
        ("maharaja's", "mɑːhəɹˈɑːʒəz"),
        ("salawah", "sˈæləwə"),
        ("africa", "ˈæfɹəkə"),
        ("chihuahua", "tʃəwˈɑːwə"),
        ("stadia", "stˈeɪdiə"),
        ("polkas", "pˈəʊlkəz"),
        ("ayatollahs", "ˌaɪətˈɒləz"),
        ("qaeda", "kˈaɪdə"),
        ("arkansas", "ˈɑːkənsˌɑː"),
        ("brouhaha", "bɹˈuːhɑːhə"),
        ("grandmas", "ɡɹˈændməz"),
        ("was", "wˈɒz"),
        ("huh", "hˈʌ"),
    ] {
        assert_eq!(read(&engine, word), want, "{word}");
    }
    Ok(())
}

#[test]
fn no_word_written_with_a_final_a_ends_in_a_short_strut_or_lot() {
    let written = |word: &str| {
        let word = word.strip_suffix("'s").unwrap_or(word);
        word.ends_with('a') || word.ends_with("ah")
    };
    let short = |say: &str| {
        let say = say.strip_suffix('z').unwrap_or(say);
        say.ends_with(['ʌ', 'ɒ'])
    };
    let rows = LIST.lines().skip(1).filter_map(entry);
    let wrong: Vec<_> = rows
        .filter(|(word, say)| written(word) && short(say))
        .collect();
    assert_eq!(wrong, []);
}

#[test]
fn only_named_words_keep_a_full_final_a_without_the_main_stress() {
    let full = "accra ahah arkansas arkansas's baja dada hoopla omaha omaha's utah utah's";
    let written = |word: &str| {
        let word = word.trim_end_matches(['s', '\'']);
        (word.ends_with('a') && !word.ends_with("aa")) || word.ends_with("ah")
    };
    let unstressed = |say: &str| {
        let say = say.strip_suffix('z').unwrap_or(say);
        say.ends_with("ɑː") && !say.ends_with("ˈɑː")
    };
    let rows = LIST.lines().skip(1).filter_map(entry);
    let kept: BTreeSet<_> = rows
        .filter(|(word, say)| written(word) && unstressed(say))
        .map(|(word, _)| word)
        .collect();
    assert_eq!(kept, full.split_whitespace().collect());
}

#[test]
fn the_compiled_list_stays_under_10_mb() -> Result<(), Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", edeng_eng_gb::MANIFEST)?;
    let compiled = engine.compile_lexicon(LIST);
    let bytes = compiled.map_err(|errors| format!("{:?}", errors.first()))?;
    assert!(bytes.len() < LIMIT, "{}", bytes.len());
    Ok(())
}
