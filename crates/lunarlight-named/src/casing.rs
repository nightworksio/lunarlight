//! A name split into its words, and the words joined again in a case.

#[cfg(test)]
mod tests;

/// The words of `text`, each as it is written there.
///
/// A word is a run of ASCII letters and digits. Every other character,
/// beyond ASCII among them, parts two words and belongs to neither: the
/// names of one language are not the names of another beyond ASCII (Rust
/// asks for NFC, Python reads NFKC, PHP takes any byte above 127), and a
/// name from a stranger's description may hold a letter that looks like
/// another. A caller who must keep such a name maps it to ASCII first,
/// which is a choice of its language.
///
/// Within a run a word starts at an upper-case letter that follows a
/// lower-case one (`userId`), or that follows an upper-case letter or a
/// digit and comes before a lower-case one (`HTTPServer`, `Int32Array`).
/// A digit carries on the word it follows (`utf8`, `HTTP2`), and digits
/// at the start of a word stay with the letters after them (`2fa`, `2FA`).
/// So an upper-case letter after a digit carries on its word unless a
/// lower-case one follows it (`Vector3D`, but `Int32Array`). A word that mixes cases as a brand does,
/// `OAuth` or `IPv4`, is split where its case changes, since no rule
/// without a dictionary of them can tell it from two words.
///
/// ```
/// use lunarlight_named::words;
///
/// assert_eq!(words("XMLHttpRequest"), ["XML", "Http", "Request"]);
/// assert_eq!(words("getHTTP2Response"), ["get", "HTTP2", "Response"]);
/// assert_eq!(words("user-id 2fa"), ["user", "id", "2fa"]);
/// ```
#[must_use]
pub fn words(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut start = None;
    let mut previous = 0_u8;
    for (at, &byte) in bytes.iter().enumerate() {
        if !byte.is_ascii_alphanumeric() {
            // Each word starts and ends beside ASCII, so the slice is
            // always there; `extend` takes it without a branch for none.
            if let Some(from) = start.take() {
                found.extend(text.get(from..at));
            }
        } else if let Some(from) = start {
            let next = bytes.get(at.saturating_add(1)).copied();
            if starts_word(previous, byte, next) {
                found.extend(text.get(from..at));
                start = Some(at);
            }
        } else {
            start = Some(at);
        }
        previous = byte;
    }
    if let Some(from) = start {
        found.extend(text.get(from..));
    }
    found
}

/// Whether `byte`, which follows `before` in a run of letters and digits
/// and comes before `next`, starts a word of its own.
fn starts_word(before: u8, byte: u8, next: Option<u8>) -> bool {
    byte.is_ascii_uppercase()
        && (before.is_ascii_lowercase()
            || ((before.is_ascii_uppercase() || before.is_ascii_digit())
                && next.is_some_and(|next| next.is_ascii_lowercase())))
}

/// How the words of a name are joined.
///
/// Each joins the words [`words`] finds, so a name in any case is written
/// in any other the same way in every language. Upper and lower case are
/// those of ASCII, which is all a word holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Casing {
    /// `user_id`: lower case, joined by `_`.
    Snake,
    /// `USER_ID`: upper case, joined by `_`.
    ScreamingSnake,
    /// `user-id`: lower case, joined by `-`. Few languages take it as a
    /// name of code; it is for files, packages and addresses.
    Kebab,
    /// `userId`: the first word in lower case, each after it with its
    /// first letter in upper case.
    Camel,
    /// `UserId`: each word with its first letter in upper case and the
    /// rest in lower case, an acronym among them (`HttpServer`), as Rust's
    /// API guidelines and most TypeScript and PHP write one.
    Pascal,
}

// `Casing::named`, the value whose name is the one asked for.
crate::named!(Casing);

impl Casing {
    /// Every casing, in the order of their names.
    pub const ALL: [Self; 5] = [
        Self::Camel,
        Self::Kebab,
        Self::Pascal,
        Self::ScreamingSnake,
        Self::Snake,
    ];

    /// The casing's name, as the vectors and a configuration write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Snake => "snake",
            Self::ScreamingSnake => "screaming_snake",
            Self::Kebab => "kebab",
            Self::Camel => "camel",
            Self::Pascal => "pascal",
        }
    }

    /// `text` in this casing: its [`words`], joined.
    ///
    /// In camel and Pascal case nothing parts the words but the case of a
    /// letter, so a word that starts with a digit runs into the one before
    /// it (`user`, `2fa` is `user2fa`), and a word of one letter into an
    /// upper-case neighbour (`x`, `y` is `XY` in Pascal case). Where a word
    /// ends in a digit and the next starts with one, `_` stands between
    /// them, so that `v1.2` is `v1_2` and not the number `v12`.
    ///
    /// ```
    /// use lunarlight_named::Casing;
    ///
    /// assert_eq!(Casing::Snake.of("HTTPServer"), "http_server");
    /// assert_eq!(Casing::Camel.of("user_id"), "userId");
    /// assert_eq!(Casing::Pascal.of("v1.2 beta"), "V1_2Beta");
    /// ```
    #[must_use]
    pub fn of(self, text: &str) -> String {
        let mut cased = String::with_capacity(text.len());
        let mut before: Option<&str> = None;
        for word in words(text) {
            if let Some(before) = before {
                cased.push_str(self.between(before, word));
            }
            let capital = match self {
                Self::Snake | Self::Kebab => false,
                Self::ScreamingSnake | Self::Pascal => true,
                Self::Camel => before.is_some(),
            };
            // A word is never empty, so its first letter is always there.
            for (at, letter) in word.chars().enumerate() {
                let upper = if at == 0 {
                    capital
                } else {
                    self == Self::ScreamingSnake
                };
                cased.push(if upper {
                    letter.to_ascii_uppercase()
                } else {
                    letter.to_ascii_lowercase()
                });
            }
            before = Some(word);
        }
        cased
    }

    /// What stands between the word `before` and the word `after`: the
    /// mark of the casing, and in camel and Pascal case nothing, or `_`
    /// where `before` ends in a digit and `after` starts with one.
    ///
    /// A caller that adds a word to a name that is cased joins it by this,
    /// as a number is joined to a name that is taken.
    ///
    /// ```
    /// use lunarlight_named::Casing;
    ///
    /// assert_eq!(Casing::Snake.between("user_id", "2"), "_");
    /// assert_eq!(Casing::Pascal.between("UserId", "2"), "");
    /// assert_eq!(Casing::Pascal.between("V1", "2"), "_");
    /// ```
    #[must_use]
    pub fn between(self, before: &str, after: &str) -> &'static str {
        let digits = before.ends_with(|c: char| c.is_ascii_digit())
            && after.starts_with(|c: char| c.is_ascii_digit());
        match self {
            Self::Snake | Self::ScreamingSnake => "_",
            Self::Kebab => "-",
            Self::Camel | Self::Pascal if digits => "_",
            Self::Camel | Self::Pascal => "",
        }
    }
}
