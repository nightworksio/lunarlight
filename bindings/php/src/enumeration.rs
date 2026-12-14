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

/// Makes `$enum` a PHP enum named `$class`, with each variant the case of
/// the name given it, and of the value given it where the enum is backed,
/// as `#[php_enum]` does. It is registered as any other, through
/// `cases::register`.
macro_rules! enumeration {
    ($enum:ident, $class:literal, [$($variant:ident = $name:literal $(: $value:literal)?),+ $(,)?]) => {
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
                    discriminant: $crate::enumeration::backed(&[$($value)?]),
                    docs: &[],
                },
            )+];

            fn from_name(name: &str) -> ::ext_php_rs::error::Result<Self> {
                match name {
                    $($name => Ok(Self::$variant),)+
                    _ => Err(::ext_php_rs::error::Error::InvalidProperty {
                        property: name.to_owned(),
                    }),
                }
            }

            fn to_name(&self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }
        }
    };
}

pub(crate) use enumeration;

/// The value of a case of a backed enum, given as the one string of
/// `value`, or none for a case of an enum that is not backed.
pub(crate) const fn backed(value: &[&'static str]) -> Option<ext_php_rs::enum_::Discriminant> {
    match value {
        [value] => Some(ext_php_rs::enum_::Discriminant::String(value)),
        _ => None,
    }
}

#[cfg(any(feature = "cbor", feature = "ip", feature = "json", feature = "units"))]
/// The first of `cases` that `read` makes `reason` of, or none where the
/// crate refuses for a reason PHP has no case for yet: a crate's reasons
/// may grow.
pub(crate) fn case_of<C: Copy, R: PartialEq<W>, W: ?Sized>(
    cases: &[C],
    read: impl Fn(C) -> R,
    reason: &W,
) -> Option<C> {
    cases.iter().copied().find(|case| read(*case) == *reason)
}
