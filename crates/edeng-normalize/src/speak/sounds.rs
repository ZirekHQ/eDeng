//! The `grouped-sounds` reading of the digits of a number.

use crate::{Amount, NumberSounds, Piece};

#[cfg(test)]
mod tests;

/// The most digits that are read as one number.
const LONGEST_NUMBER: usize = 14;
const PRIMARY: char = 'ˈ';
const SECONDARY: char = 'ˌ';

/// The reading of the digits of `amount` with the sound readings.
///
/// The sign is not read. The decimal mark is a [`Piece::Word`] and every other
/// piece is a [`Piece::Sounds`]. An empty sound gives no piece.
pub fn grouped_sounds(sounds: &NumberSounds, amount: &Amount) -> Vec<Piece> {
    let mut reading = Reading::new(sounds, amount.integer.as_str());
    reading.integer();
    if let Some(fraction) = &amount.fraction {
        reading.fraction(fraction.as_str());
    }
    reading.pieces.retain(|piece| !piece.text().is_empty());
    reading.pieces
}

struct Reading<'a> {
    sounds: &'a NumberSounds,
    digits: &'a str,
    pieces: Vec<Piece>,
    /// How many pieces stand before the number after its leading zeros.
    zeros: usize,
}

impl<'a> Reading<'a> {
    fn new(sounds: &'a NumberSounds, digits: &'a str) -> Self {
        Self {
            sounds,
            digits,
            pieces: Vec::new(),
            zeros: 0,
        }
    }

    fn integer(&mut self) {
        let digits = self.digits;
        let zeros = digits.len() - digits.trim_start_matches('0').len();
        if digits.len() > LONGEST_NUMBER {
            self.digit_groups(digits);
        } else if zeros > 0 && digits.len() >= 4 {
            self.push(self.fused(digits));
        } else {
            let (zeros, rest) = digits.split_at(zeros.min(digits.len().saturating_sub(1)));
            self.push(self.fused(zeros));
            self.cardinal(rest);
        }
    }

    /// Adds no piece for an empty sound, so that it is not an earlier part.
    fn push(&mut self, sounds: String) {
        if !sounds.is_empty() {
            self.pieces.push(Piece::Sounds(sounds));
        }
    }

    /// The sounds of each digit, written as one word.
    fn fused(&self, digits: &str) -> String {
        digits.bytes().map(|digit| self.digit(digit)).collect()
    }

    fn digit(&self, digit: u8) -> &'a str {
        sound(&self.sounds.units, u64::from(digit.wrapping_sub(b'0')))
    }

    /// Groups of three digits from the right, each read digit by digit.
    fn digit_groups(&mut self, digits: &str) {
        let head = digits.len() % 3;
        let (first, rest) = digits.split_at(head);
        self.push(self.fused(first));
        for start in (0..rest.len()).step_by(3) {
            let group = rest.get(start..start + 3).unwrap_or_default();
            self.push(self.fused(group));
        }
    }

    fn cardinal(&mut self, digits: &str) {
        let number = digits.bytes().fold(0, |number: u64, digit| {
            number * 10 + u64::from(digit.wrapping_sub(b'0'))
        });
        if number == 0 {
            self.push(sound(&self.sounds.units, 0).to_owned());
        }
        self.zeros = self.pieces.len();
        let groups = digits.trim_start_matches('0').len().div_ceil(3);
        for position in (0..groups).rev() {
            let scale = 1000_u64.pow(u32::try_from(position).unwrap_or_default());
            self.group(number / scale % 1000, position, groups);
        }
    }

    /// The group at `position`, counted from the right, of `groups` groups.
    fn group(&mut self, value: u64, position: usize, groups: usize) {
        let magnitude = match position {
            1 | 3 => &self.sounds.thousand,
            2 | 4 => &self.sounds.million,
            _ => "",
        };
        let after_higher = position == 2 && groups >= 4;
        match value {
            0 if after_higher => {}
            0 => return,
            1 if (1..=3).contains(&position) && !after_higher => {}
            _ => self.below_thousand(value, position == 0),
        }
        self.push(magnitude.to_owned());
    }

    fn below_thousand(&mut self, value: u64, last: bool) {
        let (hundreds, rest) = (value / 100, value % 100);
        let earlier = self.pieces.len() > self.zeros;
        if hundreds > 0 {
            self.hundreds(hundreds, earlier, rest > 0);
        } else if last && earlier {
            self.lone_and(&self.below_hundred(rest));
        }
        if rest > 0 {
            self.push(self.below_hundred(rest));
        }
    }

    fn hundreds(&mut self, hundreds: u64, earlier: bool, more: bool) {
        let and = self.sounds.and.as_str();
        let before = if earlier { and } else { "" };
        let after = if more { and } else { "" };
        let times = if hundreds > 1 { hundreds } else { u64::MAX };
        let multiplier = sound(&self.sounds.units, times);
        let hundred = &self.sounds.hundred;
        self.push([before, multiplier, hundred, after].concat());
    }

    /// The word that joins `next` to the parts before it, when it stands alone.
    fn lone_and(&mut self, next: &str) {
        let and = &self.sounds.and;
        let late = self.digits.len() > 4 && !self.starts_stressed(next);
        let marked = and.contains([PRIMARY, SECONDARY]);
        let stressed = self.first_vowel(and).filter(|_| late && !marked);
        let parts = stressed.and_then(|at| and.split_at_checked(at));
        let word = parts.map(|(onset, rest)| format!("{onset}{SECONDARY}{rest}"));
        self.push(word.unwrap_or_else(|| and.clone()));
    }

    fn starts_stressed(&self, word: &str) -> bool {
        let onset = self.first_vowel(word).and_then(|at| word.get(..at));
        onset.is_some_and(|onset| onset.ends_with(PRIMARY))
    }

    fn first_vowel(&self, word: &str) -> Option<usize> {
        let vowels = self.sounds.vowels.iter();
        vowels.filter_map(|vowel| word.find(vowel.as_str())).min()
    }

    fn below_hundred(&self, value: u64) -> String {
        let sounds = self.sounds;
        let (tens, unit) = (value / 10, value % 10);
        match tens {
            0 => sound(&sounds.units, unit).to_owned(),
            1 => sound(&sounds.teens, unit).to_owned(),
            _ if unit == 0 => sound(&sounds.tens, tens - 2).to_owned(),
            _ => {
                let unit = sound(&sounds.units, unit);
                [sound(&sounds.tens, tens - 2), &sounds.and, unit].concat()
            }
        }
    }

    fn fraction(&mut self, digits: &str) {
        let mark = self.sounds.decimal_word.clone();
        self.pieces.push(Piece::Word(mark));
        for digit in digits.bytes() {
            self.push(self.digit(digit).to_owned());
        }
    }
}

fn sound(sounds: &[String], at: u64) -> &str {
    let at = usize::try_from(at).ok();
    at.and_then(|at| sounds.get(at)).map_or("", String::as_str)
}
