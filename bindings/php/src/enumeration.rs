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

#[cfg(all(
    debug_assertions,
    any(feature = "cbor", feature = "ip", feature = "units")
))]
pub(crate) use entries::tests;

#[cfg(all(
    debug_assertions,
    any(feature = "cbor", feature = "ip", feature = "units")
))]
/// A function a test calls, in a build with debug assertions alone, that
/// tells what each enum [`enumeration!`] makes declares besides its cases.
/// `cases::register` gives PHP an enum's cases and the methods it is handed,
/// and nothing else the enum declares: a constructor, which PHP lets no
/// enum have, or a constant would be passed over unseen, so the test holds
/// that none declares one.
mod entries {
    use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
    use ext_php_rs::class::RegisteredClass;
    use ext_php_rs::types::Zval;
    use ext_php_rs::zend::ExecuteData;

    use crate::cases;

    /// The function, under `Lunarlight\Native\Tests\`.
    pub(crate) fn tests(module: ModuleBuilder) -> ModuleBuilder {
        module.function(FunctionBuilder::new(
            "Lunarlight\\Native\\Tests\\declaredBesideCases",
            declared_beside_cases,
        ))
    }

    /// Each enum's name, with what it declares besides its cases.
    extern "C" fn declared_beside_cases(_: &mut ExecuteData, answered: &mut Zval) {
        crate::fault::caught(|| {
            let declared = vec![
                #[cfg(feature = "cbor")]
                beside_cases::<crate::cbor::Reason>(),
                #[cfg(feature = "cbor")]
                beside_cases::<crate::cbor::Shape>(),
                #[cfg(feature = "glob")]
                beside_cases::<crate::glob::Reason>(),
                #[cfg(feature = "ip")]
                beside_cases::<crate::ip::Reason>(),
                #[cfg(feature = "json")]
                beside_cases::<crate::json::RpcFlaw>(),
                #[cfg(feature = "units")]
                beside_cases::<crate::units::Reason>(),
                #[cfg(feature = "units")]
                beside_cases::<crate::units::TimeReason>(),
            ];
            cases::answer(answered, Ok(declared));
        });
    }

    /// `T`'s name, whether it has a constructor, and how many constants it
    /// declares.
    fn beside_cases<T: RegisteredClass>() -> String {
        let constructor = T::constructor().map_or("no", |_| "a");
        let constants = T::constants().len();
        let name = T::CLASS_NAME;
        format!("{name}: {constructor} constructor, {constants} constants")
    }
}
