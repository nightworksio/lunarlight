//! Keys whose value is removed whatever it looks like.

/// Keys whose value is a credential.
const CREDENTIALS: &[&str] = &[
    "authorization",
    "proxy_authorization",
    "cookie",
    "set_cookie",
    "x_api_key",
    "api_key",
    "x_auth_token",
    "auth_token",
    "bearer_token",
    "token",
    "access_token",
    "refresh_token",
    "id_token",
    "session_token",
    "password",
    "passwd",
    "passphrase",
    "secret",
    "client_secret",
    "webhook_secret",
    "signing_secret",
    "private_key",
    "secret_key",
    "signing_key",
    "access_key",
    "secret_access_key",
    "http_authorization",
    "http_cookie",
    "kek",
    "dek",
    "wrapped_kek",
    "wrapped_dek",
    "master_kek",
    "account_key",
    "pwd",
    "pass",
    "x_amz_signature",
    "x_goog_signature",
];

/// What the name of a credential ends with, whatever it is for: `DB_PASSWORD`,
/// `githubToken`, `PGPASSWORD`. An ending and not a word within, so that
/// `max_tokens`, `csrf_token_name` and `API_KEY_FILE` are none.
const CREDENTIAL_ENDINGS: &[&str] = &[
    "_password",
    "_passwd",
    "_pwd",
    "_wachtwoord",
    "_passphrase",
    "_secret",
    "_token",
    "_api_key",
    "_access_key",
    "_private_key",
    "_secret_key",
    "_signing_key",
];

/// The same, where the ending must be a word of its own: `DB_PASS` and `dbPass`,
/// and neither `bypass` nor `compass`.
const CREDENTIAL_LAST_WORDS: &[&str] = &["_pass"];

/// What says how something went, and is no password.
const RESULTS: &[&str] = &[
    "true", "false", "null", "ok", "yes", "no", "done", "passed", "failed", "skipped",
];

/// Keys whose value is private content rather than a credential.
const PRIVATE_CONTENT: &[&str] = &["filename", "original_filename", "source_filename"];

/// Words that name a credential wherever they stand in a setting's name.
const SETTING_WORDS: &[&str] = &["password", "passphrase", "secret", "token", "credential"];

/// What a setting's name ends with when it holds a credential. `keys` is not
/// decoration on `key`: `app.previous_keys` does not end with `key`, and a
/// list of retired keys still opens what was encrypted with them.
const SETTING_ENDINGS: &[&str] = &["key", "keys"];

/// How an entry is compared with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Whole,
    Holding,
    Ending,
    LastWord,
}

/// One entry: as it is compared, and as it was written, which is the name a
/// report gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    how: How,
    plain: String,
    written: String,
}

/// The keys whose value is removed whatever it contains.
///
/// A key is compared without regard to case or to `_`, `-` and spaces, so
/// `client_secret`, `Client-Secret` and `clientSecret` are one entry. The sets
/// that ship are separate, so that no list has to lie about what it holds, and
/// [`Keys::and`] puts them together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keys(Vec<Entry>);

impl Keys {
    /// No keys, for a set of one's own.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The keys whose value is a credential: `authorization`, `cookie`,
    /// `password`, `access_token` and their kind, and every key that ends as
    /// one of them does: `DB_PASSWORD`, `stripe_secret_key`.
    #[must_use]
    pub fn credentials() -> Self {
        Self::none()
            .named(CREDENTIALS)
            .ending(CREDENTIAL_ENDINGS)
            .with(How::LastWord, CREDENTIAL_LAST_WORDS)
    }

    /// The keys whose value is private content rather than a credential.
    ///
    /// An uploaded document's name is in it because a bank names a statement
    /// for the account it covers, so a file's name routinely spells an account
    /// number or its holder's name.
    #[must_use]
    pub fn private_content() -> Self {
        Self::none().named(PRIVATE_CONTENT)
    }

    /// The keys that name a credential in an application's configuration, read
    /// by the words in them: `mail.password`, `APP_KEY`,
    /// `relay_credentials`.
    ///
    /// Not part of what a [`Redactor`](crate::Redactor) is made with, because
    /// it is too broad for a log: `token_count` holds one of its words.
    #[must_use]
    pub fn settings() -> Self {
        Self::none().holding(SETTING_WORDS).ending(SETTING_ENDINGS)
    }

    /// These keys, and each of `names`.
    #[must_use]
    pub fn named(self, names: &[&str]) -> Self {
        self.with(How::Whole, names)
    }

    /// These keys, and every key that has one of `words` anywhere in it.
    #[must_use]
    pub fn holding(self, words: &[&str]) -> Self {
        self.with(How::Holding, words)
    }

    /// These keys, and every key that ends with one of `endings`: an ending
    /// and not a word, so that `kind` is no `key`.
    #[must_use]
    pub fn ending(self, endings: &[&str]) -> Self {
        self.with(How::Ending, endings)
    }

    /// These keys and the `others`.
    #[must_use]
    pub fn and(mut self, others: Self) -> Self {
        self.0.extend(others.0);
        self
    }

    /// Whether there are none.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Each entry as it was written.
    pub(crate) fn written(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|entry| entry.written.as_str())
    }

    /// Which entry `key` is, the first where it is several.
    pub(crate) fn position(&self, key: &str) -> Option<usize> {
        let written = key;
        let key = plain(key);
        self.0.iter().position(|entry| match entry.how {
            How::Whole => key == entry.plain,
            How::Holding => key.contains(&entry.plain),
            How::Ending => key.ends_with(&entry.plain),
            How::LastWord => key.ends_with(&entry.plain) && has_last_word(written, &entry.plain),
        })
    }

    /// A blank entry is left out: it would be held by every key there is.
    fn with(mut self, how: How, entries: &[&str]) -> Self {
        self.0.extend(
            entries
                .iter()
                .map(|written| Entry {
                    how,
                    plain: plain(written),
                    written: (*written).to_owned(),
                })
                .filter(|entry| !entry.plain.is_empty()),
        );
        self
    }
}

/// Whether `value` is none of a credential, under a key that has another meaning:
/// `PWD` is also where a shell is, and `pass` how many tests did.
pub(crate) fn means_otherwise(key: &[u8], value: &[u8]) -> bool {
    let key = key.to_ascii_lowercase();
    if key.ends_with(b"pass") {
        let word = value
            .split(|byte| !byte.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        return RESULTS
            .iter()
            .any(|result| word.eq_ignore_ascii_case(result.as_bytes()))
            || (!word.is_empty() && word.iter().all(u8::is_ascii_digit));
    }
    key.ends_with(b"pwd")
        && (value.first().is_some_and(|byte| b"/~.$".contains(byte))
            || value.get(1..3).is_some_and(|drive| drive == b":\\"))
}

/// Whether the last word of `key` is as long as `word`, which it ends with: after
/// something that is no letter, or as a capital after a small one.
fn has_last_word(key: &str, word: &str) -> bool {
    let start = key.len().saturating_sub(word.len());
    let before = key.as_bytes().get(..start).and_then(<[u8]>::last);
    let first = key.as_bytes().get(start);
    before.is_some_and(|before| {
        !before.is_ascii_alphabetic()
            || (before.is_ascii_lowercase() && first.is_some_and(u8::is_ascii_uppercase))
    })
}

/// `key` as it is compared: in lower case, without what separates its words.
fn plain(key: &str) -> String {
    key.chars()
        .filter(|character| !matches!(character, '_' | '-' | ' '))
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests;
