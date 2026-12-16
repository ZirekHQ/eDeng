//! Checks the sound set against the symbols of `CMUdict`.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SYMBOLS: &str = include_str!("cmudict.symbols");
const MAPPING: &str = include_str!("../arpabet.tsv");

fn mapping() -> BTreeMap<&'static str, &'static str> {
    MAPPING
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect()
}

const PHONEMES: &str = "AA ɑ,AE æ,AH ʌ,AO ɔ,AW aʊ,AY aɪ,B b,CH tʃ,D d,DH ð,EH ɛ,ER ɝ,EY eɪ,\
    F f,G ɡ,HH h,IH ɪ,IY i,JH dʒ,K k,L l,M m,N n,NG ŋ,OW oʊ,OY ɔɪ,P p,R ɹ,S s,SH ʃ,T t,TH θ,\
    UH ʊ,UW u,V v,W w,Y j,Z z,ZH ʒ";

fn expected(symbol: &str) -> Option<&'static str> {
    let phoneme = symbol.trim_end_matches(|c: char| c.is_ascii_digit());
    let mut pairs = PHONEMES.split(',').filter_map(|pair| pair.split_once(' '));
    match symbol {
        "AH0" => Some("ə"),
        "ER0" => Some("ɚ"),
        _ => pairs.find_map(|(name, sound)| (name == phoneme).then_some(sound)),
    }
}

#[test]
fn every_cmudict_symbol_has_its_sound() {
    let listed: Vec<_> = MAPPING.lines().map(|line| line.split_once('\t')).collect();
    let symbols = SYMBOLS.lines();
    let wanted: Vec<_> = symbols.map(|s| Some(s).zip(expected(s))).collect();
    assert_eq!(listed, wanted);
}

#[test]
fn the_loader_knows_every_sound_of_the_mapping() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let letters = ('a'..='z').flat_map(|a| ('a'..='z').map(move |b| format!("{a}{b}")));
    let rows: String = letters
        .zip(mapping().values())
        .map(|(written, sound)| format!("{written}\t/{sound}/\t\n"))
        .collect();
    let source = format!("written\tsay\tnote\n{rows}");
    let errors = engine.parse_lexicon(&source).err().unwrap_or_default();
    assert!(errors.is_empty(), "{errors:?}");
    Ok(())
}

#[test]
fn the_sound_set_holds_only_sounds_of_the_mapping() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let inventory = engine.inventory();
    let sounds = inventory.vowels.iter().chain(inventory.consonants);
    let sounds: BTreeSet<_> = sounds.map(String::as_str).collect();
    let mapped: BTreeSet<_> = mapping().into_values().collect();
    assert_eq!(sounds, mapped);
    assert_eq!(inventory.vowels.len(), 17);
    assert_eq!(inventory.consonants.len(), 24);
    Ok(())
}
