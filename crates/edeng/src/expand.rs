//! Money, units, titles and fixed symbols, as the pack lists them.

use edeng_normalize::{Amount, Digits, NumberData, Value};
use unicode_normalization::UnicodeNormalization;

use crate::spoken::speaks;
use crate::token::{tokenize, Token, TokenFormat, TokenKind};
use crate::visible::{is_invisible, Visible};
use crate::{Break, Span};

/// The tokens of `line` as the engine reads them.
pub(crate) fn listen<'a>(line: &'a str, format: &TokenFormat) -> Vec<Token<'a>> {
    let tokens = signs(line, tokenize(line, format), &format.numbers);
    let tokens = crate::english::split_endings(tokens, &format.numbers);
    let mut tokens = expand(tokens, &format.numbers);
    crate::english::revise(&mut tokens, line, &format.numbers);
    let tokens = crate::english::endings(tokens, line, &format.numbers);
    heard(silence(tokens, &format.numbers))
}

/// Drops the full stop of each title that is read as its word.
fn silence<'a>(mut tokens: Vec<Token<'a>>, data: &NumberData) -> Vec<Token<'a>> {
    if !speaks(data) {
        return tokens;
    }
    for token in &mut tokens {
        match &mut token.kind {
            TokenKind::Title { word, stop, .. } if !word.is_empty() => *stop = None,
            _ => {}
        }
    }
    tokens
}

/// The written form that the unit and title lists are looked up with.
pub(crate) fn key(written: &str) -> String {
    let visible = written.chars().filter(|c| !is_invisible(*c));
    visible.nfc().collect()
}

/// `tokens` with the currency signs and fixed symbols that stand between them.
fn signs<'a>(line: &str, tokens: Vec<Token<'a>>, data: &NumberData) -> Vec<Token<'a>> {
    crate::steps::add(line.len());
    let mut out = Vec::with_capacity(tokens.len());
    let mut at = 0;
    for token in tokens {
        between(line, Span::new(at, token.span.start), data, &mut out);
        at = token.span.end;
        out.push(token);
    }
    between(line, Span::new(at, line.len()), data, &mut out);
    out
}

fn between(line: &str, gap: Span, data: &NumberData, out: &mut Vec<Token<'_>>) {
    let visible = Visible::new(line.get(gap.start..gap.end).unwrap_or_default());
    let mut rest = &*visible.text;
    while let Some(c) = rest.chars().next() {
        let found = symbol(rest, data);
        let len = found.as_ref().map_or(c.len_utf8(), |(_, len)| *len);
        let start = visible.text.len() - rest.len();
        let inner = visible.original(Span::new(start, start + len));
        let span = Span::new(gap.start + inner.start, gap.start + inner.end);
        out.extend(found.map(|(kind, _)| Token { kind, span }));
        rest = rest.get(len..).unwrap_or_default();
    }
}

/// The byte length of `sign` without its invisible characters, if that is not
/// empty and `text` starts with it. `text` holds no invisible characters.
fn met(text: &str, sign: &str) -> Option<usize> {
    let sign = Visible::new(sign).text;
    (!sign.is_empty() && text.starts_with(&*sign)).then_some(sign.len())
}

/// The longest listed sign at the start of `text`, and its byte length there.
/// A currency sign whose code has no word is skipped.
fn symbol<'a>(text: &str, data: &NumberData) -> Option<(TokenKind<'a>, usize)> {
    let signs = data.signs.iter();
    let currencies = signs.filter_map(|(sign, code)| {
        let len = met(text, sign)?;
        let kind = TokenKind::Currency {
            word: data.currencies.get(code)?.clone(),
            code: code.clone(),
            minor: data.minor.get(code).cloned(),
            hundredth: false,
        };
        Some((kind, len))
    });
    let fixed = data.fixed.iter().filter_map(|sign| {
        let len = met(text, sign)?;
        Some((TokenKind::Fixed(sign.clone()), len))
    });
    currencies.chain(fixed).max_by_key(|(_, len)| *len)
}

/// Names the units and titles of `tokens` and puts each currency sign after the
/// amount it belongs to. A sign between an amount and a two-digit amount is read
/// with the hundredths of its currency, as in `5€50`.
pub(crate) fn expand<'a>(tokens: Vec<Token<'a>>, data: &NumberData) -> Vec<Token<'a>> {
    minors(money(absorb(named(tokens, data))))
}

/// Reads each whole amount, sign and two-digit amount that touch one another,
/// as in `5€50`, as the amount, the currency word, the other amount and the
/// word for one hundredth, when the currency has that word.
fn minors(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut at = 0;
    while let Some(window) = tokens.get(at..).filter(|window| !window.is_empty()) {
        let split = cents(window);
        at += split.as_ref().map_or(1, |_| 3);
        match split {
            Some(split) => out.extend(split),
            None => out.extend(window.first().cloned()),
        }
    }
    out
}

/// Splits `[amount, two-digit amount, sign]`, as `money` orders them, into the
/// amount, the currency word, the two-digit amount and the hundredths word.
/// Returns `None` when the sign has no `minor` word or the window does not
/// match.
fn cents<'a>(window: &[Token<'a>]) -> Option<[Token<'a>; 4]> {
    let [whole, hundredths, sign, after @ ..] = window else {
        return None;
    };
    let TokenKind::Currency {
        word,
        code,
        minor: Some(minor),
        ..
    } = &sign.kind
    else {
        return None;
    };
    if !stands_between([whole, sign, hundredths], after.first()) {
        return None;
    }
    let sign_token = |word: &String, hundredth: bool| Token {
        kind: TokenKind::Currency {
            word: word.clone(),
            code: code.clone(),
            minor: None,
            hundredth,
        },
        span: sign.span,
    };
    let kind = hundredths_of(hundredths)?;
    let hundredths = Token {
        kind,
        span: hundredths.span,
    };
    Some([
        whole.clone(),
        sign_token(word, false),
        hundredths,
        sign_token(minor, true),
    ])
}

/// Whether the sign touches both amounts, the first has no fraction, and no
/// other sign follows.
fn stands_between([whole, sign, hundredths]: [&Token<'_>; 3], next: Option<&Token<'_>>) -> bool {
    let touching = whole.span.end == sign.span.start && sign.span.end == hundredths.span.start;
    let signed = matches!(next.map(|t| &t.kind), Some(TokenKind::Currency { .. }));
    touching && !signed && is_whole(whole)
}

/// Whether the token is an amount without a fraction.
fn is_whole(token: &Token<'_>) -> bool {
    matches!(&token.kind, TokenKind::Value(Value::Cardinal { amount, .. }) if amount.fraction.is_none())
}

/// Returns a two-digit amount without a fraction as a cardinal below 100, or
/// `None` for any other token.
fn hundredths_of(token: &Token<'_>) -> Option<TokenKind<'static>> {
    let TokenKind::Value(Value::Cardinal {
        amount, agreement, ..
    }) = &token.kind
    else {
        return None;
    };
    let digits = amount.integer.as_str();
    if digits.len() != 2 || amount.fraction.is_some() {
        return None;
    }
    let digits = Digits::new(digits.strip_prefix('0').unwrap_or(digits))?;
    let amount = Amount::new(false, digits, None);
    Some(TokenKind::Value(Value::cardinal(amount, *agreement)))
}

/// Whether the token is an amount: a number that is not a time or a date.
pub(crate) fn is_amount(token: Option<&Token<'_>>) -> bool {
    token.is_some_and(|t| {
        matches!(
            t.kind,
            TokenKind::Value(Value::Cardinal { .. } | Value::Range { .. } | Value::Fraction { .. })
        )
    })
}

fn named<'a>(tokens: Vec<Token<'a>>, data: &NumberData) -> Vec<Token<'a>> {
    let mut out: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
    for Token { kind, span } in tokens {
        let kind = match kind {
            TokenKind::Word(written) => name(written, is_amount(out.last()), data),
            other => other,
        };
        out.push(Token { kind, span });
    }
    out
}

/// A word as a unit, if it follows an amount, else as a title, else as it is.
fn name<'a>(written: &'a str, after_amount: bool, data: &NumberData) -> TokenKind<'a> {
    let key = key(written);
    let unit = data.units.get(&key).filter(|_| after_amount).cloned();
    let unit = unit.map(|word| TokenKind::Unit { written, word });
    let stop = None;
    let title = |word| TokenKind::Title {
        written,
        word,
        stop,
    };
    let titled = || data.titles.get(&key).cloned().map(title);
    unit.or_else(titled).unwrap_or(TokenKind::Word(written))
}

/// Gives each title the full stop that touches it, if more tokens follow. A
/// title of several words that has no full stop stays the word as written.
fn absorb(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let mut out: Vec<Token<'_>> = Vec::with_capacity(tokens.len());
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        let token = unstopped(token, tokens.peek());
        let absorbed = tokens.peek().is_some() && touching_stop(&token, out.last());
        match out.last_mut().map(|last| &mut last.kind) {
            Some(TokenKind::Title { stop, .. }) if absorbed => *stop = Some(token.span),
            _ => out.push(token),
        }
    }
    out
}

/// `token`, or its written word if it is a title of several words and `next`
/// is not its full stop.
fn unstopped<'a>(token: Token<'a>, next: Option<&Token<'a>>) -> Token<'a> {
    let TokenKind::Title { written, word, .. } = &token.kind else {
        return token;
    };
    let stopped = next.is_some_and(|next| touching_stop(next, Some(&token)));
    if stopped || !word.contains(char::is_whitespace) {
        return token;
    }
    let kind = TokenKind::Word(written);
    Token { kind, ..token }
}

/// Whether `token` is a full stop with no gap after `last`.
fn touching_stop(token: &Token<'_>, last: Option<&Token<'_>>) -> bool {
    token.kind == TokenKind::Boundary(Break::FullStop)
        && last.is_some_and(|last| last.span.end == token.span.start)
}

/// A sign that touches the amount before it, and no amount that touches it
/// after it, stays there. Any other sign that stands before an amount, with at most a minus
/// token between them, moves after it. Every other sign stays where it is.
fn money(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut held = Vec::new();
    let mut tokens = tokens.into_iter().peekable();
    let mut amount_end = None;
    while let Some(token) = tokens.next() {
        let stays = trails(&token, amount_end, tokens.peek());
        amount_end = is_amount(Some(&token)).then_some(token.span.end);
        let mixed = !held.is_empty() && starts_mixed(&token, tokens.peek());
        if mixed {
            out.extend(held.drain(1..));
        }
        match stays || mixed {
            true => out.push(token),
            false => place(token, &mut out, &mut held),
        }
    }
    out.append(&mut held);
    out
}

/// Whether `token` is the whole number of a mixed number, as in `1 1/2`.
fn starts_mixed(token: &Token<'_>, next: Option<&Token<'_>>) -> bool {
    let whole = matches!(token.kind, TokenKind::Value(Value::Cardinal { .. }));
    whole && next.is_some_and(|n| matches!(n.kind, TokenKind::Value(Value::Fraction { .. })))
}

/// Whether `token` is a currency sign that touches the amount ending at
/// `amount_end` and no amount that follows it without a gap.
fn trails(token: &Token<'_>, amount_end: Option<usize>, next: Option<&Token<'_>>) -> bool {
    let leads = next.is_some_and(|n| n.span.start == token.span.end && is_amount(Some(n)));
    matches!(token.kind, TokenKind::Currency { .. })
        && amount_end == Some(token.span.start)
        && !leads
}

/// Adds `token` to `out`. `held` is empty, or a sign and the minus tokens
/// after it that may still stand between it and its amount.
fn place<'a>(token: Token<'a>, out: &mut Vec<Token<'a>>, held: &mut Vec<Token<'a>>) {
    match token.kind {
        TokenKind::Currency { .. } => {
            out.append(held);
            held.push(token);
        }
        TokenKind::Minus if !held.is_empty() => held.push(token),
        _ if is_amount(Some(&token)) => place_amount(token, out, held),
        _ => {
            out.append(held);
            out.push(token);
        }
    }
}

/// Puts the first held sign after the amount and the other ones before it.
fn place_amount<'a>(token: Token<'a>, out: &mut Vec<Token<'a>>, held: &mut Vec<Token<'a>>) {
    let mut signed = held.drain(..);
    let sign = signed.next();
    out.extend(signed);
    out.push(token);
    out.extend(sign);
}

/// Puts back each full stop that a title still holds, so that a title read as
/// written pauses like any word.
fn heard(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let mut out = Vec::with_capacity(tokens.len());
    for mut token in tokens {
        let stop = match &mut token.kind {
            TokenKind::Title { stop, .. } => stop.take(),
            _ => None,
        };
        out.push(token);
        let kind = TokenKind::Boundary(Break::FullStop);
        out.extend(stop.map(|span| Token { kind, span }));
    }
    out
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use edeng_testkit::check_linear;

    use super::{expand, heard, listen, signs};
    use crate::load::format::Numbers;
    use crate::load::Tokens;
    use crate::token::{tokenize, Token, TokenFormat, TokenKind};
    use crate::{Break, Span};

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
        brackets = "()"
        minus = "−"
        hyphen_minus = "-"
        minus_after = "("
        lowercase_continues = true
        camel_split = true
    "#;

    const NUMBERS: &str = r#"
        [format]
        group = "."
        decimal = ","
        [units]
        km = "kilo"
        QQ = "lira"
        [currencies]
        EUR = { sign = "€", word = "eu", minor = "ce" }
        TRY = { sign = "₺", word = "li" }
        [titles]
        Zz = "zed"
        [fixed]
        "%" = "a"
        "**" = "a"
        "$" = "a"
        "/" = "a"
    "#;

    fn format() -> Result<TokenFormat, toml::de::Error> {
        let tokens: Tokens = toml::from_str(TOKENS)?;
        let numbers: Numbers = toml::from_str(NUMBERS)?;
        Ok(TokenFormat::new(Some(&tokens), None).with_numbers(Some(&numbers)))
    }

    fn expanded<'a>(line: &'a str, format: &TokenFormat) -> Vec<Token<'a>> {
        let tokens = signs(line, tokenize(line, format), &format.numbers);
        expand(tokens, &format.numbers)
    }

    fn short(line: &str, token: &Token<'_>) -> String {
        let written = line.get(token.span.start..token.span.end);
        let written = written.unwrap_or_default();
        match &token.kind {
            TokenKind::Word(word) => format!("w:{word}"),
            TokenKind::Value(_) => written.to_string(),
            TokenKind::Currency { word, .. } => format!("c:{word}"),
            TokenKind::Fixed(symbol) => format!("f:{symbol}"),
            TokenKind::Unit { word, .. } => format!("u:{word}"),
            other => named(other),
        }
    }

    fn named(kind: &TokenKind<'_>) -> String {
        match kind {
            TokenKind::Title { word, stop, .. } => {
                format!("t:{word}{}", stop.map_or("", |_| "."))
            }
            TokenKind::Boundary(brk) => format!("{brk:?}"),
            TokenKind::Minus => "minus".to_string(),
            _ => "other".to_string(),
        }
    }

    fn assert_expanded(rows: &[(&str, &str)]) -> Outcome {
        let format = format()?;
        for (line, expected) in rows {
            let tokens = expanded(line, &format);
            let read: Vec<String> = tokens.iter().map(|token| short(line, token)).collect();
            assert_eq!(read.join(" "), *expected, "{line:?}");
        }
        Ok(())
    }

    #[test]
    fn currency_follows_its_amount_wherever_the_sign_sits() -> Outcome {
        assert_expanded(&[
            ("€5", "5 c:eu"),
            ("5 €", "5 c:eu"),
            ("5€", "5 c:eu"),
            ("€ 5 ab", "5 c:eu w:ab"),
            ("₺5 €6", "5 c:li 6 c:eu"),
        ])
    }

    #[test]
    fn a_sign_that_touches_only_the_amount_before_it_stays_there() -> Outcome {
        assert_expanded(&[
            ("5€ 10€", "5 c:eu 10 c:eu"),
            ("5€ 6", "5 c:eu 6"),
            ("10€ 5", "10 c:eu 5"),
            ("€5€ 6", "5 c:eu c:eu 6"),
            ("5€€ 6", "5 c:eu 6 c:eu"),
            ("5€-6", "5 c:eu minus 6"),
            ("5€-10€", "5 c:eu minus 10 c:eu"),
            ("5€ ₺6", "5 c:eu 6 c:li"),
            ("5\u{200b}€ 6", "5\u{200b} c:eu 6"),
            ("5€\u{200b}6", "5 6 c:eu"),
        ])
    }

    #[test]
    fn a_sign_before_a_number_belongs_to_that_number() -> Outcome {
        assert_expanded(&[
            ("10 €5", "10 5 c:eu"),
            ("5 € 10", "5 10 c:eu"),
            ("5€6", "5 6 c:eu"),
            ("5 €-6", "5 minus 6 c:eu"),
            ("€5 €", "5 c:eu c:eu"),
            ("5€€", "5 c:eu c:eu"),
            ("€€5", "c:eu 5 c:eu"),
            ("5 € ₺ 6", "5 c:eu 6 c:li"),
            ("10 € 5 € 6", "10 5 c:eu 6 c:eu"),
        ])
    }

    #[test]
    fn a_sign_between_two_digits_and_two_more_reads_the_hundredths() -> Outcome {
        assert_expanded(&[
            ("5€50", "5 c:eu 50 c:ce"),
            ("5€05", "5 c:eu 05 c:ce"),
            ("10€99 ab", "10 c:eu 99 c:ce w:ab"),
            ("5€\u{200b}50", "5 c:eu 50 c:ce"),
        ])
    }

    #[test]
    fn a_sign_keeps_the_amount_after_it_unless_two_digits_follow_it() -> Outcome {
        assert_expanded(&[
            ("5€5", "5 5 c:eu"),
            ("5€500", "5 500 c:eu"),
            ("5€50,5", "5 50,5 c:eu"),
            ("5€50€", "5 50 c:eu c:eu"),
            ("5€ 50", "5 c:eu 50"),
            ("5 €50", "5 50 c:eu"),
            ("5,5€50", "5,5 50 c:eu"),
            ("5₺50", "5 50 c:li"),
        ])
    }

    #[test]
    fn a_sign_reaches_its_number_over_marks_that_are_not_heard() -> Outcome {
        assert_expanded(&[
            ("€ - 5", "5 c:eu"),
            ("€--5", "5 c:eu"),
            ("€ (5)", "5 c:eu"),
            ("€ * 5", "5 c:eu"),
            ("€ 😀 5", "5 c:eu"),
            ("€,5", "5 c:eu"),
            ("€ 007", "007 c:eu"),
            ("€, 5", "c:eu Comma 5"),
            ("€ – 5", "c:eu Comma 5"),
            ("€ %5", "c:eu f:% 5"),
            ("€ 14:30", "c:eu 14:30"),
        ])
    }

    #[test]
    fn a_sign_does_not_reach_its_number_over_unread_text() -> Outcome {
        let (line, format) = ("€ ab 5", format()?);
        let mut tokens = signs(line, tokenize(line, &format), &format.numbers);
        tokens.get_mut(1).ok_or("word")?.kind = TokenKind::Unread;
        let tokens = expand(tokens, &format.numbers);
        let read: Vec<String> = tokens.iter().map(|token| short(line, token)).collect();
        assert_eq!(read.join(" "), "c:eu other 5");
        Ok(())
    }

    #[test]
    fn a_hyphen_after_a_fixed_symbol_is_not_a_minus() -> Outcome {
        assert_expanded(&[("$-10", "f:$ 10"), ("%-5", "f:% 5"), ("/-5", "f:/ 5")])
    }

    #[test]
    fn a_sign_minus_and_amount_read_minus_amount_currency() -> Outcome {
        assert_expanded(&[
            ("€-5", "minus 5 c:eu"),
            ("-€5", "minus 5 c:eu"),
            ("−€5", "minus 5 c:eu"),
        ])
    }

    #[test]
    fn a_sign_with_no_number_is_read_alone() -> Outcome {
        assert_expanded(&[
            ("€", "c:eu"),
            ("€ ab", "c:eu w:ab"),
            ("€€ ab €", "c:eu c:eu w:ab c:eu"),
            ("€. 5", "c:eu FullStop 5"),
        ])
    }

    #[test]
    fn an_invisible_character_does_not_split_a_symbol() -> Outcome {
        assert_expanded(&[("*\u{200b}*", "f:**"), ("*\u{200b}* 5", "f:** 5")])
    }

    #[test]
    fn fixed_symbols_stay_in_place() -> Outcome {
        assert_expanded(&[("ab $10 ab 50% 1/2", "w:ab f:$ 10 w:ab 50 f:% 1 f:/ 2")])
    }

    #[test]
    fn a_unit_word_directly_after_a_number_is_the_unit() -> Outcome {
        assert_expanded(&[
            ("5 km", "5 u:kilo"),
            ("5km.", "5 u:kilo FullStop"),
            ("5 QQ", "5 u:lira"),
            ("5 k\u{200b}m", "5 u:kilo"),
            ("km", "w:km"),
            ("5 ab km", "5 w:ab w:km"),
            ("5, km", "5 Comma w:km"),
            ("5 hwd", "5 w:hwd"),
        ])
    }

    #[test]
    fn a_title_absorbs_every_full_stop_that_touches_it() -> Outcome {
        assert_expanded(&[
            ("Zz.. Ab", "t:zed. w:Ab"),
            ("Zz..", "t:zed FullStop"),
            ("Zz. . Ab", "t:zed. FullStop w:Ab"),
            ("Zz,. Ab", "t:zed FullStop w:Ab"),
        ])
    }

    #[test]
    fn a_title_absorbs_its_full_stop_only_before_more_text() -> Outcome {
        assert_expanded(&[
            ("Zz. Ab", "t:zed. w:Ab"),
            ("Zz Ab", "t:zed w:Ab"),
            ("Zz.", "t:zed FullStop"),
            ("Zz... Ab", "t:zed Ellipsis w:Ab"),
            ("Zz . Ab", "t:zed FullStop w:Ab"),
        ])
    }

    #[test]
    fn the_engine_hears_an_absorbed_full_stop_where_it_was_written() -> Outcome {
        let format = format()?;
        let heard = heard(expanded("Zz. Ab", &format));
        let stop = heard.get(1).ok_or("stop")?;
        assert_eq!(stop.kind, TokenKind::Boundary(Break::FullStop));
        assert_eq!(stop.span, Span::new(2, 3));
        assert_eq!(heard.len(), 3);
        Ok(())
    }

    #[test]
    fn long_runs_of_signs_titles_and_units_are_read_in_linear_time() -> Outcome {
        let format = format()?;
        for unit in ["€", "€-", "$%/", "Zz. ", "5 km ", "€5", "€ "] {
            let line = |size| (size, unit.repeat(size));
            let read = |(size, line): &(usize, String)| {
                assert!(listen(line, &format).len() >= *size, "{unit:?}");
            };
            check_linear(16_000, line, read).map_err(|error| format!("{unit:?}: {error}"))?;
        }
        Ok(())
    }
}
