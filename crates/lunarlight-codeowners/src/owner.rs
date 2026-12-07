//! An owner a line names, by what it names.

use std::fmt;

/// An owner a CODEOWNERS line names, as its forge writes it.
///
/// What an owner is depends on the forge: `@name` is a person on GitHub
/// and Forgejo, and on GitLab a person or a top-level group, which the file
/// alone does not tell apart. Each kind says only what the file says.
///
/// Whether the owner exists, and may own anything, is the forge's to say:
/// a forge leaves out an owner it does not know, and this reader cannot ask.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    /// A person by login: `@login` on GitHub and Forgejo.
    User(String),
    /// An organisation's team: `@org/team` on GitHub and Forgejo.
    Team(String),
    /// A GitLab group or subgroup: `@group/subgroup`.
    Group(String),
    /// A GitLab `@name`: a person or a top-level group.
    Name(String),
    /// A person by email address.
    Email(String),
    /// A GitLab role, `@@developer`, `@@maintainer` or `@@owner`, which
    /// GitLab also reads with an `s` and in any case.
    Role(String),
}

impl Owner {
    /// The owner as its forge writes it: `@octocat`, `@org/team`,
    /// `docs@example.com`, `@@maintainer`. A Forgejo owner written without
    /// its `@` gains one, as Forgejo reads it either way.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::User(written)
            | Self::Team(written)
            | Self::Group(written)
            | Self::Name(written)
            | Self::Email(written)
            | Self::Role(written) => written,
        }
    }

    /// The owner's kind in `snake_case`: `user`, `team`, `group`, `name`,
    /// `email` or `role`, what a vector writes.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::User(_) => "user",
            Self::Team(_) => "team",
            Self::Group(_) => "group",
            Self::Name(_) => "name",
            Self::Email(_) => "email",
            Self::Role(_) => "role",
        }
    }
}

/// Shows the owner as its forge writes it.
impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
