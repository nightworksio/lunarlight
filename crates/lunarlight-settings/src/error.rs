//! Which settings cannot be used, and why.

use lunarlight_said::Message;
use lunarlight_secret::SecretError;

use crate::messages;

/// What is wrong with a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FaultKind {
    /// It is needed and is not set, or is set to nothing.
    Missing,
    /// It is set to what it cannot be.
    Wrong,
    /// It is given more than one way, so which is meant is unclear.
    Clashing,
    /// The file it is in could not be read.
    Unreadable,
    /// The store it is kept in did not answer.
    Unavailable,
}

impl FaultKind {
    /// The kind's name, in `snake_case`: the word a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Wrong => "wrong",
            Self::Clashing => "clashing",
            Self::Unreadable => "unreadable",
            Self::Unavailable => "unavailable",
        }
    }
}

/// A setting that cannot be used: its name, what is wrong with it, and what
/// helps to put it right. It never holds the value.
///
/// A [`Reader`](crate::Reader) answers one where it was asked for a setting
/// and could not give it, and keeps it for its [`Error`]. So a function that
/// reads a part of an application's settings answers a `Fault` with `?`, and
/// the whole is told all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    name: String,
    kind: FaultKind,
    expects: Option<Box<Message<'static>>>,
    near: Option<String>,
    unread: Option<Box<SecretError>>,
}

impl Fault {
    /// The setting `name` is not set.
    pub(crate) fn missing(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            kind: FaultKind::Missing,
            expects: None,
            near: None,
            unread: None,
        }
    }

    /// The setting `name` is not `expects`.
    pub(crate) fn wrong(name: &str, expects: Message<'static>) -> Self {
        Self {
            kind: FaultKind::Wrong,
            expects: Some(Box::new(expects)),
            ..Self::missing(name)
        }
    }

    /// The setting `name` could not be read, as `error` says; one that is
    /// not there is missing.
    pub(crate) fn unread(name: &str, error: SecretError) -> Self {
        let kind = match &error {
            SecretError::Missing { .. } => return Self::missing(name),
            SecretError::Clashing { .. } => FaultKind::Clashing,
            SecretError::Unreadable { .. } => FaultKind::Unreadable,
            SecretError::Unavailable { .. } => FaultKind::Unavailable,
        };
        Self {
            kind,
            unread: Some(Box::new(error)),
            ..Self::missing(name)
        }
    }

    /// It, with `near` as the name that was set and most likely meant.
    pub(crate) fn near_to(self, near: Option<String>) -> Self {
        Self { near, ..self }
    }

    /// The setting's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What is wrong with it.
    #[must_use]
    pub const fn kind(&self) -> FaultKind {
        self.kind
    }

    /// What it has to be, as the end of "it is not", where it is wrong.
    #[must_use]
    pub fn expects(&self) -> Option<&Message<'static>> {
        self.expects.as_deref()
    }

    /// The name that is set, that nothing asked for, and that was most
    /// likely meant, where it is missing and the reader was told the names
    /// that are set.
    #[must_use]
    pub fn near(&self) -> Option<&str> {
        self.near.as_deref()
    }

    /// Why it could not be read, where it was given and could not.
    #[must_use]
    pub fn unread_for(&self) -> Option<&SecretError> {
        self.unread.as_deref()
    }
}

impl Fault {
    fn message(&self) -> Message<'_> {
        let name = &self.name;
        match (&self.unread, &self.expects, &self.near) {
            (Some(error), _, _) => messages::fault_unread(&**error),
            (None, Some(expects), _) => messages::fault_wrong(name, &**expects),
            (None, None, Some(near)) => messages::fault_missing_near(name, near),
            (None, None, None) => messages::fault_missing(name),
        }
    }
}

lunarlight_said::says!(Fault);

/// The settings that cannot be used: every one, so that whoever sets them
/// puts them right at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    faults: Vec<Fault>,
}

impl Error {
    /// The error of `faults`, of which there is one at least.
    pub(crate) const fn new(faults: Vec<Fault>) -> Self {
        Self { faults }
    }

    /// The error's name, in `snake_case`: `settings`, whatever is wrong with
    /// each, as [`Fault::kind`] says.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "settings"
    }

    /// Each setting that cannot be used, in the order they were asked for.
    #[must_use]
    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }
}

impl Error {
    /// How many there are, and each in the words of its own.
    fn message(&self) -> Message<'static> {
        let mut said = messages::unusable(self.faults.len());
        for (at, fault) in self.faults.iter().enumerate() {
            said = if at == 0 {
                messages::first(&said, fault).into_owned()
            } else {
                messages::next(&said, fault).into_owned()
            };
        }
        said
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_name() {
        let kinds = [
            FaultKind::Missing,
            FaultKind::Wrong,
            FaultKind::Clashing,
            FaultKind::Unreadable,
            FaultKind::Unavailable,
        ];
        assert_eq!(
            kinds.map(FaultKind::name),
            ["missing", "wrong", "clashing", "unreadable", "unavailable"]
        );
    }

    #[test]
    fn a_secret_that_is_not_read_is_a_fault_of_its_kind() {
        let name = || "KEY".to_owned();
        let missing = Fault::unread("KEY", SecretError::Missing { name: name() });
        assert_eq!(missing, Fault::missing("KEY"));
        assert_eq!(missing.unread_for(), None);
        for (error, kind) in [
            (SecretError::Clashing { name: name() }, FaultKind::Clashing),
            (
                SecretError::Unreadable {
                    name: name(),
                    path: "/run/key".to_owned(),
                    reason: "not found".to_owned(),
                },
                FaultKind::Unreadable,
            ),
            (
                SecretError::unavailable("KEY", "no answer"),
                FaultKind::Unavailable,
            ),
        ] {
            let fault = Fault::unread("KEY", error.clone());
            assert_eq!((fault.name(), fault.kind()), ("KEY", kind));
            assert_eq!(fault.unread_for(), Some(&error));
            assert_eq!(fault.expects(), None);
            assert_eq!(fault.to_string(), error.to_string());
            let own = lunarlight_said::Says::said(&error).json();
            assert_eq!(
                lunarlight_said::Says::said(&fault).json(),
                format!(r#"{{"id":"settings.fault.unread","arguments":{{"reason":{own}}}}}"#)
            );
        }
    }

    #[test]
    fn a_fault_says_what_helps() {
        let missing = Fault::missing("PORT");
        assert_eq!(missing.to_string(), "PORT is missing");
        assert_eq!(missing.clone().near_to(None), missing);
        let near = missing.near_to(Some("PROT".to_owned()));
        assert_eq!(near.near(), Some("PROT"));
        assert_eq!(near.to_string(), "PORT is missing, though PROT is set");
        let wrong = Fault::wrong("PORT", Message::plain("acme.port", "a port"));
        let expects = wrong.expects().map(ToString::to_string);
        assert_eq!(expects.as_deref(), Some("a port"));
        assert_eq!(wrong.near(), None);
        assert_eq!(wrong.to_string(), "PORT is not a port");
        assert_eq!(
            lunarlight_said::Says::said(&wrong).json(),
            r#"{"id":"settings.fault.wrong","arguments":{"name":"PORT","expects":{"id":"acme.port","arguments":{}}}}"#
        );
        for (fault, id) in [
            (&Fault::missing("PORT"), "settings.fault.missing"),
            (&near, "settings.fault.missing_near"),
        ] {
            assert_eq!(lunarlight_said::Says::said(fault).id(), id);
        }
    }

    #[test]
    fn an_error_says_every_fault() {
        let one = Error::new(vec![Fault::missing("A")]);
        assert_eq!(one.to_string(), "1 setting cannot be used: A is missing");
        assert_eq!(one.kind(), "settings");
        let two = Error::new(vec![
            Fault::missing("A"),
            Fault::wrong("B", crate::messages::expects_path()),
        ]);
        assert_eq!(
            two.to_string(),
            "2 settings cannot be used: A is missing; B is not a path"
        );
        assert_eq!(
            lunarlight_said::Says::said(&two).json(),
            r#"{"id":"settings.next","arguments":{"said":{"id":"settings.first","arguments":{"said":{"id":"settings.unusable","arguments":{"count":2}},"fault":{"id":"settings.fault.missing","arguments":{"name":"A"}}}},"fault":{"id":"settings.fault.wrong","arguments":{"name":"B","expects":{"id":"settings.expects.path","arguments":{}}}}}}"#
        );
        let names: Vec<&str> = two.faults().iter().map(Fault::name).collect();
        assert_eq!(names, ["A", "B"]);
    }
}
