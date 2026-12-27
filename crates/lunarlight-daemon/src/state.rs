//! What a manager says of a program it keeps.

/// What a manager said of a program, each part where it said it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    /// Whether the program runs.
    pub running: Option<bool>,
    /// Whether it is started again with the machine or the sign-in.
    pub starts: Option<bool>,
    /// The status it ended with last.
    pub last_exit: Option<i64>,
    /// The definition the manager reads, by its path.
    pub place: Option<String>,
}
