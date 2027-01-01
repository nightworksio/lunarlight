//! Keys whose value is removed whatever it looks like.

use lunarlight_withheld::{
    ACCOUNT_WORDS, CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS, CREDENTIAL_WORDS, WHOLE_WORDS,
    plain_name,
};

/// Keys whose value is a credential.
pub(crate) const CREDENTIALS: &[&str] = &[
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
    "x_gotify_key",
    "openticket_identifier",
    "session_id",
    "sid",
    "phpsessid",
    "jsessionid",
    "app_key",
    "secret_key_base",
    "code_verifier",
    "passcode",
    "credentials",
];

/// What says how something went, and is no password.
pub(crate) const RESULTS: &[&str] = &[
    "true", "false", "null", "ok", "yes", "no", "done", "passed", "failed", "skipped",
];

/// Units a count is written with.
pub(crate) const UNITS: &[&str] = &["%", "ns", "us", "ms", "s", "m", "h", "Hz", "kHz"];

/// Accounts and services that have a password, as the end of what is before
/// `pass`. None of them ends a word that is something else before it, as `com`
/// does in `compass`.
pub(crate) const ACCOUNTS: &[&str] = &[
    "db", "database", "sql", "postgres", "pg", "mongo", "redis", "rabbitmq", "amqp", "smtp",
    "imap", "mail", "ftp", "ssh", "user", "username", "admin", "root", "api", "http", "https",
    "proxy", "ldap", "vpn", "wifi", "login", "account", "server", "auth", "keystore",
];

/// Keys whose value is private content rather than a credential.
pub(crate) const PRIVATE_CONTENT: &[&str] = &["filename", "original_filename", "source_filename"];

/// How an entry is compared with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Whole,
    Holding,
    Ending,
    LastWord,
    Word,
}

/// One entry: as it is compared, and as it was written, which is the name a
/// report gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    how: How,
    plain: String,
    written: String,
    /// Whether it is one of [`Keys::settings`], whose value goes whatever it
    /// says.
    setting: bool,
}

impl Entry {
    /// Whether `compared` ends with it. Its last byte alone tells most names
    /// apart.
    fn ends(&self, compared: &str) -> bool {
        let last = self.plain.as_bytes().last();
        (last.is_none() || last == compared.as_bytes().last()) && compared.ends_with(&self.plain)
    }

    /// Whether it holds `written`, which is `compared` as a key is compared.
    fn holds(&self, written: &str, compared: &str) -> bool {
        match self.how {
            How::Whole => compared == self.plain,
            How::Holding => holds_word(compared, &self.plain),
            How::Ending => self.ends(compared),
            How::LastWord => {
                self.ends(compared)
                    && (has_last_word(written, &self.plain) || is_account(written.as_bytes()))
            }
            How::Word => written
                .as_bytes()
                .split(|byte| !byte.is_ascii_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(self.plain.as_bytes())),
        }
    }
}

/// Whether `word` is in `name`. A name is a few bytes long, where the search the
/// standard library readies costs more than looking; a longer one is searched, as
/// looking would cost the product of the two.
fn holds_word(name: &str, word: &str) -> bool {
    let Some(first) = word.as_bytes().first() else {
        return true;
    };
    if name.len() > SHORT {
        return name.contains(word);
    }
    name.as_bytes()
        .windows(word.len())
        .any(|part| part.first() == Some(first) && part == word.as_bytes())
}

/// The longest name that is looked through for each word.
const SHORT: usize = 64;

/// The keys whose value is removed whatever it contains.
///
/// A key is compared without regard to case or to `_`, `-` and spaces, so
/// `client_secret`, `Client-Secret` and `clientSecret` are one entry. The sets
/// that ship are separate, so that no list has to lie about what it holds, and
/// [`Keys::and`] puts them together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys(Vec<Entry>);

impl Keys {
    /// No keys, for a set of one's own.
    #[must_use]
    pub fn none() -> Self {
        Self(Vec::new())
    }

    /// The keys whose value is a credential: `authorization`, `cookie`,
    /// `password`, `access_token` and their kind, a session's id, an
    /// application's key (`APP_KEY`, `SECRET_KEY_BASE`) and a PKCE verifier,
    /// and every key that ends as one of them does: `DB_PASSWORD`,
    /// `stripe_secret_key`, `RAILS_MASTER_KEY`. A one-time code, a PIN, is
    /// left: `pin` and `code` are ordinary words.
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
    /// by the words in them: `mail.password`, `APP_KEY`, `relay_credentials`,
    /// `SESSION_ID`, `qbt_sid`.
    ///
    /// The words are `lunarlight-secret`'s, which its withholder reads a
    /// settings line by, so a setting is withheld there exactly where it is
    /// redacted here: the words of a credential and of the account it belongs
    /// to anywhere in the key, and `sid` as a word of its own, between
    /// characters that are no ASCII letter or digit. Each entry is named in
    /// lower case.
    ///
    /// What is under one goes whatever it says, as the withholder takes it:
    /// `MYAPP_PASS=12345` and `BACKUP_PASS=ok` go, which under a key of
    /// another set are a count and a result of a test and stay.
    ///
    /// Not part of what a [`Redactor`](crate::Redactor) is made with, because
    /// it is too broad for a log: `token_count` holds one of its words.
    #[must_use]
    pub fn settings() -> Self {
        let lower = |words: &[&str]| -> Vec<String> {
            words.iter().map(|word| word.to_ascii_lowercase()).collect()
        };
        let held = lower(&[CREDENTIAL_WORDS, ACCOUNT_WORDS].concat());
        let whole = lower(WHOLE_WORDS);
        let mut keys = Self::none()
            .with(How::Holding, &held)
            .with(How::Word, &whole);
        for entry in &mut keys.0 {
            entry.setting = true;
        }
        keys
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

    /// Whether one of these is `key`: whether that name alone says that what
    /// is under it is to be removed, compared as a redactor of them compares
    /// a key of a document.
    ///
    /// For a program that decides by a name before it has a value: which
    /// field of a form is masked, which setting a page does not show. The
    /// value is not asked, so a name a redactor sometimes leaves is held all
    /// the same, as `PWD` is, which is also where a shell is.
    ///
    /// ```
    /// use lunarlight_redact::Keys;
    ///
    /// let keys = Keys::credentials().named(&["pin"]);
    /// assert!(keys.holds("DB_PASSWORD"));
    /// assert!(keys.holds("Client-Secret"));
    /// assert!(keys.holds("pin"));
    /// assert!(!keys.holds("max_tokens"));
    /// ```
    #[must_use]
    pub fn holds(&self, key: &str) -> bool {
        self.position(key).is_some()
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
        let compared = plain_name(key);
        self.0.iter().position(|entry| entry.holds(key, &compared))
    }

    /// Whether one of [`Keys::settings`] among these holds `key`, whichever
    /// entry is first: its value then goes whatever it says.
    pub(crate) fn is_setting(&self, key: &str) -> bool {
        let compared = plain_name(key);
        self.0
            .iter()
            .any(|entry| entry.setting && entry.holds(key, &compared))
    }

    /// A blank entry is left out: it would be held by every key there is.
    fn with(mut self, how: How, entries: &[impl AsRef<str>]) -> Self {
        self.0.extend(
            entries
                .iter()
                .map(|written| Entry {
                    how,
                    plain: plain_name(written.as_ref()),
                    written: written.as_ref().to_owned(),
                    setting: false,
                })
                .filter(|entry| !entry.plain.is_empty()),
        );
        self
    }
}

/// Whether `value`, all of it, is no credential under a key that has another
/// meaning: `PWD` is also where a shell is, and `pass` how many tests did.
pub(crate) fn means_otherwise(key: &[u8], value: &str) -> bool {
    let key = key.to_ascii_lowercase();
    if key.ends_with(b"pass") {
        !is_account(&key) && is_result(value.trim())
    } else {
        key.ends_with(b"pwd") && is_directory(value)
    }
}

/// Whether `number` is no credential under `key`: a count under a key that
/// ends with `pass`, as a text that is one would be. A number is judged by its
/// value, because how it is written differs between languages: `1e16` is
/// `10000000000000000` to one and `1e16` to another. A count is never below
/// zero.
pub(crate) fn is_count(key: &[u8], number: f64) -> bool {
    let key = key.to_ascii_lowercase();
    key.ends_with(b"pass") && !is_account(&key) && number >= 0.0
}

/// Whether `key` is the `pass` of an account or a service: `DB_PASS`, `smtppass`.
/// What is under it is a password, whatever it looks like.
pub(crate) fn is_account(key: &[u8]) -> bool {
    let key = key.to_ascii_lowercase();
    key.strip_suffix(b"pass").is_some_and(|before| {
        let before = before.strip_suffix(b"_").unwrap_or(before);
        let before = before.strip_suffix(b"-").unwrap_or(before);
        ACCOUNTS
            .iter()
            .any(|account| before.ends_with(account.as_bytes()))
    })
}

/// Whether `value` says how something went: a word for it, or a count, such as
/// `12`, `0.5`, `98%`, `12ms`, `12/12` and `12 of 12`.
fn is_result(value: &str) -> bool {
    let (part, whole) = value
        .split_once(" of ")
        .or_else(|| value.split_once('/'))
        .unwrap_or((value, "0"));
    RESULTS
        .iter()
        .any(|result| value.eq_ignore_ascii_case(result))
        || (is_amount(part) && is_amount(whole))
}

/// Whether `text` is a number, with or without a unit.
fn is_amount(text: &str) -> bool {
    let end = text
        .find(|character: char| !character.is_ascii_digit() && character != '.')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(end);
    is_decimal(number) && (unit.is_empty() || UNITS.contains(&unit))
}

/// Whether `number`, of digits and dots alone, is a decimal number: a digit
/// at the least and a dot at the most, which is what reads as an `f64` of
/// such a text. It is told by its bytes, as reading a float would carry the
/// whole of a float's reader into every build for this one question.
fn is_decimal(number: &str) -> bool {
    number.bytes().any(|byte| byte.is_ascii_digit())
        && number.bytes().filter(|&byte| byte == b'.').count() <= 1
}

/// Whether `value` is a path. A password may begin with a slash as well, and is
/// told by the rest: one name that mixes digits or capitals into its letters, or
/// a sign that Base64 has and a path has not.
fn is_directory(value: &str) -> bool {
    let name = value.strip_prefix('/').unwrap_or_default();
    let random = !name.contains('/')
        && name.len() >= 8
        && name.bytes().any(|byte| byte.is_ascii_digit())
        && name.bytes().any(|byte| byte.is_ascii_alphabetic());
    let drive = value.get(1..3).is_some_and(|drive| drive == ":\\");
    let relative = matches!(value, "~" | "." | "..")
        || ["~/", "./", "../"]
            .iter()
            .any(|start| value.starts_with(start));
    let absolute = value.starts_with('/') && !random && !value.contains(['+', '=']);
    drive || relative || absolute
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

#[cfg(test)]
mod tests;
