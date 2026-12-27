//! The settings asked for one by one, and all that is wrong with them told
//! at the end.

use lunarlight_named::{Budget, nearest};
use lunarlight_said::Message;
use lunarlight_secret::{Secret, SecretError, Secrets};

use crate::error::{Error, Fault, FaultKind};
use crate::setting::Setting;

/// Reads an application's settings, one after another, from the
/// [`Secrets`] it is handed.
///
/// Each is asked for by its name, and its answer is held as it is until
/// all were asked for: with `?` on it at once, the settings after it would
/// not be read, and what is wrong with them not told. So the `?`s go in the
/// closure [`finish`](Self::finish) takes, as the crate's example shows. A
/// type that is a part of the settings has a function of its own that takes
/// the reader and answers a [`Fault`] the same way.
///
/// A setting that is set to nothing is not set.
pub struct Reader<'s, S: ?Sized> {
    secrets: &'s S,
    given: Vec<String>,
    asked: Vec<String>,
    /// Those that were asked for and are not set.
    unset: Vec<String>,
    faults: Vec<Fault>,
}

/// A setting that is not set, and the name that is set in its place and
/// that nothing asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misspelt {
    asked: String,
    given: String,
}

impl Misspelt {
    /// The name of the setting.
    #[must_use]
    pub fn asked(&self) -> &str {
        &self.asked
    }

    /// The name that is set, and was most likely meant for it.
    #[must_use]
    pub fn given(&self) -> &str {
        &self.given
    }
}

impl<'s, S: Secrets + ?Sized> Reader<'s, S> {
    /// A reader of `secrets`, which has asked for nothing.
    #[must_use]
    pub const fn new(secrets: &'s S) -> Self {
        Self {
            secrets,
            given: Vec::new(),
            asked: Vec::new(),
            unset: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// It, told the `names` that are set, so that it can say which was
    /// meant for one that is missing. They are the application's to list,
    /// as the port answers for a name and lists none: the variables of its
    /// environment, or those that begin as its own do.
    #[must_use]
    pub fn given<N: Into<String>>(mut self, names: impl IntoIterator<Item = N>) -> Self {
        self.given.extend(names.into_iter().map(Into::into));
        self
    }

    /// What `read` makes of the settings in `secrets`, where it asks for
    /// every one there is: a type that is all an application is told, or the
    /// whole of what a host is, beside a function that reads it as a part.
    ///
    /// # Errors
    ///
    /// As [`finish`](Self::finish): every [`Fault`] there was.
    pub async fn whole<T>(
        secrets: &'s S,
        read: impl AsyncFnOnce(&mut Self) -> Result<T, Fault>,
    ) -> Result<T, Error> {
        let mut from = Self::new(secrets);
        let settings = read(&mut from).await;
        from.finish(|| settings)
    }

    /// The setting `name`, which has to be set.
    ///
    /// # Errors
    ///
    /// The [`Fault`] where it is not set, is not what `T` takes, or could
    /// not be read. The reader keeps it, and the next setting is asked for
    /// all the same.
    pub async fn needed<T: Setting>(&mut self, name: &str) -> Result<T, Fault> {
        match self.asked_for(name).await? {
            Some(setting) => Ok(setting),
            None => Err(self.kept(Fault::missing(name))),
        }
    }

    /// The setting `name` where it is set.
    ///
    /// # Errors
    ///
    /// As [`needed`](Self::needed), but for one that is not set.
    pub async fn optional<T: Setting>(&mut self, name: &str) -> Result<Option<T>, Fault> {
        self.asked_for(name).await
    }

    /// The setting `name` where it is set, and `default` where it is not.
    ///
    /// # Errors
    ///
    /// As [`needed`](Self::needed), but for one that is not set: one that
    /// is set to what it cannot be is never passed over for the default,
    /// and neither is one that could not be read.
    pub async fn or<T: Setting>(&mut self, name: &str, default: T) -> Result<T, Fault> {
        Ok(self.asked_for(name).await?.unwrap_or(default))
    }

    /// The fault of the setting `name`, which was read and which the
    /// application does not take all the same, as it is not `expects`: the
    /// end of "it is not", as [`Setting::expects`] is. It is for a rule over
    /// more than one, such as a certificate that comes with its key.
    pub fn refuse(&mut self, name: &str, expects: Message<'static>) -> Fault {
        self.kept(Fault::wrong(name, expects))
    }

    /// The fault of the setting `name`, which was asked for as one that is
    /// [`optional`](Self::optional) and is needed all the same, as another is
    /// set: a password, where there is the name of whoever signs in with it.
    pub fn missing(&mut self, name: &str) -> Fault {
        self.kept(Fault::missing(name))
    }

    /// The settings that were asked for and are not set, each with the name
    /// that is set, that nothing asked for and that is near it: of those
    /// that are optional or have a default too, which are used without a
    /// word otherwise. It says nothing of a reader that was not told the
    /// names that are [`given`](Self::given), and is asked once every
    /// setting was asked for.
    ///
    /// A name that is near is no more than that, so it is for the
    /// application's log, and never stops it.
    #[must_use]
    pub fn misspelt(&self) -> Vec<Misspelt> {
        self.unset
            .iter()
            .filter_map(|asked| {
                self.near(asked).map(|given| Misspelt {
                    asked: asked.clone(),
                    given: given.to_owned(),
                })
            })
            .collect()
    }

    /// What `build` makes of the settings, where every one can be used.
    ///
    /// # Errors
    ///
    /// Every [`Fault`] there was, one that `build` passed over among them:
    /// a setting that is wrong is never taken for one that is not set.
    pub fn finish<T>(mut self, build: impl FnOnce() -> Result<T, Fault>) -> Result<T, Error> {
        let mut faults = std::mem::take(&mut self.faults);
        match build() {
            Ok(settings) if faults.is_empty() => return Ok(settings),
            // One that another reader answered is told too.
            Err(fault) if !faults.contains(&fault) => faults.push(fault),
            _ => {}
        }
        let told = faults.into_iter().map(|fault| {
            let near = match fault.kind() {
                FaultKind::Missing => self.near(fault.name()).map(str::to_owned),
                _ => None,
            };
            fault.near_to(near)
        });
        Err(Error::new(told.collect()))
    }

    /// The setting `name` as `T`, where it is set, or the fault it has,
    /// which is kept.
    async fn asked_for<T: Setting>(&mut self, name: &str) -> Result<Option<T>, Fault> {
        self.asked.push(name.to_owned());
        let text: Secret<String> = match self.secrets.get(name).await {
            Ok(text) if !text.expose().is_empty() => text,
            Ok(_) | Err(SecretError::Missing { .. }) => {
                self.unset.push(name.to_owned());
                return Ok(None);
            }
            Err(error) => return Err(self.kept(Fault::unread(name, error))),
        };
        match T::read(text) {
            Some(setting) => Ok(Some(setting)),
            None => Err(self.kept(Fault::wrong(name, T::expects()))),
        }
    }

    /// `fault`, kept to be told at the end.
    fn kept(&mut self, fault: Fault) -> Fault {
        self.faults.push(fault.clone());
        fault
    }

    /// The name that is given, that nothing asked for and that is nearest
    /// to `name`, where one is near.
    fn near(&self, name: &str) -> Option<&str> {
        let strays = self
            .given
            .iter()
            .filter(|given| !self.asked.contains(given))
            .map(String::as_str);
        nearest(name, strays, Budget::STANDARD)
    }
}

#[cfg(test)]
mod tests;
