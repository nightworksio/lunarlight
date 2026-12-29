//! Whether a path that begins as a text does could match a glob.

use super::{Glob, Token, stays_below};

impl Glob {
    /// Whether some path that begins with `beginning` could match, that
    /// text itself among them: what is left to write may still bring it
    /// there. A walk of a directory asks it of each directory with a `/`
    /// after it, and passes over one that leads to no path the glob
    /// matches; and a caller that knows a name and not yet its version asks
    /// it of `name@`.
    ///
    /// It takes the time a match takes. It judges by what the glob's
    /// wildcards and classes take, and errs towards saying that one could:
    /// a named slot is a `*`, whatever a predicate would refuse and however
    /// long its text, and so is a word, whatever follows it. A
    /// [`confined`](super::Options::confined) glob matches nothing that
    /// begins outside its root: with `/`, a `\`, a drive, or a segment
    /// `..` with a `/` after it, as a `..` that ends the text may yet be the
    /// beginning of a name.
    ///
    /// ```
    /// use lunarlight_glob::Glob;
    ///
    /// let rust = Glob::new("src/**/*.rs")?;
    /// assert!(rust.could_match("src/glob/"));
    /// assert!(!rust.could_match("tests/"));
    /// assert!(rust.could_match("src/lib.rs"));
    /// # Ok::<(), lunarlight_glob::Error>(())
    /// ```
    #[must_use]
    pub fn could_match(&self, beginning: &str) -> bool {
        if self.confined && left(beginning) {
            return false;
        }
        // No path goes past a class that takes no character at all, such as
        // `[z-a]`, and nothing leaps over a class, so a glob that holds one
        // matches nothing, whatever a path begins with.
        !self.tokens.iter().any(|token| self.takes_none(*token))
            && self.reached(beginning).contains(&true)
    }

    /// Whether `token` is a class that takes no character.
    fn takes_none(&self, token: Token) -> bool {
        let Token::Class(at) = token else {
            return false;
        };
        self.classes
            .get(at)
            .is_some_and(|class| class.set(self.segments).is_empty())
    }
}

/// Whether every path that begins with `beginning` leaves its root. Its
/// last segment is not whole yet, so the dots it ends with say nothing, as
/// `..` may be the beginning of `..a`; all else a path leaves by is there
/// whatever is written after it.
fn left(beginning: &str) -> bool {
    stays_below(beginning.trim_end_matches('.')).is_err()
}

#[cfg(test)]
mod tests;
