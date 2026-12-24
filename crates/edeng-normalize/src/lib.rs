//! Number types and number reading for eDeng.

mod data;
mod digits;
mod plural;
mod speak;
mod value;

pub use data::{British, Endings, English, NumberData, NumberSounds, NumberWords};
pub use digits::Digits;
pub use plural::{PluralCategory, PluralRule};
pub use speak::{grouped_sounds, is_year, speak, Piece};
pub use value::{Agreement, Amount, Case, Gender, Meridiem, Value};
