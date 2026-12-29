//! Why a tool is not listed.

use std::error::Error;

use lunarlight_said::{Message, Says};

use crate::messages;

/// What is wrong with a tool that is not listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum McpErrorKind {
    /// Its name is not one the protocol asks for: 1 to 128 ASCII letters,
    /// digits, `_`, `-` and `.`.
    Name,
    /// The type of its arguments, or of what it gives, has no schema of an
    /// object.
    Schema,
    /// The server lists a tool of its name, or as many as its limits take.
    Unlisted,
}

impl McpErrorKind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 3] = [Self::Name, Self::Schema, Self::Unlisted];

    /// The kind's name, in `snake_case`: what a caller logs and matches on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Schema => "schema",
            Self::Unlisted => "unlisted",
        }
    }
}

/// What an error is of a library of ours: an error that says a message.
trait Because: Error + Says + Send + Sync {}

impl<E: Error + Says + Send + Sync> Because for E {}

/// A tool that is not listed: its name, as the application gave it, and
/// why. It says nothing of a request, as none was made.
#[derive(Debug)]
pub struct McpError {
    kind: McpErrorKind,
    tool: String,
    source: Option<Box<dyn Because>>,
}

impl McpError {
    /// The refusal of a tool whose name is `tool`, which is none.
    pub(super) fn name(tool: &str) -> Self {
        Self {
            kind: McpErrorKind::Name,
            tool: tool.to_owned(),
            source: None,
        }
    }

    /// The refusal of the tool `tool`, of `kind`, as `source` says.
    pub(super) fn of(
        kind: McpErrorKind,
        tool: &str,
        source: impl Error + Says + Send + Sync + 'static,
    ) -> Self {
        Self {
            kind,
            tool: tool.to_owned(),
            source: Some(Box::new(source)),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> McpErrorKind {
        self.kind
    }

    /// What is wrong, as the word [`McpErrorKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The tool's name.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }
}

impl McpError {
    fn message(&self) -> Message<'_> {
        let what = match self.kind {
            McpErrorKind::Name => messages::typed_name(&self.tool),
            McpErrorKind::Schema => messages::typed_schema(&self.tool),
            McpErrorKind::Unlisted => messages::typed_unlisted(&self.tool),
        };
        match self.source.as_deref() {
            Some(source) => lunarlight_said::joined::because(&what, source).into_owned(),
            None => what,
        }
    }
}

lunarlight_said::says!(McpError);

impl Error for McpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let source = self.source.as_ref()?;
        Some(&**source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_the_tool_and_why() {
        let named = McpError::name("a b");
        assert_eq!(
            named.to_string(),
            "the tool `a b` is not listed: its name is not one a tool has"
        );
        assert!(named.source().is_none());
        assert_eq!((named.reason(), named.tool()), (McpErrorKind::Name, "a b"));

        for (kind, why) in [
            (
                McpErrorKind::Schema,
                "a type of it has no schema of an object",
            ),
            (McpErrorKind::Unlisted, "the server does not take it"),
        ] {
            let because = crate::Error::new(crate::Reason::Duplicate);
            let source = because.to_string();
            let error = McpError::of(kind, "t", because);
            assert_eq!(error.kind(), kind.name());
            assert_eq!(
                error.to_string(),
                format!("the tool `t` is not listed: {why}: {source}")
            );
            assert_eq!(error.source().map(ToString::to_string), Some(source));
            assert_eq!(
                error.said().json(),
                format!(
                    r#"{{"id":"said.joined.because","arguments":{{"what":{{"id":"mcp.typed.{}","arguments":{{"tool":"t"}}}},"reason":{{"id":"mcp.reason.duplicate","arguments":{{}}}}}}}}"#,
                    kind.name()
                )
            );
        }
    }

    #[test]
    fn each_kind_has_a_name_of_its_own() {
        assert_eq!(
            McpErrorKind::ALL.map(McpErrorKind::name),
            ["name", "schema", "unlisted"]
        );
    }
}
