//! Each row of divergence.tsv pairs an input with a spelling it must sound like.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};

const SAME_AS_SPELLING: &str = include_str!("divergence.tsv");

fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

#[test]
fn each_input_sounds_like_its_spelling() -> Result<(), Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let lines = SAME_AS_SPELLING.lines();
    let rows: Vec<_> = lines.filter_map(|l| l.split_once('\t')).collect();
    assert!(!rows.is_empty() && rows.len() == SAME_AS_SPELLING.lines().count());
    let differs = rows.into_iter().filter_map(|(input, spelled)| {
        let got = say(&engine, input);
        let want = say(&engine, spelled);
        (got != want).then(|| format!("{input}: got {got:?} want {want:?} ({spelled})"))
    });
    assert_eq!(differs.collect::<Vec<_>>().join("\n"), "");
    Ok(())
}
