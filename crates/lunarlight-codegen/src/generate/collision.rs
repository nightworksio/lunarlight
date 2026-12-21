//! Two names of a schema that a language writes alike.

use std::fmt;

/// Two names a [`Generator`](crate::Generator)'s language writes alike, so
/// that the second has none of its own: `pet-owner` and `petOwner` are both
/// `PetOwner` as a type, and both `pet_owner` as a field in Rust.
///
/// Each is said as the schema writes it. A type written in place has no name
/// there, and is said by where it is: `Pet owner` is what the field `owner`
/// of the type `Pet` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collision {
    name: String,
    within: Option<String>,
    first: Option<String>,
    second: String,
}

impl Collision {
    /// That `second`, in the type `within` where it is a field or a value of
    /// one, is written `name`, as `first` is, or as a file the generator
    /// writes for itself is where there is no `first`.
    pub(super) const fn new(
        name: String,
        within: Option<String>,
        first: Option<String>,
        second: String,
    ) -> Self {
        Self {
            name,
            within,
            first,
            second,
        }
    }

    /// The name both are written by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The type both are in, by the name it is written by, where they are
    /// two of its fields or of its values, and none where they are types.
    #[must_use]
    pub fn within(&self) -> Option<&str> {
        self.within.as_deref()
    }

    /// The one that has the name, and none where the generator keeps it for
    /// a file of its own, as it does `mod.rs` and `index.ts`.
    #[must_use]
    pub fn first(&self) -> Option<&str> {
        self.first.as_deref()
    }

    /// The one that has none.
    #[must_use]
    pub fn second(&self) -> &str {
        &self.second
    }
}

impl fmt::Display for Collision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            name,
            within,
            first,
            second,
        } = self;
        if let Some(within) = within {
            write!(formatter, "in `{within}`, ")?;
        }
        match first {
            Some(first) => write!(formatter, "`{name}` names both `{first}` and `{second}`"),
            None => write!(
                formatter,
                "`{name}`, which names `{second}`, is written to a file the generator keeps"
            ),
        }
    }
}

/// Every name of a schema that a [`Generator`](crate::Generator)'s language
/// writes as it writes another, for which it writes no file.
///
/// A name that is numbered instead is one no schema holds, and which of two
/// takes the number can change as a third is added, so that a client's code
/// names another type than it did. [`Generator::numbered`] numbers them for
/// a caller whose schema is not its own to change.
///
/// [`Generator::numbered`]: crate::Generator::numbered
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collided {
    collisions: Vec<Collision>,
}

impl Collided {
    /// That `collisions` are found, one at least.
    #[must_use]
    pub const fn new(collisions: Vec<Collision>) -> Self {
        Self { collisions }
    }

    /// Each of them, in the order they are found: the model's own types, then
    /// what each holds.
    #[must_use]
    pub fn collisions(&self) -> &[Collision] {
        &self.collisions
    }

    /// Its kind, `collided`, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "collided"
    }
}

impl fmt::Display for Collided {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, collision) in self.collisions.iter().enumerate() {
            if at > 0 {
                formatter.write_str("; ")?;
            }
            write!(formatter, "{collision}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Collided {}
