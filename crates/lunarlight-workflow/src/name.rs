//! The name of a workflow, the id of an instance of it and the name of a
//! step, each held to what every host takes.

use std::fmt;

use lunarlight_named::{HeldKind, held};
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
    /// [`WorkflowNameError`] where it is empty, longer than [`MOST_NAME_BYTES`], or
    /// holds a byte it may not, naming where.
    pub fn new(name: &str) -> Result<Self, WorkflowNameError> {
        let takes = |at: usize, byte: u8| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || (at > 0 && byte == b'-')
        };
        held(name, MOST_NAME_BYTES, takes)
            .map_err(|refused| WorkflowNameError::of(Named::Workflow, refused))?;
        Ok(Self(name.to_owned()))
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
    /// [`WorkflowNameError`] where it is empty, longer than [`MOST_ID_BYTES`], or
    /// holds a byte it may not, naming where.
    pub fn new(id: &str) -> Result<Self, WorkflowNameError> {
        let takes = |at: usize, byte: u8| {
            byte.is_ascii_alphanumeric() || byte == b'_' || (at > 0 && byte == b'-')
        };
        held(id, MOST_ID_BYTES, takes)
            .map_err(|refused| WorkflowNameError::of(Named::Instance, refused))?;
        Ok(Self(id.to_owned()))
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
pub(crate) fn step(name: &str) -> Result<(), WorkflowNameError> {
    let takes = |_: usize, byte: u8| !byte.is_ascii_control() && byte != b'/';
    held(name, MOST_STEP_BYTES, takes)
        .map_err(|refused| WorkflowNameError::of(Named::Step, refused))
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
pub struct WorkflowNameError {
    of: Named,
    reason: HeldKind,
    at: usize,
}

impl WorkflowNameError {
    /// `of` refused as `named`'s [`held`] says why and where.
    fn of(of: Named, (reason, at): (HeldKind, usize)) -> Self {
        Self { of, reason, at }
    }

    /// The error's kind, `misnamed`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "misnamed"
    }

    /// Why, as one of a few kinds: `named`'s, `empty`, `too_long` or
    /// `character`, as every name a component keeps is refused.
    #[must_use]
    pub const fn reason(&self) -> HeldKind {
        self.reason
    }

    /// The byte it was refused at: the first it may not hold, the bound
    /// where it is too long, and 0 where it is empty.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl WorkflowNameError {
    fn message(&self) -> Message<'static> {
        let name = match self.of {
            Named::Workflow => messages::named_workflow(),
            Named::Instance => messages::named_instance(),
            Named::Step => messages::named_step(),
        };
        match self.reason {
            HeldKind::Empty => messages::misnamed_empty(&name).into_owned(),
            HeldKind::TooLong => messages::misnamed_too_long(&name, self.at).into_owned(),
            // A byte it may not hold, and a kind `named` comes to name
            // after this was written, is refused at its place.
            _ => messages::misnamed_character(&name, self.at).into_owned(),
        }
    }
}

lunarlight_said::says!(WorkflowNameError);

impl std::error::Error for WorkflowNameError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workflow_is_named_in_lower_case_letters_digits_and_hyphens() {
        assert_eq!(WorkflowName::new("orders-2").unwrap().as_str(), "orders-2");
        assert_eq!(WorkflowName::new("orders").unwrap().to_string(), "orders");
        let refused = |name: &str| WorkflowName::new(name).unwrap_err();
        assert_eq!(refused("").reason(), HeldKind::Empty);
        assert_eq!(refused("Orders").reason(), HeldKind::Character);
        assert_eq!(refused("-orders").at(), 0);
        assert_eq!(refused("my_orders").at(), 2);
        let long = refused(&"a".repeat(MOST_NAME_BYTES + 1));
        assert_eq!(
            (long.reason(), long.at()),
            (HeldKind::TooLong, MOST_NAME_BYTES)
        );
        assert!(WorkflowName::new(&"a".repeat(MOST_NAME_BYTES)).is_ok());
    }

    #[test]
    fn an_instance_is_known_by_letters_digits_underscores_and_hyphens() {
        assert_eq!(InstanceId::new("_Order-7").unwrap().as_str(), "_Order-7");
        assert_eq!(InstanceId::new("a").unwrap().to_string(), "a");
        assert_eq!(
            InstanceId::new("-a").unwrap_err().reason(),
            HeldKind::Character
        );
        assert_eq!(InstanceId::new("a b").unwrap_err().at(), 1);
        assert!(InstanceId::new(&"a".repeat(MOST_ID_BYTES)).is_ok());
        let long = InstanceId::new(&"a".repeat(MOST_ID_BYTES + 1)).unwrap_err();
        assert_eq!(long.reason(), HeldKind::TooLong);
    }

    #[test]
    fn a_step_holds_no_slash_and_no_control_character() {
        assert!(step("charge the card").is_ok());
        assert_eq!(step("a/b").unwrap_err().at(), 1);
        assert_eq!(step("a\nb").unwrap_err().reason(), HeldKind::Character);
        assert_eq!(step("").unwrap_err().reason(), HeldKind::Empty);
        assert!(step(&"é".repeat(MOST_STEP_BYTES / 2)).is_ok());
        let long = step(&"a".repeat(MOST_STEP_BYTES + 1)).unwrap_err();
        assert_eq!(long.reason(), HeldKind::TooLong);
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
            r#"{"id":"workflow.misnamed.character","arguments":{"name":{"id":"workflow.named.workflow","arguments":{}},"at":2}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&empty).json(),
            r#"{"id":"workflow.misnamed.empty","arguments":{"name":{"id":"workflow.named.instance","arguments":{}}}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&long).json(),
            r#"{"id":"workflow.misnamed.too_long","arguments":{"name":{"id":"workflow.named.step","arguments":{}},"most":128}}"#
        );
        let reasons = [empty.reason(), long.reason(), refused.reason()];
        assert_eq!(
            reasons.map(HeldKind::name),
            ["empty", "too_long", "character"]
        );
    }
}
