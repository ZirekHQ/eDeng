//! Whole sentences with the Kurmanji pack.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};

const PARITY: &str = include_str!("parity_sentences.tsv");

type Outcome = Result<(), Box<dyn Error>>;

fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn check(cases: &[(&str, &[&str])]) -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for (text, want) in cases {
        assert_eq!(say(&engine, text), *want, "{text}");
    }
    Ok(())
}

fn same(pairs: &[(&str, &str)]) -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for (text, like) in pairs {
        assert_eq!(say(&engine, text), say(&engine, like), "{text}");
    }
    Ok(())
}

#[test]
fn an_ordinal_number_is_read_as_its_word() -> Outcome {
    same(&[
        ("3em", "sêyem"),
        ("3-yem", "sêyem"),
        ("12-emîn", "diwanzdeyemîn"),
        ("Roja 3yemîn", "Roja sêyemîn"),
    ])
}

#[test]
fn a_unicode_hyphen_joins_an_ordinal_suffix_as_a_hyphen_does() -> Outcome {
    same(&[
        ("3\u{2010}yem", "sêyem"),
        ("3\u{2011}yem", "sêyem"),
        ("12\u{2011}emîn", "diwanzdeyemîn"),
    ])
}

#[test]
fn a_pronoun_alone_before_a_comma_keeps_its_stress() -> Outcome {
    check(&[
        ("Ez, bi nivîsa", &["ˈɛz,bɪ nɪvˈisa."]),
        ("Ez bi nivîsa", &["ɛz bɪ nɪvˈisa."]),
    ])
}

#[test]
fn unread_text_does_not_make_an_acronym() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    assert_eq!(say(&engine, "ISO سلاو").first(), say(&engine, "ISO").first());
    Ok(())
}

#[test]
fn short_capitals_in_running_lowercase_text_are_spelled() -> Outcome {
    check(&[
        ("ISO sed kes hatin", &["ˌɪsˌeˈo sˈɛd kˈɛs hatˈɪn."]),
        ("ISO sed", &["ɪsˈo sˈɛd."]),
        ("UEFA sed kes hatin", &["ʊˈɛfa sˈɛd kˈɛs hatˈɪn."]),
        ("ew HWD dibêjin", &["eʊ hˌewˌedˈɛ dˌɪbeʒˈɪn."]),
        ("HWD", &["hˌɛr wɛki dˈɪn."]),
    ])
}

#[test]
fn an_ellipsis_joins_the_clauses_without_a_suffix() -> Outcome {
    check(&[
        ("min dît… te dît", &["mˈɪn dˈittɛ dˈit."]),
        ("min dît...", &["mˈɪn dˈit"]),
    ])
}

#[test]
fn a_period_before_a_quote_ends_the_sentence() -> Outcome {
    check(&[("min dît. “te dît", &["mˈɪn dˈit.", "tɛ dˈit."])])
}

#[test]
fn a_question_mark_inside_a_word_is_dropped() -> Outcome {
    check(&[
        ("min a?b dît", &["mˈɪn ˈab dˈit."]),
        ("min dît!te dît", &["mˈɪn dˈit tɛ dˈit."]),
    ])
}

#[test]
fn a_spaced_dash_is_a_comma_break() -> Outcome {
    check(&[("min dît — te dît", &["mˈɪn dˈit,tɛ dˈit."])])
}

#[test]
fn capitals_are_counted_per_clause() -> Outcome {
    check(&[(
        "ISO sed kes hatin, DNA",
        &["ˌɪsˌeˈo sˈɛd kˈɛs hatˈɪn,dnˈa."],
    )])
}

#[test]
fn text_without_words_yields_no_sentences() -> Outcome {
    check(&[("", &[]), ("  ,.! ", &[]), ("\n\n", &[]), ("سلاو", &[])])
}

#[test]
fn clause_breaks_keep_their_suffix_and_glue_the_next_clause() -> Outcome {
    check(&[("Silav, tu çawa yî?", &["sɪlˈav,tʊ tʃˈawa jˈi?"])])
}

#[test]
fn full_stop_question_and_exclamation_start_new_sentences() -> Outcome {
    check(&[(
        "Ez diçim. Tu tê? Erê!",
        &["ɛz dɪtʃˈɪm.", "tʊ tˈe?", "ˈɛre!"],
    )])
}

#[test]
fn text_without_a_terminator_ends_with_a_full_stop() -> Outcome {
    check(&[("Ez diçim", &["ɛz dɪtʃˈɪm."])])
}

#[test]
fn colon_continues_the_sentence_with_a_full_stop_suffix() -> Outcome {
    check(&[("Ew hat: min dît", &["eʊ hˈat.mˈɪn dˈit."])])
}

#[test]
fn repeated_breaks_collapse_and_a_trailing_comma_is_kept() -> Outcome {
    check(&[
        ("Ew hat, , min dît", &["eʊ hˈat,mˈɪn dˈit."]),
        ("Ew hat,", &["eʊ hˈat,"]),
    ])
}

#[test]
fn a_period_before_lowercase_text_does_not_end_the_sentence() -> Outcome {
    check(&[("Ew hat. min dît", &["eʊ hˈat mˈɪn dˈit."])])?;
    let engine = edeng_kmr::phonemizer()?;
    assert_eq!(say(&engine, "Ew hat. Ali çû").len(), 2);
    Ok(())
}

#[test]
fn each_line_is_its_own_paragraph() -> Outcome {
    check(&[("Ew hat\nTu çûyî", &["eʊ hˈat.", "tʊ tʃujˈi."])])
}

#[test]
fn decomposed_input_stays_one_word() -> Outcome {
    same(&[("hi\u{302}vi\u{302}", "hîvî")])
}

#[test]
fn apostrophes_split_words_without_panicking() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    assert_eq!(say(&engine, "n'an").len(), 1);
    assert_eq!(say(&engine, "n’an").len(), 1);
    Ok(())
}

fn with(rows: &str, text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let list = engine.parse_lexicon(&format!("written\tsay\tnote\n{rows}"));
    let list = list.map_err(|errors| format!("{errors:?}"))?;
    Ok(say(&engine.with_lexicon(list)?, text))
}

#[test]
fn a_respelling_is_read_with_the_usual_rules_and_stress() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let entry = "AB\tYekîtiya Ewropayê\t";
    let want = say(&engine, "Yekîtiya Ewropayê hat");
    assert_eq!(with(entry, "AB hat")?, want);
    assert_eq!(with(entry, "ab hat")?, say(&engine, "ab hat"));
    Ok(())
}

#[test]
fn phonemes_are_used_as_written() -> Outcome {
    let got = with("silav\t/sɪlˈaw/\t", "Silav, heval")?;
    assert_eq!(got, ["sɪlˈaw,hɛvˈal."]);
    Ok(())
}

#[test]
fn a_lexicon_entry_wins_over_acronym_spelling() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let got = with("ISO\tîso\t", "ISO sed kes hatin")?;
    assert_eq!(got, say(&engine, "îso sed kes hatin"));
    Ok(())
}

#[test]
fn the_lexicon_matches_whole_words_only() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let got = with("silav\t/sɪlˈaw/\t", "silavên")?;
    assert_eq!(got, say(&engine, "silavên"));
    Ok(())
}

#[test]
fn long_text_is_phonemized_without_blowing_up() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    assert_eq!(say(&engine, &"Ez diçim. ".repeat(20_000)).len(), 20_000);
    assert_eq!(say(&engine, &"a".repeat(300_000)).len(), 1);
    Ok(())
}

#[test]
fn percent_dollar_and_slash_are_spoken() -> Outcome {
    check(&[
        ("50%", &["pendʒˈi sɛdˈe."]),
        ("$10", &["dʊlˈar dˈɛh."]),
        ("3/4", &["sˈe slˈaʃ dʒˈar."]),
    ])
}

#[test]
fn decimals_and_grouped_digits_sound_like_their_spelling() -> Outcome {
    same(&[
        ("3,5", "sê û nîv"),
        ("3,15", "sê bêhnok yek pênc"),
        ("12.000", "12000"),
        ("1.502", "1502"),
        ("3.", "3"),
        ("2006-2007", "2006 2007"),
    ])
}

#[test]
fn times_dates_and_ordinals_are_spelled_as_words() -> Outcome {
    same(&[
        ("10:30", "saet deh û nîv"),
        ("28.10.2026", "bîst û heştê Çirîyê du hezar û bîst û şeş"),
        ("27/10/2026", "27.10.2026"),
        ("3-emîn", "sêyemîn"),
    ])
}

#[test]
fn currency_units_and_titles_are_spelled_as_words() -> Outcome {
    same(&[
        ("€5", "pênc euro"),
        ("5 €", "pênc euro"),
        ("5€ 10€", "pênc euro deh euro"),
        ("5€ 10", "pênc euro deh"),
        ("10€ 5", "deh euro pênc"),
        ("5€50", "pênc euro pêncî sent"),
        ("5€5", "pênc pênc euro"),
        ("5 km", "pênc kîlometre"),
        ("Dr. Ali", "doktor Ali"),
    ])?;
    let engine = edeng_kmr::phonemizer()?;
    assert_eq!(say(&engine, "Dr. Ali hat").len(), 1);
    Ok(())
}

#[test]
fn a_title_may_start_with_a_small_letter() -> Outcome {
    same(&[
        ("dr. Azad", "doktor Azad"),
        ("Ew dr.", "Ew doktor."),
        ("Ew dr Azad", "Ew doktor Azad"),
        ("prof. dr. Azad", "profesor doktor Azad"),
    ])
}

#[test]
fn a_doubled_full_stop_after_a_title_ends_no_sentence() -> Outcome {
    same(&[
        ("Dr.. Azad", "doktor Azad"),
        ("dr.. Azad", "doktor Azad"),
        ("prof.. Azad", "profesor Azad"),
    ])
}

#[test]
fn a_minus_sign_before_a_number_is_spoken() -> Outcome {
    check(&[
        ("-5", &["minˈʊs pˈendʒ."]),
        ("−5", &["minˈʊs pˈendʒ."]),
        ("Sar -5 derece", &["sˈar minˈʊs pˈendʒ dˌɛɾɛdʒˈɛ."]),
    ])
}

#[test]
fn parity_sentences_match() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let lines = PARITY.lines().skip(1);
    let rows: Vec<_> = lines.filter_map(|l| l.split_once('\t')).collect();
    assert!(!rows.is_empty() && rows.len() == PARITY.lines().skip(1).count());
    let differs = rows.into_iter().filter_map(|(input, want)| {
        let got = say(&engine, input).join("|");
        (got != want).then(|| format!("ROW {input}: got {got} want {want}"))
    });
    assert_eq!(differs.collect::<Vec<_>>().join("\n"), "");
    Ok(())
}
