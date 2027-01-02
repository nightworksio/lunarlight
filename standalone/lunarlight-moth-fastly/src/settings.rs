//! A service's settings, in Fastly's Config Store and Secret Store, read as
//! secrets alike.

use std::fmt;
use std::future::{Future, ready};

use lunarlight_secret::{Secret, SecretError, Secrets};

/// The most characters Fastly takes in a key of either store.
const MOST_KEY_CHARS: usize = 255;

/// What a name has to be for a store of Fastly's to hold it.
const EXPECTED: &str =
    "a store of Fastly's holds no such name: one is 1 to 255 letters, digits, `.`, `_` and `-`";

/// A store of Fastly's that holds texts by their names.
pub(crate) trait Held: Send + Sync {
    /// What it holds as `name`, or why it did not say.
    fn held(&self, name: &str) -> Result<Option<String>, String>;
}

/// The text a secret's `bytes` are, or that they are none: neither the bytes
/// nor where they stop being text is told.
pub(crate) fn text(bytes: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "it is no text of UTF-8".to_owned())?;
    Ok(text.to_owned())
}

/// Where a service's settings are read through `lunarlight_settings`'
/// `Reader`: Fastly's Config Store for what may be read by whoever manages the
/// service, and its Secret Store for what may not, each a secret from the
/// moment it is read.
///
/// The Secret Store is asked first and the Config Store as well: a setting
/// that is in both is refused, as one meant for the Secret Store and left in
/// the other is in plain text there. A store that does not answer fails the
/// setting, and the other is not taken in its place. A setting whose name
/// neither store can hold is told with every other fault as the settings are
/// read, before the application is built.
#[derive(Default)]
pub struct Stores {
    pub(crate) config: Option<Box<dyn Held>>,
    pub(crate) secrets: Option<Box<dyn Held>>,
}

/// Which of the two it reads, and nothing they hold.
impl fmt::Debug for Stores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stores")
            .field("config", &self.config.is_some())
            .field("secrets", &self.secrets.is_some())
            .finish()
    }
}

impl Stores {
    /// No store, which holds no setting: each is named with the methods of
    /// their names.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The setting `name`, of whichever store holds it.
    fn read(&self, name: &str) -> Result<Secret<String>, SecretError> {
        let written = |one: char| one.is_ascii_alphanumeric() || ['.', '_', '-'].contains(&one);
        if name.is_empty() || name.len() > MOST_KEY_CHARS || !name.chars().all(written) {
            return Err(SecretError::unavailable(name, EXPECTED));
        }
        let of = |store: &Option<Box<dyn Held>>| {
            let held = store.as_ref().map_or(Ok(None), |store| store.held(name));
            // One set to nothing is not set.
            held.map(|held| held.filter(|value| !value.is_empty()))
                .map_err(|why| SecretError::unavailable(name, why))
        };
        match (of(&self.secrets)?, of(&self.config)?) {
            (Some(_), Some(_)) => Err(SecretError::Clashing {
                name: name.to_owned(),
            }),
            (Some(value), None) | (None, Some(value)) => Ok(Secret::named(name, value)),
            (None, None) => Err(SecretError::Missing {
                name: name.to_owned(),
            }),
        }
    }
}

/// Fastly answers each lookup before the program runs on, so each answers as
/// it is first polled.
impl Secrets for Stores {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        ready(self.read(name))
    }
}

/// Why a store was not opened: the service is linked to none of the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unopened {
    store: String,
    why: String,
}

impl Unopened {
    /// The store named `store` was not opened, for `why`.
    pub(crate) fn new(store: &str, why: impl fmt::Display) -> Self {
        Self {
            store: store.to_owned(),
            why: why.to_string(),
        }
    }

    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unopened"
    }

    /// The name of the store.
    #[must_use]
    pub fn store(&self) -> &str {
        &self.store
    }
}

impl fmt::Display for Unopened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the store `{}` could not be opened: {}",
            self.store, self.why
        )
    }
}

impl std::error::Error for Unopened {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use lunarlight_port::poll_once;
    use lunarlight_settings::Reader;

    use super::*;

    /// A store of texts, or one that does not answer, in words that quote a
    /// credential.
    enum Shelf {
        Holds(BTreeMap<&'static str, &'static str>),
        Away,
    }

    impl Held for Shelf {
        fn held(&self, name: &str) -> Result<Option<String>, String> {
            match self {
                Self::Holds(held) => Ok(held.get(name).map(|value| (*value).to_owned())),
                Self::Away => Err("no answer to password=hunter2".to_owned()),
            }
        }
    }

    fn holds(held: &[(&'static str, &'static str)]) -> Shelf {
        Shelf::Holds(held.iter().copied().collect())
    }

    /// The setting `name` of `config` and `secrets`: its value, or the kind of
    /// the error.
    fn asked(config: Option<Shelf>, secrets: Option<Shelf>, name: &str) -> Result<String, String> {
        let boxed = |shelf: Shelf| -> Box<dyn Held> { Box::new(shelf) };
        let stores = Stores {
            config: config.map(boxed),
            secrets: secrets.map(boxed),
        };
        let read = stores.read(name);
        read.map(|value| value.expose().to_owned())
            .map_err(|error| error.kind().to_owned())
    }

    #[test]
    fn a_setting_is_read_from_whichever_store_holds_it_and_never_from_two() {
        let port = || holds(&[("PORT", "80"), ("KEY", "")]);
        let key = || holds(&[("KEY", "k")]);
        let is = |kind: &str| Err(kind.to_owned());
        assert_eq!(
            asked(Some(port()), Some(key()), "PORT"),
            Ok("80".to_owned())
        );
        // Set to nothing in one, it is the other's alone.
        assert_eq!(asked(Some(port()), Some(key()), "KEY"), Ok("k".to_owned()));
        assert_eq!(asked(Some(key()), Some(key()), "KEY"), is("clashing"));
        assert_eq!(asked(Some(port()), None, "KEY"), is("missing"));
        assert_eq!(asked(None, None, "KEY"), is("missing"));
    }

    #[test]
    fn a_store_that_does_not_answer_is_never_made_up_for_by_the_other() {
        let key = || Some(holds(&[("KEY", "k")]));
        for (config, secrets) in [(key(), Some(Shelf::Away)), (Some(Shelf::Away), key())] {
            assert_eq!(asked(config, secrets, "KEY"), Err("unavailable".to_owned()));
        }
        let stores = Stores {
            secrets: Some(Box::new(Shelf::Away)),
            ..Stores::new()
        };
        let away = stores.read("KEY").unwrap_err();
        assert!(!away.to_string().contains("hunter2"), "{away}");
        assert_eq!(
            format!("{stores:?}"),
            "Stores { config: false, secrets: true }"
        );
    }

    #[test]
    fn a_secret_that_is_no_text_is_refused_and_its_bytes_are_not_told() {
        assert_eq!(text("cl\u{e9}".as_bytes()), Ok("cl\u{e9}".to_owned()));
        let refused = text(b"hunter2\xff").unwrap_err();
        assert_eq!(refused, "it is no text of UTF-8");
    }

    #[test]
    fn a_name_no_store_holds_is_told_with_every_other_fault() {
        let (longest, too_long) = ("a".repeat(255), "a".repeat(256));
        for (name, kind) in [
            ("a.B-9_", "missing"),
            (longest.as_str(), "missing"),
            ("", "unavailable"),
            ("a b", "unavailable"),
            ("\u{e9}", "unavailable"),
            (too_long.as_str(), "unavailable"),
        ] {
            assert_eq!(asked(None, None, name), Err(kind.to_owned()), "{name}");
        }
        let stores = Stores::new();
        let mut from = Reader::new(&stores);
        let told = [
            poll_once(from.needed::<String>("the key")),
            poll_once(from.needed::<String>("PORT")),
        ];
        assert!(told.iter().all(std::task::Poll::is_ready));
        let error = from.finish(|| Ok(())).unwrap_err();
        assert_eq!(error.faults().len(), 2);
    }

    #[test]
    fn a_store_the_service_has_not_is_named() {
        let unopened = Unopened::new("settings", "it is not linked");
        assert_eq!(
            (unopened.kind(), unopened.store()),
            ("unopened", "settings")
        );
        assert_eq!(
            unopened.to_string(),
            "the store `settings` could not be opened: it is not linked"
        );
    }
}
