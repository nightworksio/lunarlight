//! How the component's enums and refusals are made: each enum a PHP enum
//! of the names every language gives its cases, and each refusal an
//! exception of the SPL class its kind of fault extends, holding the
//! crate's error, which it is explained by.
//!
//! The crate has some thirty of them, alike but for their names, so they
//! are written once here and named where each is declared; `socket`, whose
//! values are HTTP's, makes its own with them too. A refusal says
//! what the crate's error says and nothing of the text it was read from:
//! a header, a cookie, a target and a form may each carry a credential.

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
        $crate::http::refusal::crated!(read $enum, $into, [$($variant),+]);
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
        $crate::http::refusal::crated!(of_read $enum, $into, [$($variant),+]);
    };
    (
        $(#[$doc:meta])*
        $enum:ident = $class:literal, default $default:ident,
        [$($(#[$case:meta])* $variant:ident = $name:literal: $value:literal),+ $(,)?]
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $enum {
            $($(#[$case])* $variant,)+
        }

        /// The case an object PHP makes with no constructor holds, which
        /// PHP never makes of a final class of an extension.
        impl Default for $enum {
            fn default() -> Self {
                Self::$default
            }
        }

        $crate::enumeration::enumeration!($enum, $class, [$($variant = $name: $value),+]);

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

/// Makes the match between an enum of `kinds!` and the crate's enum
/// `$into`, whose cases have the same names: `read` the crate's case of
/// each, and `of_read` the case of each of the crate's.
macro_rules! crated {
    (read $enum:ident, $into:ty, [$($variant:ident),+]) => {
        impl $enum {
            /// The crate's case this one is.
            pub(crate) const fn read(self) -> $into {
                type Crated = $into;
                match self {
                    $(Self::$variant => Crated::$variant,)+
                }
            }
        }
    };
    (of_read $enum:ident, $into:ty, [$($variant:ident),+]) => {
        impl $enum {
            /// The case the crate's is.
            pub(crate) const fn of_read(read: $into) -> Self {
                type Crated = $into;
                match read {
                    $(Crated::$variant => Self::$variant,)+
                }
            }
        }
    };
}

pub(crate) use crated;

/// A refusal of the component, as an object PHP is handed rather than
/// thrown: a header that cannot be written, which a caller asks about.
pub(crate) trait Refusal: Sized + ext_php_rs::class::RegisteredClass {
    /// The crate's error it holds.
    type Error: std::fmt::Display;

    /// The refusal of `error`, saying what the crate says of it, or none
    /// where the crate names a kind PHP has no case for yet.
    fn made(error: Self::Error) -> Option<crate::thrown::Made<Self>>;

    /// The name the crate gives the kind of `error`, the same in every
    /// language.
    fn named(error: &Self::Error) -> &str;

    /// The crate's refusal, to be thrown. One of a kind PHP has no case
    /// for yet is an `Error` that names it, which no build of the
    /// extension's own crate makes: it is made before it is known to be
    /// needed, as a closure for it would be code no refusal runs.
    fn thrown(error: Self::Error) -> ext_php_rs::exception::PhpException {
        let unknown = crate::failure::uncased(Self::named(&error));
        Self::made(error).map_or(unknown, crate::thrown::Made::thrown)
    }
}

/// `error` as the object of its refusal, PHP's `null` where there is none.
///
/// # Errors
///
/// An `Error` where the crate names a kind PHP has no case for, which no
/// build of the extension's own crate does.
pub(crate) fn object<R: Refusal>(
    error: Option<R::Error>,
) -> Result<ext_php_rs::types::Zval, ext_php_rs::exception::PhpException> {
    use ext_php_rs::convert::IntoZval;
    let Some(error) = error else {
        return Ok(ext_php_rs::types::Zval::new());
    };
    let unknown = crate::failure::uncased(R::named(&error));
    let made = R::made(error).ok_or(unknown)?;
    let object = made.object()?;
    Ok(object.into_zval(false)?)
}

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

/// Makes `$class` the exception `$php`, a final class extending `$base`,
/// that holds the crate's `$error` and the `$reason` its kind is, with the
/// byte the fault is at where `at` is given, and the getters `with` gives
/// besides. Only the extension makes
/// one; where the extension carries `problem`, it explains itself as the
/// crate explains its error, and `Explain` and `PhpInterfaceExplain` are
/// in scope where it is made, as PHP's interface is bound by their names.
///
/// An error its crate says by a message of its catalog is given as `told`
/// rather than `of`, and its `said()` answers that message; one said in
/// words alone answers `null`.
macro_rules! refusal {
    (
        @said [$said:ident]
        $(#[$doc:meta])*
        $class:ident = $php:tt extends $base:ident $stub:tt,
        of $error:ty, reason $reason:ident $(, at $at:ident)? $(, with { $($with:tt)* })?
    ) => {
        $(#[$doc])*
        #[::ext_php_rs::prelude::php_class]
        #[php(name = $php)]
        #[php(extends(ce = $base, stub = $stub))]
        #[php(flags = ::ext_php_rs::flags::ClassFlags::Final
            .union(::ext_php_rs::flags::ClassFlags::NotSerializable)
            .union(::ext_php_rs::flags::ClassFlags::NoDynamicProperties))]
        #[php(no_constructor, modifier = thrown_by_factories)]
        #[derive(Default)]
        pub struct $class {
            pub(super) reason: $reason,
            pub(super) refusal: Option<$error>,
        }

        #[::ext_php_rs::prelude::php_impl]
        impl $class {
            /// What is wrong.
            #[php(getter)]
            pub fn get_reason(&self) -> $reason {
                self.reason
            }

            $(
                /// The byte the fault is at, the first being 0.
                #[php(getter)]
                pub fn get_at(&self) -> i64 {
                    self.refusal
                        .as_ref()
                        .map_or(0, |refusal| $crate::number::whole(refusal.$at()))
                }
            )?

            $($($with)*)?

            /// What is wrong.
            pub fn reason(&self) -> $reason {
                self.reason
            }

            /// What is wrong, in `snake_case`: the name of the reason, the
            /// same in every language.
            pub fn kind(&self) -> &'static str {
                $crate::http::refusal::Kind::value(self.reason)
            }
        }

        impl $crate::http::refusal::Refusal for $class {
            type Error = $error;

            fn named(error: &$error) -> &str {
                error.kind()
            }

            fn made(error: $error) -> Option<$crate::thrown::Made<Self>> {
                let reason = <$reason as $crate::http::refusal::Kind>::of(error.kind())?;
                let message = error.to_string();
                let said = $crate::http::refusal::said_of!($said, &error);
                Some($crate::thrown::Made {
                    said,
                    ..$crate::thrown::Made::new(
                        Self {
                            reason,
                            refusal: Some(error),
                        },
                        message,
                    )
                })
            }
        }

        /// The refusal turns into the problem its reader sees, under the
        /// code the caller gives it, as the crate explains it.
        #[cfg(feature = "problem")]
        #[::ext_php_rs::prelude::php_impl_interface]
        impl Explain for $class {
            fn explain(
                &self,
                code: &$crate::problem::Code,
            ) -> Result<$crate::problem::Problem, ::ext_php_rs::exception::PhpException> {
                let refusal = $crate::http::held(self.refusal.as_ref())?;
                Ok($crate::problem::explained(refusal, code))
            }
        }
    };
    (
        $(#[$doc:meta])*
        $class:ident = $php:tt extends $base:ident $stub:tt,
        told $error:ty, $($rest:tt)*
    ) => {
        $crate::http::refusal::refusal!(
            @said [Some]
            $(#[$doc])*
            $class = $php extends $base $stub,
            of $error, $($rest)*
        );
    };
    (
        $(#[$doc:meta])*
        $class:ident = $php:tt extends $base:ident $stub:tt,
        of $error:ty, $($rest:tt)*
    ) => {
        $crate::http::refusal::refusal!(
            @said [None]
            $(#[$doc])*
            $class = $php extends $base $stub,
            of $error, $($rest)*
        );
    };
}

pub(crate) use refusal;

/// What a refusal of `refusal!` said in no language: the message of its
/// crate's catalog it is said by, or none for one said in words alone.
macro_rules! said_of {
    (Some, $error:expr) => {
        Some(::lunarlight_said::Says::said($error).into_owned())
    };
    (None, $error:expr) => {
        None
    };
}

pub(crate) use said_of;
