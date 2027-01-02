//! Enums whose cases are named as PHP's types or its words, as
//! `Lunarlight\Cbor\Shape`'s `Array` and `Lunarlight\Json\RpcFlaw`'s
//! `Empty`.
//!
//! `#[php_enum]` refuses a case named as one of PHP's types, `Array`,
//! `Float`, `Bool` or `Null`, or as one of its words, `Empty`, which PHP
//! itself takes as the name of a case: a case is a constant of its enum,
//! never a type or a word of the language. [`enumeration!`] makes such an
//! enum what `#[php_enum]` makes of any other, the class and its cases, by
//! the names given them.

use ext_php_rs::class::RegisteredClass;
use ext_php_rs::error::Error;
use ext_php_rs::flags::DataType;

/// Makes `$enum` a PHP enum named `$class`, with each variant the case of
/// the name given it, and of the value given it where the enum is backed,
/// as `#[php_enum]` does: a backed enum is read from the name of a case's
/// value, and turns into it. An object PHP makes with no constructor holds
/// the `default`, where one is given. It is registered as any other,
/// through `cases::register`.
macro_rules! enumeration {
    (
        $(#[$doc:meta])*
        $enum:ident = $class:literal, $(default $default:ident,)?
        [$($(#[$case:meta])* $variant:ident = $name:literal $(: $value:literal)?),+ $(,)?]
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $enum {
            $($(#[$case])* $variant,)+
        }

        $(
            /// The case an object PHP makes with no constructor holds, which
            /// PHP never makes of a final class of an extension.
            impl Default for $enum {
                fn default() -> Self {
                    Self::$default
                }
            }
        )?

        $crate::enumeration::enumeration!(@class $enum, $class, [$($variant = $name $(: $value)?),+]);
        $crate::enumeration::enumeration!(@values $enum, [$($variant $(: $value)?),+]);
    };
    // The case of a value, and the value of a case, where the enum is
    // backed, as `#[php_enum]` writes them.
    (@values $enum:ident, [$($variant:ident: $value:literal),+]) => {
        impl TryFrom<&'static str> for $enum {
            type Error = ();

            fn try_from(value: &'static str) -> Result<Self, ()> {
                [$(($value, Self::$variant)),+]
                    .into_iter()
                    .find_map(|(named, case)| (named == value).then_some(case))
                    .ok_or(())
            }
        }

        impl From<$enum> for &'static str {
            fn from(case: $enum) -> Self {
                match case {
                    $($enum::$variant => $value,)+
                }
            }
        }
    };
    (@values $enum:ident, [$($variant:ident),+]) => {};
    (@class $enum:ident, $class:literal, [$($variant:ident = $name:literal $(: $value:literal)?),+]) => {
        impl ::ext_php_rs::class::RegisteredClass for $enum {
            const CLASS_NAME: &'static str = $class;
            const BUILDER_MODIFIER: Option<
                fn(::ext_php_rs::builders::ClassBuilder) -> ::ext_php_rs::builders::ClassBuilder,
            > = None;
            const EXTENDS: Option<::ext_php_rs::class::ClassEntryInfo> = None;
            const IMPLEMENTS: &'static [::ext_php_rs::class::ClassEntryInfo] = &[];
            const FLAGS: ::ext_php_rs::flags::ClassFlags = ::ext_php_rs::flags::ClassFlags::Enum;

            fn get_metadata() -> &'static ::ext_php_rs::class::ClassMetadata<Self> {
                static METADATA: ::ext_php_rs::class::ClassMetadata<$enum> =
                    ::ext_php_rs::class::ClassMetadata::new(&[]);
                &METADATA
            }

            fn method_builders() -> Vec<(
                ::ext_php_rs::builders::FunctionBuilder<'static>,
                ::ext_php_rs::flags::MethodFlags,
            )> {
                Vec::new()
            }

            fn constructor() -> Option<::ext_php_rs::class::ConstructorMeta<Self>> {
                None
            }

            fn constants() -> &'static [(
                &'static str,
                &'static dyn ::ext_php_rs::convert::IntoZvalDyn,
                ::ext_php_rs::describe::DocComments,
                ::ext_php_rs::flags::ConstantFlags,
            )] {
                &[]
            }
        }

        impl ::ext_php_rs::enum_::RegisteredEnum for $enum {
            const CASES: &'static [::ext_php_rs::enum_::EnumCase] = &[$(
                ::ext_php_rs::enum_::EnumCase {
                    name: $name,
                    discriminant: $crate::enumeration::enumeration!(@backed $($value)?),
                    docs: &[],
                },
            )+];

            fn from_name(name: &str) -> ::ext_php_rs::error::Result<Self> {
                $crate::enumeration::named(name, &[$(($name, Self::$variant)),+])
            }

            fn to_name(&self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }
        }
    };
    // The value of a case of a backed enum, the string given it, or none
    // for a case of an enum that is not backed.
    (@backed $value:literal) => {
        Some(::ext_php_rs::enum_::Discriminant::String($value))
    };
    (@backed) => {
        None
    };
}

pub(crate) use enumeration;

/// The case of `cases`, each given with its name, that `name` names: the
/// case of `T` a case PHP hands over is, read by its name.
///
/// # Errors
///
/// `Error::ZvalConversion` where no case has that name, as the case is
/// then one of another enum.
pub(crate) fn named<T: Copy + RegisteredClass>(
    name: &str,
    cases: &[(&str, T)],
) -> Result<T, Error> {
    let case = cases.iter().find(|(named, _)| *named == name);
    case.map(|&(_, case)| case)
        .ok_or(Error::ZvalConversion(DataType::object(T::CLASS_NAME)))
}

#[cfg(all(debug_assertions, says))]
mod declared;
#[cfg(all(debug_assertions, says))]
pub(crate) use declared::tests;
