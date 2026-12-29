//! Layer 0, base: a closed set of values, each written as one name and
//! found again by it, the known name a misspelt one most likely meant, a
//! name split into its words and written in a case, and a name held to an
//! alphabet and a bound.
//!
//! A format, a language, a casing, a forge: a component lists the values
//! it knows as an enum, writes each as one name, the same in every language
//! and in the vectors, and reads a name a caller or a file wrote back into
//! its value.
//!
//! Finding the value is the same three lines for every such set, and a set
//! that writes them its own way finds a name another set would not.
//! [`named!`] writes them once, from what the set already has: its values in
//! a constant `ALL`, and a method `name` that writes one.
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
//! keeps what it had and gains only `named` and `nearest`: nothing has to
//! bring a trait into scope to call them.
//!
//! A name nobody knows is refused best with the name that was meant:
//! [`nearest`] finds it among any known names, within a [`Budget`] of
//! edits, and `Set::nearest` among a set's.
//!
//! [`within`] is the count under them: the edits between two texts
//! already split into characters, where they are at most a bound, in work
//! that grows with the bound and not with the square of the length.
//!
//! A budget and a distance are counted in characters, Unicode scalar
//! values, never in bytes; only ASCII's letters are compared without their
//! case; and of two names equally near, one the misspelt name is the start
//! of wins, and then the first listed.
//!
//! ```
//! use lunarlight_named::{Budget, nearest};
//!
//! let known = ["newCode", "trees", "uncovered"];
//! assert_eq!(nearest("newcode", known, Budget::STANDARD), Some("newCode"));
//! assert_eq!(nearest("tress", known, Budget::STANDARD), Some("trees"));
//! assert_eq!(nearest("workers", known, Budget::STANDARD), None);
//! ```
//!
//! A name is written in the case of whoever reads it: `user_id` in one
//! language is `userId` in the next, and a text is told from a name by its
//! being several words joined. [`words`] finds the words of a name however
//! it is written, and a [`Casing`] joins them again, so every component
//! that writes a name or asks whether a text is one splits it the same way.
//!
//! ```
//! use lunarlight_named::{Casing, words};
//!
//! assert_eq!(words("XMLHttpRequest"), ["XML", "Http", "Request"]);
//! assert_eq!(Casing::Snake.of("HTTPServer"), "http_server");
//! assert_eq!(Casing::Pascal.of("user_id"), "UserId");
//! ```
//!
//! A name a component keeps, a queue's or a workflow's, is held to the
//! bytes every host takes: [`held`] asks whether a text is one, not empty,
//! no longer than a bound, and each byte one an alphabet takes at its
//! place, and says why not as a [`HeldKind`], and where. So every
//! component refuses such a name for the same reasons, by the same words.
//!
//! ```
//! use lunarlight_named::{HeldKind, held};
//!
//! let lower = |_: usize, byte: u8| byte.is_ascii_lowercase();
//! assert_eq!(held("mail", 63, lower), Ok(()));
//! assert_eq!(held("Mail", 63, lower), Err((HeldKind::Character, 0)));
//! assert_eq!(HeldKind::TooLong.name(), "too_long");
//! ```
//!
//! The answers are in `vectors/named/`, for every implementation that
//! reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod casing;
mod held;
mod nearest;

pub use casing::{Casing, words};
pub use held::{HeldKind, held};
pub use nearest::{Budget, edits, nearest, within};

#[cfg(test)]
mod tables;

/// Writes `named` for the closed set `$set`: the value of
/// `$set::ALL` whose `name()` is the name asked for, where one is; and
/// `nearest`, the value whose name a misspelt one most likely meant.
///
/// Names are compared as they are written, case included: a name is the
/// one spelling every language and every vector writes, and a second
/// spelling taken would be a second name. `nearest` is for the message
/// that refuses a name, and never reads one: it says which name was
/// meant, and the caller still refuses what was written.
///
/// `$set` has an associated constant `ALL`, an array of every value, and a
/// method `name(self) -> &'static str`.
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

            /// The value whose name `name` most likely meant, within the
            /// standard budget of edits of `lunarlight_named`, where one is
            /// near enough: for a message that refuses `name`, never to
            /// read it as that value.
            #[must_use]
            pub fn nearest(name: &str) -> ::core::option::Option<Self> {
                let names = Self::ALL.map(|value| value.name());
                let meant = $crate::nearest(name, names, $crate::Budget::STANDARD)?;
                Self::ALL.into_iter().find(|value| value.name() == meant)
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

    #[test]
    fn a_misspelt_name_finds_the_value_it_meant_and_a_far_one_none() {
        assert_eq!(Shape::nearest("Round"), Some(Shape::Round));
        assert_eq!(Shape::nearest("squar"), Some(Shape::Square));
        assert_eq!(Shape::nearest("square_3"), Some(Shape::Square2));
        assert_eq!(Shape::nearest("SQUARE"), Some(Shape::Square));
        for far in ["", "oval", "triangle"] {
            assert_eq!(Shape::nearest(far), None, "{far:?}");
        }
    }
}
