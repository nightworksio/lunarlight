//! The component's enums: each a PHP enum of the names every language
//! gives its cases, and the match between it and the crate's enum of the
//! same cases.

/// Makes `$enum` a PHP enum of `$class`, each case of the name and the
/// value given it, the value being the name the crate's kind has in
/// every language. An enum of the component is registered through
/// `cases::plain` when PHP starts the extension, so a case may be named
/// as one of PHP's words, as `Empty` is.
///
/// Where the crate has an enum of the same cases, `into` it gives the
/// enum `read()`, the crate's case each one is, and `into_and_from` it
/// `of_read()` besides, the case each of the crate's is: each a match
/// that names every case, so that a case added to one side is a case the
/// build asks for on the other.
macro_rules! kinds {
    (
        $(#[$doc:meta])*
        $enum:ident = $class:literal, default $default:ident, into $into:ty,
        [$($(#[$case:meta])* $variant:ident = $name:literal: $value:literal),+ $(,)?]
    ) => {
        $crate::http::refusal::kinds!(
            $(#[$doc])*
            $enum = $class, default $default,
            [$($(#[$case])* $variant = $name: $value),+]
        );
        $crate::mirrored::mirrored!($enum, $into, read, [$($variant),+]);
    };
    (
        $(#[$doc:meta])*
        $enum:ident = $class:literal, default $default:ident, into_and_from $into:ty,
        [$($(#[$case:meta])* $variant:ident = $name:literal: $value:literal),+ $(,)?]
    ) => {
        $crate::http::refusal::kinds!(
            $(#[$doc])*
            $enum = $class, default $default, into $into,
            [$($(#[$case])* $variant = $name: $value),+]
        );
        $crate::mirrored::mirrored!($enum, $into, of_read, [$($variant),+]);
    };
    (
        $(#[$doc:meta])*
        $enum:ident = $class:literal, default $default:ident,
        [$($(#[$case:meta])* $variant:ident = $name:literal: $value:literal),+ $(,)?]
    ) => {
        $crate::enumeration::enumeration!(
            $(#[$doc])*
            $enum = $class, default $default,
            [$($(#[$case])* $variant = $name: $value),+]
        );

        /// A case as a default of a parameter is written in a stub.
        impl ext_php_rs::convert::StubLiteral for $enum {
            fn stub_literal(&self) -> String {
                let case = match self {
                    $(Self::$variant => $name,)+
                };
                format!("\\{}::{case}", $class)
            }
        }

        impl $crate::http::refusal::Kind for $enum {
            fn of(kind: &str) -> Option<Self> {
                [$(($value, Self::$variant)),+]
                    .into_iter()
                    .find_map(|(value, case)| (value == kind).then_some(case))
            }

            fn value(self) -> &'static str {
                match self {
                    $(Self::$variant => $value,)+
                }
            }
        }
    };
}

pub(crate) use kinds;

/// An enum of the component, between its cases and the names the crate
/// gives its kinds, the same in every language.
pub(crate) trait Kind: Sized {
    /// The case whose value is `kind`, the name the crate gives it, or
    /// none where the crate names a kind PHP has no case for yet: a
    /// crate's kinds may grow.
    fn of(kind: &str) -> Option<Self>;

    /// The name the crate gives the case.
    fn value(self) -> &'static str;
}
