//! Reads the fixture tables; the Kurmanji tests include this file by path.

use std::collections::BTreeMap;
use std::error::Error;
use std::ops::RangeInclusive;

use edeng_normalize::{Agreement, Amount, Case, Digits, Gender, Meridiem, Value};

const HEADER: &str = "input\ttype\tfields\tspoken";

#[derive(Debug)]
pub struct Row<'a> {
    pub file: &'a str,
    pub line: usize,
    pub input: &'a str,
    pub kind: &'a str,
    pub fields: &'a str,
    pub spoken: &'a str,
}

type Fields<'a> = BTreeMap<&'a str, &'a str>;
type Reader = fn(&mut Fields<'_>) -> Option<Value>;

pub const READERS: &[(&str, Reader)] = &[
    ("cardinal", cardinal),
    ("ordinal", ordinal),
    ("date", date),
    ("clock", clock),
    ("year", year),
    ("fraction", fraction),
    ("range", range),
    ("abbreviation", abbreviation),
    ("money", money),
    ("unit", unit),
    ("symbol", symbol),
];

pub fn rows<'a>(file: &'a str, table: &'a str) -> Result<Vec<Row<'a>>, Box<dyn Error>> {
    let mut lines = table.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("{file}:1: the first line is not the header").into());
    }
    let numbered = lines.zip(2..);
    numbered.map(|(text, line)| row(file, line, text)).collect()
}

fn row<'a>(file: &'a str, line: usize, text: &'a str) -> Result<Row<'a>, Box<dyn Error>> {
    let columns: Vec<_> = text.split('\t').collect();
    match *columns.as_slice() {
        [input, kind, fields, spoken] => Ok(Row {
            file,
            line,
            input,
            kind,
            fields,
            spoken,
        }),
        _ => Err(format!("{file}:{line}: a row needs four columns: {text}").into()),
    }
}

pub fn count(rows: &[Row<'_>], kind: &str) -> usize {
    rows.iter().filter(|row| row.kind == kind).count()
}

/// Returns `None` for an unknown type, a bad field or a field left over.
pub fn value_of(row: &Row<'_>) -> Option<Value> {
    let (_, read) = READERS.iter().find(|(kind, _)| *kind == row.kind)?;
    let mut fields = fields_of(row.fields)?;
    let value = read(&mut fields)?;
    fields.is_empty().then_some(value)
}

fn fields_of(text: &str) -> Option<Fields<'_>> {
    text.split_whitespace()
        .try_fold(Fields::new(), |mut fields, pair| {
            let (key, value) = pair.split_once('=')?;
            fields.insert(key, value).is_none().then_some(fields)
        })
}

fn optional<T>(
    fields: &mut Fields<'_>,
    key: &str,
    parse: fn(&str) -> Option<T>,
) -> Option<Option<T>> {
    match fields.remove(key) {
        None => Some(None),
        Some(text) => parse(text).map(Some),
    }
}

fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.parse().ok()
}

fn digits(fields: &mut Fields<'_>, key: &str) -> Option<Digits> {
    Digits::new(fields.remove(key)?)
}

fn amount(fields: &mut Fields<'_>) -> Option<Amount> {
    let negative = optional(fields, "negative", number)?.unwrap_or(false);
    let integer = digits(fields, "integer")?;
    let fraction = optional(fields, "fraction", Digits::new)?;
    Some(Amount::new(negative, integer, fraction))
}

fn decimal(text: &str) -> Option<Amount> {
    let unsigned = text.strip_prefix('-');
    let negative = unsigned.is_some();
    let mut parts = unsigned.unwrap_or(text).splitn(2, '.');
    let integer = Digits::new(parts.next()?)?;
    let fraction = match parts.next() {
        Some(part) => Some(Digits::new(part)?),
        None => None,
    };
    Some(Amount::new(negative, integer, fraction))
}

fn gender(text: &str) -> Option<Gender> {
    match text {
        "masculine" => Some(Gender::Masculine),
        "feminine" => Some(Gender::Feminine),
        _ => None,
    }
}

fn case(text: &str) -> Option<Case> {
    match text {
        "nominative" => Some(Case::Nominative),
        "accusative" => Some(Case::Accusative),
        "genitive" => Some(Case::Genitive),
        _ => None,
    }
}

fn meridiem(text: &str) -> Option<Meridiem> {
    match text {
        "am" => Some(Meridiem::Am),
        "pm" => Some(Meridiem::Pm),
        _ => None,
    }
}

fn agreement(fields: &mut Fields<'_>) -> Option<Agreement> {
    let gender = optional(fields, "gender", gender)?;
    let case = optional(fields, "case", case)?;
    Some(Agreement::new(gender, case))
}

fn cardinal(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::cardinal(amount(fields)?, agreement(fields)?))
}

fn ordinal(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::ordinal(
        digits(fields, "value")?,
        fields.remove("form")?,
        agreement(fields)?,
    ))
}

fn within(range: RangeInclusive<u8>, text: &str) -> Option<u8> {
    number(text).filter(|value| range.contains(value))
}

fn sixtieth(text: &str) -> Option<u8> {
    within(0..=59, text)
}

fn date(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::date(
        within(1..=31, fields.remove("day")?)?,
        within(1..=12, fields.remove("month")?)?,
        optional(fields, "year", number)?,
    ))
}

fn clock(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::clock(
        within(0..=23, fields.remove("hour")?)?,
        sixtieth(fields.remove("minute")?)?,
        optional(fields, "second", sixtieth)?,
        optional(fields, "period", meridiem)?,
    ))
}

fn year(fields: &mut Fields<'_>) -> Option<Value> {
    digits(fields, "value").map(Value::year)
}

fn fraction(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::fraction(
        digits(fields, "numerator")?,
        digits(fields, "denominator")?,
    ))
}

fn range(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::range(
        decimal(fields.remove("from")?)?,
        decimal(fields.remove("to")?)?,
    ))
}

fn abbreviation(fields: &mut Fields<'_>) -> Option<Value> {
    fields.remove("text").map(Value::abbreviation)
}

fn money(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::money(amount(fields)?, fields.remove("currency")?))
}

fn unit(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::unit(amount(fields)?, fields.remove("unit")?))
}

fn symbol(fields: &mut Fields<'_>) -> Option<Value> {
    Some(Value::symbol(number(fields.remove("symbol")?)?))
}
