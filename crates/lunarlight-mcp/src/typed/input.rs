//! A call's arguments, read as a type of the application's.

use std::any::type_name;
use std::fmt;

use lunarlight_json::Limits;
use lunarlight_json::strict::{self, Mark};
use serde::de::DeserializeOwned;

use super::gives::ToolError;

/// The arguments a client called a tool with, read as a `T`.
///
/// The tool is listed with the schema of `T`, and a call's arguments are held
/// to it before the tool runs, each `format` among it, so what a tool is
/// handed is what its schema says. Arguments that are off it are the tool's
/// own failure, which says where and by which keyword, so that an assistant
/// corrects them.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Input<T>(pub T);

/// The type it holds alone: its value is the client's, which may carry a
/// credential.
impl<T> fmt::Debug for Input<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Input({})", type_name::<T>())
    }
}

impl<T: DeserializeOwned> Input<T> {
    /// `arguments`, a JSON object that met the schema of `T`, read within
    /// `limits` with each member once.
    ///
    /// # Errors
    ///
    /// A [`ToolError`] no client reads where they are no `T`: they met its
    /// schema, so that is the application's to mend.
    pub fn read(arguments: &str, limits: Limits) -> Result<Self, ToolError> {
        let read = strict::unique(arguments, limits, Mark::Refused);
        read.map(Self).map_err(ToolError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::City;
    use super::*;

    #[test]
    fn arguments_are_read_as_the_type_with_each_member_once() {
        let read = |arguments| Input::<City>::read(arguments, Limits::new());
        let Input(City { city }) = read(r#"{"city":"Utrecht"}"#).unwrap();
        assert_eq!(city, "Utrecht");
        for off in [r#"{"city":3}"#, r#"{"city":"a","city":"b"}"#, "[]"] {
            assert_eq!(read(off).unwrap_err().kind(), "hidden", "{off}");
        }
        let short = Limits::new().bytes(8);
        assert!(Input::<City>::read(r#"{"city":"Utrecht"}"#, short).is_err());
    }

    #[test]
    fn it_prints_its_type_and_none_of_its_value() {
        let shown = format!("{:?}", Input("hunter2"));
        assert_eq!(shown, "Input(&str)");
    }
}
