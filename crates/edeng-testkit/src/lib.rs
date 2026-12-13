//! Runs the examples and golden tests of eDeng language packs.

mod accuracy;
mod examples;
mod golden;

pub use accuracy::{accuracy, dropped, Accuracy};
pub use examples::{run_examples, Failure, Report};
