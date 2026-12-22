use super::*;

type Outcome = Result<(), Box<dyn Error>>;

/// The links of a row, written as in the report of a word.
fn links(word: &str, say: &str) -> Result<Option<String>, Box<dyn Error>> {
    let aligner = Aligner::new(SPELLINGS, SYMBOLS)?;
    Ok(aligner.align(word, say).map(|links| written(&links)))
}

fn small() -> Result<Aligner, Box<dyn Error>> {
    let spellings = "[spellings]\na = { \"æ\" = \"cat\" }\nc = { \"k\" = \"cat\" }\n\
                     t = { \"t\" = \"cat\" }\n[rare]\n";
    Ok(Aligner::new(spellings, SYMBOLS)?)
}

#[test]
fn each_sound_is_linked_to_the_letters_that_wrote_it() -> Outcome {
    let rows = [
        ("hot", "/hˈɑt/", "h=h o=ˈɑ t=t"),
        ("father", "/fˈɑðɚ/", "f=f a=ˈɑ th=ð er=ɚ"),
        ("marry", "/mˈɛɹi/", "m=m a=ˈɛ rr=ɹ y=i"),
        ("merry", "/mˈɛɹi/", "m=m e=ˈɛ rr=ɹ y=i"),
        ("hurry", "/hˈɝi/", "h=h urr=ˈɝ y=i"),
        ("furry", "/fˈɝi/", "f=f urr=ˈɝ y=i"),
        ("new", "/nˈu/", "n=n ew=ˈu"),
        ("tune", "/tˈun/", "t=t u=ˈu n=n e=∅"),
        ("thought", "/θˈɔt/", "th=θ ough=ˈɔ t=t"),
        ("box", "/bˈɑks/", "b=b o=ˈɑ x=ks"),
        ("knight", "/nˈaɪt/", "kn=n igh=ˈaɪ t=t"),
        ("hopped", "/hˈɑpt/", "h=h o=ˈɑ pp=p e=∅ d=t"),
        ("nation", "/nˈeɪʃən/", "n=n a=ˈeɪ ti=ʃ o=ə n=n"),
        ("finger", "/fˈɪŋɡɚ/", "f=f i=ˈɪ n=ŋ g=ɡ er=ɚ"),
        ("singer", "/sˈɪŋɚ/", "s=s i=ˈɪ ng=ŋ er=ɚ"),
        ("table", "/tˈeɪbəl/", "t=t a=ˈeɪ b=b le=əl"),
        ("cat's", "/kˈæts/", "c=k a=ˈæ t=t 's=s"),
        (
            "secretary",
            "/sˈɛkɹətˌɛɹi/",
            "s=s e=ˈɛ c=k r=ɹ e=ə t=t a=ˌɛ r=ɹ y=i",
        ),
        ("fertile", "/fˈɝtəl/", "f=f er=ˈɝ t=t i=ə l=l e=∅"),
        ("mobile", "/mˈoʊbəl/", "m=m o=ˈoʊ b=b i=ə l=l e=∅"),
        ("player", "/plˈeɪɚ/", "p=p l=l ay=ˈeɪ er=ɚ"),
        ("furrier", "/fˈɝiɚ/", "f=f urr=ˈɝ i=i er=ɚ"),
        ("giraffe", "/dʒɚˈæf/", "g=dʒ ir=ɚ a=ˈæ ff=f e=∅"),
        ("energies", "/ˈɛnɚdʒiz/", "e=ˈɛ n=n er=ɚ g=dʒ ie=i s=z"),
        ("religion", "/ɹɪlˈɪdʒən/", "r=ɹ e=ɪ l=l i=ˈɪ gi=dʒ o=ə n=n"),
        ("tabler", "/tˈeɪbəlɚ/", "t=t a=ˈeɪ b=b l=əl er=ɚ"),
        ("hour", "/ˈaʊɚ/", "h=∅ ou=ˈaʊ r=ɚ"),
        ("business", "/bˈɪznəs/", "b=b u=ˈɪ s=z i=∅ n=n e=ə ss=s"),
        ("mccall", "/məkˈɔl/", "mc=mə c=k a=ˈɔ ll=l"),
        ("cupboard", "/kˈʌbɚd/", "c=k u=ˈʌ pb=b oar=ɚ d=d"),
        ("courtship", "/kˈɔɹtʃˌɪp/", "c=k ou=ˈɔ r=ɹ tsh=tʃ i=ˌɪ p=p"),
        ("hotshot", "/hˈɑʃˌɑt/", "h=h o=ˈɑ tsh=ʃ o=ˌɑ t=t"),
    ];
    for (word, say, want) in rows {
        assert_eq!(links(word, say)?.as_deref(), Some(want), "{word}");
    }
    Ok(())
}

#[test]
fn a_rare_reading_loses_to_one_that_is_not_rare() -> Outcome {
    let spellings = "[spellings]\na = { \"æ\" = \"\" }\nb = { \"b\" = \"\" }\n\
                     [rare]\nab = { \"æ b\" = \"\", \"æ\" = \"\" }\n";
    let aligner = Aligner::new(spellings, SYMBOLS)?;
    let links = |say| aligner.align("ab", say).map(|links| written(&links));
    assert_eq!(links("/æb/").as_deref(), Some("a=æ b=b"));
    assert_eq!(links("/æ/").as_deref(), Some("ab=æ"));
    Ok(())
}

#[test]
fn the_longer_first_link_wins_when_two_alignments_cost_the_same() -> Outcome {
    let spellings = "[spellings]\na = { \"æ\" = \"\" }\nab = { \"æ\" = \"\" }\n\
                     b = { \"b\" = \"\" }\nbb = { \"b\" = \"\" }\n[rare]\n";
    let aligner = Aligner::new(spellings, SYMBOLS)?;
    let links = aligner.align("abb", "/æb/").map(|links| written(&links));
    assert_eq!(links.as_deref(), Some("ab=æ b=b"));
    Ok(())
}

#[test]
fn a_table_error_names_the_file_and_the_line() {
    let tables = [
        ("[spellings]\na = { \"zz\" = \"cat\" }\n[rare]\n", 2),
        ("[spellings]\n[rare]\n\"\" = { \"k\" = \"cat\" }\n", 3),
    ];
    for (table, line) in tables {
        let error = Aligner::new(table, SYMBOLS).err().unwrap_or_default();
        let place = format!("xtask/src/eng_align/spellings.toml:{line}: ");
        assert!(error.starts_with(&place), "{error}");
    }
    let error = Aligner::new("[spellings\n", SYMBOLS).err();
    let error = error.unwrap_or_default();
    assert!(error.contains("spellings.toml"), "{error}");
    assert!(error.contains("line 1"), "{error}");
}

#[test]
fn a_symbol_line_without_ipa_names_the_file_and_the_line() {
    let error = Aligner::new(SPELLINGS, "AA\tɑ\nBAD\n").err();
    let error = error.unwrap_or_default();
    assert!(
        error.starts_with("crates/edeng-eng/arpabet.tsv:2: "),
        "{error}"
    );
}

#[test]
fn a_list_row_without_sounds_names_the_list_and_the_line() {
    let got = checked("words.tsv", "written\tsay\ncat\t/kˈæt/\ndog\n".to_string());
    let error = got.err().unwrap_or_default();
    assert!(error.starts_with("words.tsv:3: "), "{error}");
    let list = "written\tsay\ncat\t/kˈæt/\n".to_string();
    assert_eq!(checked("words.tsv", list.clone()), Ok(list));
}

#[test]
fn a_row_that_the_spellings_cannot_write_is_not_aligned() -> Outcome {
    assert_eq!(links("aaa", "/tɹˌɪpəlˈeɪ/")?, None);
    assert_eq!(links("cat", "/kˈæ/")?, None);
    assert_eq!(links("ca", "/kˈæt/")?, None);
    Ok(())
}

#[test]
fn a_say_that_is_not_phonemes_is_not_aligned() -> Outcome {
    assert_eq!(links("cat", "cat")?, None);
    assert_eq!(links("cat", "/kyt/")?, None);
    Ok(())
}

#[test]
fn the_links_hold_every_letter_and_sound_of_a_row_in_order() -> Outcome {
    let aligner = Aligner::new(SPELLINGS, SYMBOLS)?;
    let lists = lists()?;
    for (word, say) in rows(&lists) {
        let Some(links) = aligner.align(word, say) else {
            continue;
        };
        let letters: String = links.iter().map(|link| link.letters).collect();
        let sounds: String = links
            .iter()
            .flat_map(|link| &link.sounds)
            .copied()
            .collect();
        assert_eq!(
            (letters.as_str(), format!("/{sounds}/").as_str()),
            (word, say)
        );
    }
    Ok(())
}

#[test]
fn each_reading_of_a_spelling_is_used_by_its_example_word() -> Outcome {
    let aligner = Aligner::new(SPELLINGS, SYMBOLS)?;
    let lists = lists()?;
    let file: File = toml::from_str(SPELLINGS)?;
    let mut unused = Vec::new();
    for (letters, readings) in file.spellings.iter().chain(&file.rare) {
        for (sounds, example) in readings {
            let sounds = sounds.get_ref();
            if !fires(&aligner, &lists, (letters, sounds), example) {
                unused.push(format!("{letters}={sounds} in {example}"));
            }
        }
    }
    assert_eq!(unused, Vec::<String>::new());
    Ok(())
}

fn fires(aligner: &Aligner, lists: &[String], reading: (&str, &str), example: &str) -> bool {
    let links = rows(lists)
        .filter(|(word, _)| *word == example)
        .filter_map(|(word, say)| aligner.align(word, say));
    links.flatten().any(|link| {
        let symbols: Vec<_> = link.sounds.iter().map(|sound| unstressed(sound)).collect();
        (link.letters, symbols.join(" ").as_str()) == reading
    })
}

#[test]
fn the_report_counts_the_rows_it_cannot_align_and_shows_them() -> Outcome {
    let list = "written\tsay\tnote\ncat\t/kˈæt/\ndog\t/dˈɔɡ/\ntact\t/tˈækt/\n".to_string();
    let report = Report::new(&small()?, &[list]).to_string();
    assert_eq!(report, "3 rows, 1 not aligned (33.33%)\n  dog /dˈɔɡ/\n");
    Ok(())
}

#[test]
fn the_report_spreads_its_examples_over_the_list() -> Outcome {
    let rows: String = (0..200).map(|n| format!("w{n}\t/x/\n")).collect();
    let report = Report::new(&small()?, &[format!("written\tsay\n{rows}")]).to_string();
    let shown: Vec<_> = report.lines().skip(1).collect();
    assert_eq!(shown.len(), EXAMPLES);
    assert_eq!(shown.first(), Some(&"  w0 /x/"));
    assert_eq!(shown.last(), Some(&"  w190 /x/"));
    Ok(())
}

#[test]
fn an_empty_list_reports_no_rows() -> Outcome {
    let report = Report::new(&small()?, &[]).to_string();
    assert_eq!(report, "0 rows, 0 not aligned (0.00%)\n");
    Ok(())
}

#[test]
fn a_word_with_two_readings_shows_both() -> Outcome {
    let shown = word_report(&Aligner::new(SPELLINGS, SYMBOLS)?, &lists()?, "abuse")?;
    let want = "abuse /əbjˈuz/ a=ə b=b u=jˈu s=z e=∅\nabuse /əbjˈus/ a=ə b=b u=jˈu s=s e=∅\n";
    assert_eq!(shown, want);
    Ok(())
}

#[test]
fn a_word_with_no_alignment_says_so() -> Outcome {
    let list = "written\tsay\tnote\ndog\t/dˈɔɡ/\n".to_string();
    let shown = word_report(&small()?, &[list], "dog")?;
    assert_eq!(shown, "dog /dˈɔɡ/ not aligned\n");
    Ok(())
}

#[test]
fn a_word_that_no_list_has_is_an_error() -> Outcome {
    let got = word_report(&small()?, &[], "cat");
    assert_eq!(got, Err("`cat`: not in the word list".to_string()));
    Ok(())
}

#[test]
fn at_most_one_row_in_a_hundred_is_not_aligned() -> Outcome {
    let report = Report::new(&Aligner::new(SPELLINGS, SYMBOLS)?, &lists()?);
    assert!(report.rows > 100_000);
    assert!(report.unaligned.len() * 100 <= report.rows, "{report}");
    Ok(())
}
