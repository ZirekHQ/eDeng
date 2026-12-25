//! Recognition of numbers and of the minus sign in front of them.

use std::collections::BTreeMap;

use edeng_normalize::{Agreement, Amount, Digits, NumberData, NumberSounds, NumberWords, Value};
use toml::Spanned;
use unicode_normalization::UnicodeNormalization;

use crate::load::format::{self, Clock, List, Numbers, Ordinal, Words};
use crate::load::Tokens;
use crate::visible::Visible;

/// The data of the `[tokens]` and `[numbers]` sections that recognition needs.
pub(crate) fn data(tokens: &Tokens) -> NumberData {
    let mut data = NumberData::default();
    data.minus.clone_from(tokens.minus.get_ref());
    data.hyphen_minus.clone_from(tokens.hyphen_minus.get_ref());
    data.minus_after.clone_from(tokens.minus_after.get_ref());
    data
}

pub(crate) fn add_numbers(data: &mut NumberData, numbers: &Numbers) {
    if let Some(format) = &numbers.format {
        data.group.clone_from(format.group.get_ref());
        data.decimal.clone_from(format.decimal.get_ref());
    }
    let ordinals = numbers.ordinal.iter();
    let suffixes = ordinals.flat_map(|ordinal| [&ordinal.plain, &ordinal.formal]);
    let suffixes = suffixes.flat_map(|list| list.get_ref());
    data.ordinals = suffixes.map(|suffix| suffix.get_ref().clone()).collect();
    add_names(data, numbers);
    data.words = number_words(numbers);
    let sounds = numbers.sounds.iter();
    sounds.for_each(|sounds| number_sounds(&mut data.sounds, sounds));
    let english = numbers.english.iter();
    english.for_each(|english| crate::english::add(data, english.get_ref()));
}

fn number_sounds(out: &mut NumberSounds, sounds: &format::NumberSounds) {
    out.units = texts(&sounds.units);
    out.teens = texts(&sounds.teens);
    out.tens = texts(&sounds.tens);
    out.and.clone_from(sounds.and.get_ref());
    out.hundred.clone_from(sounds.hundred.get_ref());
    out.thousand.clone_from(sounds.thousand.get_ref());
    out.million.clone_from(sounds.million.get_ref());
    out.decimal_word.clone_from(sounds.decimal_word.get_ref());
}

/// The words of `[numbers.words]` and of the sections it needs. A section that
/// is absent or holds cardinals alone gives none.
fn number_words(numbers: &Numbers) -> NumberWords {
    let mut out = NumberWords::default();
    let words = numbers.words.as_ref();
    if let Some(words) = words.filter(|words| words.get_ref().speaks()) {
        cardinals(&mut out, words.get_ref());
        endings(&mut out, words.get_ref());
        let calendar = numbers.calendar.iter();
        calendar.for_each(|calendar| out.months = texts(&calendar.months));
        numbers.clock.iter().for_each(|c| clock_words(&mut out, c));
        let ordinal = numbers.ordinal.iter();
        ordinal.for_each(|ordinal| ordinal_endings(&mut out, ordinal));
    }
    out
}

fn cardinals(out: &mut NumberWords, words: &format::NumberWords) {
    out.units = texts(&words.units);
    out.tens = texts(&words.tens);
    out.hundred.clone_from(words.hundred.get_ref());
    out.thousand.clone_from(words.thousand.get_ref());
    out.million.clone_from(words.million.get_ref());
    out.and.clone_from(words.and.get_ref());
}

fn endings(out: &mut NumberWords, words: &format::NumberWords) {
    let text = |word: &Spanned<String>| word.get_ref().clone();
    out.minus = words.minus.as_ref().map(text).unwrap_or_default();
    out.vowels = words.vowels.as_ref().map(text).unwrap_or_default();
    let linking = words.date_linking.as_ref().map(texts);
    let mut linking = linking.into_iter().flatten();
    out.date_consonant = linking.next().unwrap_or_default();
    out.date_vowel = linking.next().unwrap_or_default();
}

fn clock_words(out: &mut NumberWords, clock: &Clock) {
    out.hour.clone_from(clock.hour.get_ref());
    out.quarter.clone_from(clock.quarter.get_ref());
    out.half.clone_from(clock.half.get_ref());
    out.to.clone_from(clock.to.get_ref());
    out.minute.clone_from(clock.minute.get_ref());
    out.second.clone_from(clock.second.get_ref());
}

/// `plain` holds the short endings and `formal` the long ones, each after a
/// consonant and after a vowel.
fn ordinal_endings(out: &mut NumberWords, ordinal: &Ordinal) {
    let mut short = texts(&ordinal.plain).into_iter();
    let mut long = texts(&ordinal.formal).into_iter();
    for endings in [&mut out.ordinal_consonant, &mut out.ordinal_vowel] {
        endings.short = short.next().unwrap_or_default();
        endings.long = long.next().unwrap_or_default();
    }
}

pub(crate) fn texts(list: &List) -> Vec<String> {
    let words = list.get_ref().iter();
    words.map(|word| word.get_ref().clone()).collect()
}

fn add_names(data: &mut NumberData, numbers: &Numbers) {
    let currencies = numbers.currencies.iter().flatten();
    let words = currencies.clone();
    let words = words.map(|(code, c)| (code.clone(), c.word.get_ref().clone()));
    data.currencies = words.collect();
    let minor = currencies.clone().filter_map(|(code, c)| {
        let word = c.minor.as_ref()?.get_ref().clone();
        Some((code.clone(), word))
    });
    data.minor = minor.collect();
    let visible = |sign: &str| Visible::new(sign).text.into_owned();
    let signs = currencies.map(|(code, c)| (visible(c.sign.get_ref()), code.clone()));
    data.signs = signs.filter(|(sign, _)| !sign.is_empty()).collect();
    data.units = names(numbers.units.as_ref());
    data.titles = names(numbers.titles.as_ref());
    let fixed = numbers.fixed.iter().flat_map(|fixed| fixed.keys());
    data.fixed = fixed.cloned().collect();
}

/// The list with its written forms in NFC, as words are compared.
fn names(list: Option<&Words>) -> BTreeMap<String, String> {
    let entries = list.into_iter().flatten();
    let entry =
        |(name, word): (&String, &Spanned<String>)| (name.nfc().collect(), word.get_ref().clone());
    entries.map(entry).collect()
}

/// Bytes of the minus sign at `at`, if it stands before a number.
pub(crate) fn minus(data: &NumberData, line: &str, at: usize) -> Option<usize> {
    let (before, rest) = (line.get(..at)?, line.get(at..)?);
    let mark = rest.chars().next()?;
    let after = rest.get(mark.len_utf8()..)?;
    let hyphen = || data.hyphen_minus.contains(mark) && may_precede(data, before);
    let allowed = data.minus.contains(mark) || hyphen();
    (allowed && starts_number(data, after)).then_some(mark.len_utf8())
}

fn may_precede(data: &NumberData, before: &str) -> bool {
    let open = |c: char| c.is_whitespace() || data.minus_after.contains(c);
    let signed = || data.signs.keys().any(|s| before.ends_with(s.as_str()));
    before.chars().next_back().is_none_or(open) || signed()
}

/// Whether `text` starts with a digit, or with a currency sign and a digit.
fn starts_number(data: &NumberData, text: &str) -> bool {
    let digit = |text: &str| text.starts_with(|c: char| c.is_ascii_digit());
    let mut signs = data.signs.keys();
    digit(text) || signs.any(|sign| text.strip_prefix(sign.as_str()).is_some_and(digit))
}

fn digits_len(text: &str) -> usize {
    text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len()
}

/// The text after `mark`, which must not be empty.
fn after<'a>(text: &'a str, mark: &str) -> Option<&'a str> {
    text.strip_prefix(mark).filter(|_| !mark.is_empty())
}

/// Bytes of a group mark and exactly three digits.
fn group(data: &NumberData, text: &str) -> Option<usize> {
    let digits = after(text, &data.group)?.bytes().take(4);
    let three = digits.take_while(u8::is_ascii_digit).count() == 3;
    three.then(|| data.group.len() + 3)
}

/// Reads the numbers of one line, from left to right.
#[derive(Default)]
pub(crate) struct Reader {
    /// The end of the last run of groups that turned out not to be grouped.
    ungrouped_end: usize,
}

impl Reader {
    /// The number that starts at `at`, and its bytes.
    pub(crate) fn number(
        &mut self,
        data: &NumberData,
        line: &str,
        at: usize,
    ) -> Option<(Value, usize)> {
        let text = line.get(at..)?;
        let grouped = self.grouped(data, text, at);
        let len = grouped.unwrap_or_else(|| digits_len(text));
        let integer = text.get(..len)?.replace(&data.group, "");
        let (value, more) = cardinal(data, &integer, text.get(len..)?)?;
        Some((value, len + more))
    }

    /// Bytes of the grouped integer at the start of `text`. Each run of groups
    /// is scanned once.
    fn grouped(&mut self, data: &NumberData, text: &str, at: usize) -> Option<usize> {
        let head = digits_len(text);
        let may_group = (1..=3).contains(&head) && !text.starts_with('0');
        if !may_group || at < self.ungrouped_end {
            return None;
        }
        let end = groups_end(data, text, head);
        let next = text.get(end..).and_then(|rest| after(rest, &data.group));
        if next.is_some_and(|next| next.starts_with(|c: char| c.is_ascii_digit())) {
            self.ungrouped_end = at + end;
            return None;
        }
        (end > head).then_some(end)
    }
}

/// The byte after the groups that follow a head of `head` bytes.
fn groups_end(data: &NumberData, text: &str, head: usize) -> usize {
    let mut end = head;
    while let Some(len) = text.get(end..).and_then(|rest| group(data, rest)) {
        end += len;
    }
    crate::steps::add(end);
    end
}

/// The digits after a decimal or group mark at the start of `text`, and the
/// bytes of the mark and the digits.
fn fraction<'a>(data: &NumberData, text: &'a str) -> Option<(&'a str, usize)> {
    let group = data.english.is_none().then_some(&data.group);
    let mut marks = [Some(&data.decimal), group].into_iter().flatten();
    marks.find_map(|mark| {
        let rest = after(text, mark)?;
        let digits = rest.get(..digits_len(rest))?;
        (!digits.is_empty()).then(|| (digits, mark.len() + digits.len()))
    })
}

/// The number of `integer` with the decimals at the start of `rest`, and the
/// bytes of the decimals.
fn cardinal(data: &NumberData, integer: &str, rest: &str) -> Option<(Value, usize)> {
    let (decimals, len) = match fraction(data, rest) {
        Some((decimals, len)) => (Digits::new(decimals), len),
        None => (None, 0),
    };
    let amount = Amount::new(false, Digits::new(integer)?, decimals);
    let agreement = Agreement::default();
    Some((Value::cardinal(amount, agreement), len))
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use edeng_normalize::{
        grouped_sounds, speak, Agreement, Amount, Digits, NumberData, NumberWords, Piece, Value,
    };

    use super::add_numbers;
    use crate::load::format::Numbers;
    use crate::load::Tokens;
    use crate::token::{tokenize, TokenFormat, TokenKind};

    type Outcome = Result<(), Box<dyn Error>>;

    const TOKENS: &str = r#"
        joiners = "-'"
        comma = ",;"
        colon = ":"
        question = "?"
        exclamation = "!"
        full_stop = "."
        ellipsis = ["...", "…"]
        dashes = "–"
        brackets = "(){}\""
        minus = "−"
        hyphen_minus = "-"
        minus_after = "([,;:\""
        lowercase_continues = true
        camel_split = true
    "#;

    const NUMBERS: &str = r#"
        [format]
        group = "."
        decimal = ","
        [currencies]
        USD = { sign = "$", word = "d" }
        EUR = { sign = "€", word = "e" }
        [ordinal]
        plain = ["qa", "yqa"]
        formal = ["qé", "yqé"]
    "#;

    fn format() -> Result<TokenFormat, toml::de::Error> {
        let tokens: Tokens = toml::from_str(TOKENS)?;
        let numbers: Numbers = toml::from_str(NUMBERS)?;
        Ok(TokenFormat::new(Some(&tokens), None).with_numbers(Some(&numbers)))
    }

    /// Each token written short: a number as `integer` or `integer|fraction`.
    fn short(kind: &TokenKind<'_>) -> String {
        match kind {
            TokenKind::Word(word) => format!("w:{word}"),
            TokenKind::Value(value) => short_value(value),
            TokenKind::Ordinal { value, suffix } => ordinal(value, suffix),
            TokenKind::Minus => "minus".to_string(),
            TokenKind::Boundary(brk) => format!("{brk:?}"),
            TokenKind::Unread => "unread".to_string(),
            _ => "named".to_string(),
        }
    }

    fn written(amount: &Amount) -> String {
        let sign = if amount.negative { "negative " } else { "" };
        let integer = amount.integer.as_str();
        match &amount.fraction {
            Some(fraction) => format!("{sign}{integer}|{}", fraction.as_str()),
            None => format!("{sign}{integer}"),
        }
    }

    fn short_value(value: &Value) -> String {
        match value {
            Value::Cardinal { amount, .. } => written(amount),
            Value::Clock {
                hour,
                minute,
                second,
                ..
            } => clock(format!("{hour}:{minute}"), *second),
            Value::Date {
                day, month, year, ..
            } => dated(*day, *month, *year),
            other => format!("{other:?}"),
        }
    }

    fn dated(day: u8, month: u8, year: Option<u16>) -> String {
        format!("date:{day}/{month}/{}", year.unwrap_or_default())
    }

    fn clock(time: String, second: Option<u8>) -> String {
        match second {
            Some(second) => format!("{time}:{second}"),
            None => time,
        }
    }

    /// An ordinal as `ord:digits:form:suffix`.
    fn ordinal(value: &Value, suffix: &str) -> String {
        match value {
            Value::Ordinal { value, form, .. } => {
                format!("ord:{}:{form}:{suffix}", value.as_str())
            }
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn hours_minutes_and_seconds_are_a_time() -> Outcome {
        assert_read(&[
            ("12:30", "12:30"),
            ("9:05", "9:5"),
            ("0:00", "0:0"),
            ("23:59:59", "23:59:59"),
            ("12:10:15", "12:10:15"),
            ("ab:10:30", "w:ab 10:30"),
        ])
    }

    #[test]
    fn a_time_out_of_range_or_in_a_longer_colon_run_is_plain_numbers() -> Outcome {
        assert_read(&[
            ("24:00", "24 00"),
            ("12:60", "12 60"),
            ("12:30:60", "12 30 60"),
            ("12:30:15:20", "12 30 15 20"),
            ("123:45", "123 45"),
            ("1:5", "1 5"),
            ("1:123", "1 123"),
            ("1.234:10:30", "1234 10 30"),
        ])
    }

    #[test]
    fn clause_punctuation_next_to_a_time_still_breaks() -> Outcome {
        assert_read(&[
            ("10:30, ab", "10:30 Comma w:ab"),
            ("10:30.", "10:30 FullStop"),
            ("10:30. Ab", "10:30 FullStop w:Ab"),
            ("10:30: ab", "10:30 Colon w:ab"),
            ("(10:30)?", "10:30 Question"),
            ("10:30-11:00", "10:30 11:0"),
        ])
    }

    #[test]
    fn dates_are_dotted_slashed_or_year_first() -> Outcome {
        assert_read(&[
            ("28.10.2026", "date:28/10/2026"),
            ("28/10/2026", "date:28/10/2026"),
            ("2026-10-28", "date:28/10/2026"),
            ("1.2.2026.", "date:1/2/2026 FullStop"),
            ("1.2.2026, 3/4/2026", "date:1/2/2026 Comma date:3/4/2026"),
            ("1.1.2026-31.1.2026", "date:1/1/2026 date:31/1/2026"),
        ])
    }

    #[test]
    fn other_runs_of_numbers_are_not_dates() -> Outcome {
        assert_read(&[
            ("28.13.2026", "28|13 2026"),
            ("32/1/2026", "32 1 2026"),
            ("2006-2007", "2006 2007"),
            ("1.2.202", "1|2 202"),
            ("1.2.20261", "1|2 20261"),
            ("2026-1-02", "2026 1 02"),
            ("1.2.2026.5", "1|2 2026|5"),
            ("1.2.3.4.2026", "1|2 3|4 2026"),
            ("1/2/2026/3", "1 2 2026 3"),
            ("2026-10-28-29", "2026 10 28 29"),
            ("1.000.2026", "1|000 2026"),
        ])
    }

    #[test]
    fn a_suffix_of_the_pack_makes_an_ordinal() -> Outcome {
        assert_read(&[
            ("3qa", "ord:3:qa:qa"),
            ("3-yqa", "ord:3:yqa:yqa"),
            ("12-qé", "ord:12:qé:qé"),
            ("12yqé", "ord:12:yqé:yqé"),
            ("3qe\u{301}", "ord:3:qé:qe\u{301}"),
            ("123456789qa", "ord:123456789:qa:qa"),
            ("3qa, ab", "ord:3:qa:qa Comma w:ab"),
            ("3qa-ab", "ord:3:qa:qa w:ab"),
            ("3qa'ab", "ord:3:qa:qa w:ab"),
            ("3qa?ab", "ord:3:qa:qa w:ab"),
            ("1.5.3qa", "1|5 ord:3:qa:qa"),
        ])
    }

    #[test]
    fn other_letters_after_a_number_are_a_word() -> Outcome {
        assert_read(&[
            ("1234567890qa", "1234567890 w:qa"),
            ("3qaxx", "3 w:qaxx"),
            ("3qaxx-ab", "3 w:qaxx-ab"),
            ("3--qa", "3 w:qa"),
            ("3 qa", "3 w:qa"),
            ("3QA", "3 w:QA"),
            ("1.000qa", "1000 w:qa"),
            ("3,5qa", "3|5 w:qa"),
            ("2026an", "2026 w:an"),
        ])
    }

    #[test]
    fn a_minus_before_a_time_date_or_ordinal_is_its_own_token() -> Outcome {
        assert_read(&[
            ("-10:30", "minus 10:30"),
            ("−28.10.2026", "minus date:28/10/2026"),
            ("-3qa", "minus ord:3:qa:qa"),
        ])
    }

    #[test]
    fn invisible_characters_stay_out_of_times_and_suffixes() -> Outcome {
        assert_read(&[
            ("1\u{200b}0:\u{200b}30", "10:30"),
            ("3-\u{200b}q\u{200b}a", "ord:3:qa:q\u{200b}a"),
            ("3\u{2011}\u{200b}q\u{200b}a", "ord:3:qa:q\u{200b}a"),
        ])
    }

    fn read(line: &str) -> Result<String, toml::de::Error> {
        let format = format()?;
        let tokens = tokenize(line, &format);
        let short: Vec<String> = tokens.iter().map(|token| short(&token.kind)).collect();
        Ok(short.join(" "))
    }

    fn assert_read(rows: &[(&str, &str)]) -> Outcome {
        for (line, expected) in rows {
            assert_eq!(read(line)?, *expected, "{line:?}");
        }
        Ok(())
    }

    #[test]
    fn a_number_is_a_cardinal_value_without_grammar_or_sign() -> Outcome {
        let format = format()?;
        let integer = Digits::new("12").ok_or("digits")?;
        let value = Value::cardinal(Amount::new(false, integer, None), Agreement::default());
        let kinds: Vec<_> = tokenize("12", &format)
            .into_iter()
            .map(|t| t.kind)
            .collect();
        assert_eq!(kinds, [TokenKind::Value(value)]);
        Ok(())
    }

    #[test]
    fn words_numbers_and_symbols_are_split() -> Outcome {
        assert_read(&[
            ("ab $10 ab 50% 3.14 1/2", "w:ab 10 w:ab 50 3|14 1 2"),
            ("a5b", "w:a 5 w:b"),
            ("007", "007"),
            ("٣", ""),
        ])
    }

    #[test]
    fn a_dot_before_three_digits_groups_thousands() -> Outcome {
        assert_read(&[
            ("1.502", "1502"),
            ("1.000.000", "1000000"),
            ("12.000", "12000"),
            ("123.456,7", "123456|7"),
            ("1.234,56", "1234|56"),
        ])
    }

    #[test]
    fn other_marks_between_digits_start_decimals() -> Outcome {
        assert_read(&[
            ("3,5", "3|5"),
            ("3.14", "3|14"),
            ("0.500", "0|500"),
            ("01.000", "01|000"),
            ("1.2345", "1|2345"),
            ("1234.567", "1234|567"),
            ("1234,5", "1234|5"),
            ("1,234,5", "1|234 5"),
        ])
    }

    #[test]
    fn a_grouped_run_before_a_dot_and_a_digit_is_not_grouped() -> Outcome {
        assert_read(&[
            ("1.234.56", "1|234 56"),
            ("1.000.000.5", "1|000 000|5"),
            ("1.000.0000", "1|000 0000"),
            ("1.234.56 7.000", "1|234 56 7000"),
            ("1.234,56.7", "1234|56 7"),
        ])
    }

    #[test]
    fn a_mark_without_a_digit_after_it_is_not_part_of_the_number() -> Outcome {
        assert_read(&[
            ("1.", "1 FullStop"),
            ("1.000.", "1000 FullStop"),
            ("1, 2", "1 Comma 2"),
            ("3... A", "3 Ellipsis w:A"),
        ])
    }

    #[test]
    fn a_colon_run_of_four_numbers_is_plain_numbers() -> Outcome {
        assert_read(&[("12:10:15:20", "12 10 15 20")])
    }

    #[test]
    fn a_minus_before_a_number_is_a_token() -> Outcome {
        assert_read(&[
            ("-5", "minus 5"),
            ("−5", "minus 5"),
            ("ab -5 ab", "w:ab minus 5 w:ab"),
            ("(-5)", "minus 5"),
            ("a: -5", "w:a Colon minus 5"),
            ("\"-5", "minus 5"),
            ("a−5", "w:a minus 5"),
        ])
    }

    #[test]
    fn a_minus_may_stand_before_or_after_a_currency_sign() -> Outcome {
        assert_read(&[
            ("-$5", "minus 5"),
            ("−€5", "minus 5"),
            ("$-5", "minus 5"),
            ("€-5", "minus 5"),
            ("-$", ""),
        ])
    }

    #[test]
    fn a_hyphen_between_numbers_or_after_a_word_is_not_a_minus() -> Outcome {
        assert_read(&[
            ("2006-2007", "2006 2007"),
            ("a-5", "w:a 5"),
            ("{-5", "5"),
            ("5 - 3", "5 3"),
            ("- 5", "5"),
            ("-", ""),
            ("--5", "5"),
            ("-a", "w:a"),
        ])
    }

    #[test]
    fn spans_cover_the_number_and_its_invisible_characters() -> Outcome {
        let format = format()?;
        let tokens = tokenize("-1\u{200b}.000 ", &format);
        let spans: Vec<_> = tokens.iter().map(|t| (t.span.start, t.span.end)).collect();
        assert_eq!(spans, [(0, 1), (1, 9)]);
        Ok(())
    }

    #[test]
    fn without_a_number_format_only_digit_runs_are_read() -> Outcome {
        let format = TokenFormat::new(None, None);
        let kinds = tokenize("-1.000 10:30", &format);
        let short: Vec<String> = kinds.iter().map(|token| short(&token.kind)).collect();
        assert_eq!(short, ["1", "000", "10", "30"]);
        assert_eq!(tokenize(".", &format).first().map(|t| &t.kind), None);
        Ok(())
    }

    const WORDS: &str = r#"
        [words]
        units = ["z", "ka", "kt", "u3", "u4", "u5", "u6", "u7", "u8", "u9", "u10",
            "u11", "u12", "u13", "u14", "u15", "u16", "u17", "u18", "u19"]
        tens = ["t20", "t30", "t40", "t50", "t60", "t70", "t80", "t90"]
        hundred = "hu"
        thousand = "th"
        million = "mi"
        and = "&"
        minus = "neg"
        vowels = "a"
        date_linking = ["-c", "-v"]
        [calendar]
        months = ["ja", "m2", "m3", "m4", "m5", "m6", "m7", "m8", "m9", "m10", "m11", "m12"]
        [clock]
        hour = "H"
        quarter = "Q"
        half = "F"
        to = "T"
        minute = "M"
        second = "S"
        [ordinal]
        plain = [".c", ".v"]
        formal = [".C", ".V"]
    "#;

    fn said(value: &Value) -> Result<String, toml::de::Error> {
        let numbers: Numbers = toml::from_str(WORDS)?;
        let mut data = NumberData::default();
        add_numbers(&mut data, &numbers);
        let pieces = speak(value, &data).into_iter();
        let texts = pieces.map(|piece| match piece {
            Piece::Word(text) | Piece::Written(text) | Piece::Sounds(text) => text,
            _ => String::new(),
        });
        Ok(texts.collect::<Vec<_>>().join(" "))
    }

    fn assert_said(rows: &[(Value, &str)]) -> Outcome {
        for (value, expected) in rows {
            assert_eq!(said(value)?, *expected, "{value:?}");
        }
        Ok(())
    }

    fn nth(digits: &str, form: &str) -> Result<Value, Box<dyn Error>> {
        let value = Digits::new(digits).ok_or("not digits")?;
        let (form, agreement) = (form.to_string(), Agreement::default());
        Ok(Value::ordinal(value, form, agreement))
    }

    fn at(hour: u8, minute: u8, second: Option<u8>) -> Value {
        Value::clock(hour, minute, second, None)
    }

    #[test]
    fn a_section_with_cardinals_alone_gives_no_words() -> Outcome {
        let ending_keys = ["minus =", "vowels =", "date_linking ="];
        let lines = WORDS.lines();
        let kept = lines.filter(|line| !ending_keys.iter().any(|k| line.contains(k)));
        let numbers: Numbers = toml::from_str(&kept.collect::<Vec<_>>().join("\n"))?;
        let mut data = NumberData::default();
        add_numbers(&mut data, &numbers);
        assert_eq!(data.words, NumberWords::default());
        Ok(())
    }

    const SOUNDS: &str = r#"
        [sounds]
        units = ["n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9"]
        teens = ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8", "t9"]
        tens = ["d0", "d1", "d2", "d3", "d4", "d5", "d6", "d7"]
        and = "+"
        hundred = "H"
        thousand = "K"
        million = "M"
        decimal_word = "dot"
    "#;

    #[test]
    fn pack_sounds_read_digits() -> Outcome {
        let numbers: Numbers = toml::from_str(SOUNDS)?;
        let mut data = NumberData::default();
        add_numbers(&mut data, &numbers);
        let fraction = Some(Digits::new("5").ok_or("not digits")?);
        let integer = Digits::new("1002311").ok_or("not digits")?;
        let pieces = grouped_sounds(&data.sounds, &Amount::new(false, integer, fraction));
        let word = |text: &str| Piece::Word(text.to_owned());
        let sounds = |text: &str| Piece::Sounds(text.to_owned());
        let mut expected = ["M", "n2", "K", "+n3H+", "t1"].map(sounds).to_vec();
        expected.extend([word("dot"), sounds("n5")]);
        assert_eq!(pieces, expected);
        Ok(())
    }

    #[test]
    fn pack_words_and_ordinal_endings_read_ordinals() -> Outcome {
        assert_said(&[
            (nth("1", ".c")?, "ka.v"),
            (nth("2", ".c")?, "kt.c"),
            (nth("1", ".V")?, "ka.V"),
            (nth("2", ".C")?, "kt.C"),
            (nth("1001120", ".c")?, "mi & th & hu & t20.c"),
        ])
    }

    #[test]
    fn pack_words_read_a_date_and_a_minus() -> Outcome {
        let (day, month, year) = (2, 1, None);
        let date = Value::date(day, month, year);
        let amount = Amount::new(true, Digits::new("3").ok_or("not digits")?, None);
        let agreement = Agreement::default();
        let minus = Value::cardinal(amount, agreement);
        assert_said(&[(date, "kt-c ja-v"), (minus, "neg")])
    }

    #[test]
    fn pack_words_read_times() -> Outcome {
        assert_said(&[
            (at(1, 45, None), "H kt T Q"),
            (at(1, 30, None), "H ka & F"),
            (at(1, 15, None), "H ka & Q"),
            (at(1, 2, Some(3)), "H ka & kt M & u3 S"),
        ])
    }
}
