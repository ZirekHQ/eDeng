//! Runs the examples and golden tests of eDeng language packs, and checks that work is linear.

mod accuracy;
mod examples;
mod golden;
mod linear;
mod words;

pub use accuracy::{accuracy, dropped, Accuracy};
pub use examples::{run_examples, Failure, Report};
pub use linear::{check_linear, Superlinear};
pub use words::{conditional, optional_list, rows};
