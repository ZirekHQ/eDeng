/// A non-empty string of ASCII digits. Leading zeros are kept.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Digits(String);

impl Digits {
    /// Returns `None` if `s` is empty or holds anything but ASCII digits.
    pub fn new(s: &str) -> Option<Self> {
        let valid = !s.is_empty() && s.bytes().all(|byte| byte.is_ascii_digit());
        valid.then(|| Self(s.to_owned()))
    }

    /// The digits as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
