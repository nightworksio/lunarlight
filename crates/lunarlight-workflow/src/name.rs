//! The name of a workflow, the id of an instance of it and the name of a
//! step, each held to what every host takes.

use std::fmt;

use lunarlight_said::Message;

use crate::messages;

/// The most bytes of a workflow's name.
///
/// A host with workflows of its own runs every workflow of an application
/// under one of its own, and knows an instance by the workflow's name, a
/// `_` and the instance's id: Cloudflare takes an id of 100 bytes, which
/// a name of 32 and an id of [`MOST_ID_BYTES`] leave room in.
pub const MOST_NAME_BYTES: usize = 32;

/// The most bytes of an instance's id.
pub const MOST_ID_BYTES: usize = 64;

/// The most bytes of a step's name.
///
/// Cloudflare takes a step's name of 256 bytes, and a step is recorded
/// under its name, the number of its turn and of its try, and the word of
/// a wait, which this leaves room for.
pub const MOST_STEP_BYTES: usize = 128;

/// The name of a workflow: lower-case ASCII letters, digits and hyphens, a
/// hyphen never first, and no more than [`MOST_NAME_BYTES`].
///
/// It holds no `_`, so that a host that knows an instance by the name, a
/// `_` and its id reads the two apart again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkflowName(String);

impl WorkflowName {
    /// `name`, checked.
    ///
    /// # Errors
    ///
    /// [`Misnamed`] where it is empty, longer than [`MOST_NAME_BYTES`], or
    /// holds a byte it may not, naming where.
    pub fn new(name: &str) -> Result<Self, Misnamed> {
        let takes = |at: usize, byte: u8| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || (at > 0 && byte == b'-')
        };
        checked(name, Named::Workflow, MOST_NAME_BYTES, takes).map(Self)
    }

    /// The name, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WorkflowName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The id of an instance of a workflow: ASCII letters, digits, `_` and
/// `-`, a `-` never first, and no more than [`MOST_ID_BYTES`].
///
/// An instance is started once under its id: a second start under it is
/// answered that it was started already, so an id names the work and not
/// the asking. An order's instance takes the order's number, and the order
/// asked for twice is worked on once.
///
/// It is the alphabet Cloudflare takes an instance's id in. It is no
/// credential, and is shown wherever an instance is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstanceId(String);

impl InstanceId {
    /// `id`, checked.
    ///
    /// # Errors
    ///
    /// [`Misnamed`] where it is empty, longer than [`MOST_ID_BYTES`], or
    /// holds a byte it may not, naming where.
    pub fn new(id: &str) -> Result<Self, Misnamed> {
        let takes = |at: usize, byte: u8| {
            byte.is_ascii_alphanumeric() || byte == b'_' || (at > 0 && byte == b'-')
        };
        checked(id, Named::Instance, MOST_ID_BYTES, takes).map(Self)
    }

    /// The id, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether `name` is a step's name: not empty, no more than
/// [`MOST_STEP_BYTES`], and holding no control character and no `/`, which
/// a step's record is written with.
pub(crate) fn step(name: &str) -> Result<(), Misnamed> {
    let takes = |_: usize, byte: u8| !byte.is_ascii_control() && byte != b'/';
    checked(name, Named::Step, MOST_STEP_BYTES, takes).map(drop)
}

/// `text`, where it is not empty, holds no more than `most` bytes, and
/// each of its bytes is one `takes` takes at its place.
fn checked(
    text: &str,
    of: Named,
    most: usize,
    takes: impl Fn(usize, u8) -> bool,
) -> Result<String, Misnamed> {
    let refused = |reason, at| Misnamed { of, reason, at };
    if text.is_empty() {
        return Err(refused(MisnamedKind::Empty, 0));
    }
    if text.len() > most {
        return Err(refused(MisnamedKind::Long, most));
    }
    match text
        .bytes()
        .enumerate()
        .find(|&(at, byte)| !takes(at, byte))
    {
        Some((at, _)) => Err(refused(MisnamedKind::Byte, at)),
        None => Ok(text.to_owned()),
    }
}

/// Why a name or an id is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MisnamedKind {
    /// It is empty.
    Empty,
    /// It is longer than its bound.
    Long,
    /// It holds a byte it may not.
    Byte,
}

impl MisnamedKind {
    /// The kind's name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Long => "long",
            Self::Byte => "byte",
        }
    }
}

/// What was to be named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Named {
    Workflow,
    Instance,
    Step,
}

/// A workflow's name, an instance's id or a step's name that is not one:
/// which of them, why, and at which byte.
///
/// It names the place and not the byte, which is what was written and may
/// be anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misnamed {
    of: Named,
    reason: MisnamedKind,
    at: usize,
}

impl Misnamed {
    /// The error's kind, `misnamed`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "misnamed"
    }

    /// Why, as one of a few kinds.
    #[must_use]
    pub const fn reason(&self) -> MisnamedKind {
        self.reason
    }

    /// The byte it was refused at: the first it may not hold, the bound
    /// where it is too long, and 0 where it is empty.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl Misnamed {
    fn message(&self) -> Message<'static> {
        let name = match self.of {
            Named::Workflow => messages::named_workflow(),
            Named::Instance => messages::named_instance(),
            Named::Step => messages::named_step(),
        };
        match self.reason {
            MisnamedKind::Empty => messages::misnamed_empty(&name).into_owned(),
            MisnamedKind::Long => messages::misnamed_long(&name, self.at).into_owned(),
            MisnamedKind::Byte => messages::misnamed_byte(&name, self.at).into_owned(),
        }
    }
}

lunarlight_said::says!(Misnamed);

impl std::error::Error for Misnamed {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workflow_is_named_in_lower_case_letters_digits_and_hyphens() {
        assert_eq!(WorkflowName::new("orders-2").unwrap().as_str(), "orders-2");
        assert_eq!(WorkflowName::new("orders").unwrap().to_string(), "orders");
        let refused = |name: &str| WorkflowName::new(name).unwrap_err();
        assert_eq!(refused("").reason(), MisnamedKind::Empty);
        assert_eq!(refused("Orders").reason(), MisnamedKind::Byte);
        assert_eq!(refused("-orders").at(), 0);
        assert_eq!(refused("my_orders").at(), 2);
        let long = refused(&"a".repeat(MOST_NAME_BYTES + 1));
        assert_eq!(
            (long.reason(), long.at()),
            (MisnamedKind::Long, MOST_NAME_BYTES)
        );
        assert!(WorkflowName::new(&"a".repeat(MOST_NAME_BYTES)).is_ok());
    }

    #[test]
    fn an_instance_is_known_by_letters_digits_underscores_and_hyphens() {
        assert_eq!(InstanceId::new("_Order-7").unwrap().as_str(), "_Order-7");
        assert_eq!(InstanceId::new("a").unwrap().to_string(), "a");
        assert_eq!(
            InstanceId::new("-a").unwrap_err().reason(),
            MisnamedKind::Byte
        );
        assert_eq!(InstanceId::new("a b").unwrap_err().at(), 1);
        assert!(InstanceId::new(&"a".repeat(MOST_ID_BYTES)).is_ok());
        let long = InstanceId::new(&"a".repeat(MOST_ID_BYTES + 1)).unwrap_err();
        assert_eq!(long.reason(), MisnamedKind::Long);
    }

    #[test]
    fn a_step_holds_no_slash_and_no_control_character() {
        assert!(step("charge the card").is_ok());
        assert_eq!(step("a/b").unwrap_err().at(), 1);
        assert_eq!(step("a\nb").unwrap_err().reason(), MisnamedKind::Byte);
        assert_eq!(step("").unwrap_err().reason(), MisnamedKind::Empty);
        assert!(step(&"é".repeat(MOST_STEP_BYTES / 2)).is_ok());
        let long = step(&"a".repeat(MOST_STEP_BYTES + 1)).unwrap_err();
        assert_eq!(long.reason(), MisnamedKind::Long);
    }

    #[test]
    fn a_refusal_names_what_was_refused_and_where_and_never_the_byte() {
        let refused = WorkflowName::new("ab!").unwrap_err();
        assert_eq!(refused.kind(), "misnamed");
        assert_eq!(
            refused.to_string(),
            "a workflow's name holds a byte it may not at 2"
        );
        let empty = InstanceId::new("").unwrap_err();
        assert_eq!(empty.to_string(), "an instance's id is empty");
        let long = step(&"a".repeat(200)).unwrap_err();
        assert_eq!(long.to_string(), "a step's name is longer than 128 bytes");
        assert_eq!(
            lunarlight_said::Says::said(&refused).json(),
            r#"{"id":"workflow.misnamed.byte","arguments":{"name":{"id":"workflow.named.workflow","arguments":{}},"at":2}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&empty).json(),
            r#"{"id":"workflow.misnamed.empty","arguments":{"name":{"id":"workflow.named.instance","arguments":{}}}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&long).json(),
            r#"{"id":"workflow.misnamed.long","arguments":{"name":{"id":"workflow.named.step","arguments":{}},"most":128}}"#
        );
        let names: Vec<&str> = [MisnamedKind::Empty, MisnamedKind::Long, MisnamedKind::Byte]
            .into_iter()
            .map(MisnamedKind::name)
            .collect();
        assert_eq!(names, ["empty", "long", "byte"]);
    }
}
