//! Stable identifiers used by the headless tree and test tooling.

/// A stable identifier useful for tests, accessibility, and automation.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TestId(String);

impl TestId {
    /// Creates a test identifier.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the identifier text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
