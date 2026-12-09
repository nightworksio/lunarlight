//! Layer 0, base: a closed set of values, each written as one name and
//! found again by it.
//!
//! A format, a language, a casing, a forge: a component lists the values
//! it knows as an enum, writes each as one name, the same in every language
//! and in the vectors, and reads a name a caller or a file wrote back into
//! its value. Finding the value is the same three lines for every such set,
//! and a set that writes them its own way finds a name another set would
//! not. [`named!`] writes them once, from what the set already has: its
//! values in a constant `ALL`, and a method `name` that writes one.
//!
//! ```
//! #[derive(Debug, Clone, Copy, PartialEq, Eq)]
//! pub enum Shape {
//!     Round,
//!     Square,
//! }
//!
//! impl Shape {
//!     /// Every shape.
//!     pub const ALL: [Self; 2] = [Self::Round, Self::Square];
//!
//!     /// The shape's name.
//!     #[must_use]
//!     pub const fn name(self) -> &'static str {
//!         match self {
//!             Self::Round => "round",
//!             Self::Square => "square",
//!         }
//!     }
//! }
//!
//! lunarlight_named::named!(Shape);
//!
//! assert_eq!(Shape::named("square"), Some(Shape::Square));
//! assert_eq!(Shape::named("Square"), None);
//! ```
//!
//! `ALL` stays an array and `name` a `const fn` of the set's own, so a set
//! keeps what it had and gains only `named`: nothing has to bring a trait
//! into scope to call it.

#![forbid(unsafe_code)]
// Nothing here counts; the lint keeps it so, as in every core crate.
#![deny(clippy::arithmetic_side_effects)]

/// Writes `named` for the closed set `$set`: the value of
/// `$set::ALL` whose `name()` is the name asked for, where one is.
///
/// Names are compared as they are written, case included: a name is the
/// one spelling every language and every vector writes, and a second
/// spelling taken would be a second name.
///
/// `$set` has an associated constant `ALL`, an array or a slice of every
/// value, and a method `name(self) -> &'static str`.
#[macro_export]
macro_rules! named {
    ($set:ty) => {
        impl $set {
            /// The value whose name is `name`, where one is. Names are
            /// compared as they are written, case included.
            #[must_use]
            pub fn named(name: &str) -> ::core::option::Option<Self> {
                Self::ALL.into_iter().find(|value| value.name() == name)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Shape {
        Round,
        Square,
        Square2,
    }

    impl Shape {
        const ALL: [Self; 3] = [Self::Round, Self::Square, Self::Square2];

        const fn name(self) -> &'static str {
            match self {
                Self::Round => "round",
                Self::Square => "square",
                Self::Square2 => "square_2",
            }
        }
    }

    crate::named!(Shape);

    #[test]
    fn every_value_is_found_by_its_name_and_no_other_text() {
        for shape in Shape::ALL {
            assert_eq!(Shape::named(shape.name()), Some(shape));
        }
        for other in ["", "Round", "ROUND", "round ", " round", "squar", "square_"] {
            assert_eq!(Shape::named(other), None, "{other:?}");
        }
    }
}
