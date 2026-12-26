//! Enums whose cases have methods, as `Lunarlight\Webhook\Timing::says()`.
//!
//! ext-php-rs registers a `#[php_enum]`'s cases and its static methods, but
//! it reads `$this` in a method as an object of its own classes, which a case
//! is not, so a method of a case cannot be written with `#[php_impl]`: every
//! call would throw. Each such method is a handler of its own instead,
//! registered with the enum's cases through ext-php-rs's `EnumBuilder` when
//! PHP starts the extension. The handler reads the case from `$this` by its
//! name, as `#[php_enum]` reads a case PHP hands over, and its arguments as
//! ext-php-rs reads a function's.

use ext_php_rs::builders::{EnumBuilder, FunctionBuilder};
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::enum_::RegisteredEnum;
#[cfg(any(
    feature = "codegen",
    feature = "crypto",
    feature = "locale",
    feature = "named",
    feature = "statement"
))]
use ext_php_rs::flags::DataType;
use ext_php_rs::flags::MethodFlags;
#[cfg(any(
    feature = "codegen",
    feature = "crypto",
    feature = "locale",
    feature = "named",
    feature = "statement",
    feature = "webhook"
))]
use ext_php_rs::{args::Arg, convert::FromZval};
#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "crypto",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "named",
    feature = "units",
    feature = "webhook"
))]
use ext_php_rs::{convert::FromZendObject, zend::ExecuteData};
#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "crypto",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "named",
    feature = "statement",
    feature = "units",
    feature = "webhook"
))]
use ext_php_rs::{convert::IntoZval, exception::PhpException, types::Zval};

#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "crypto",
    feature = "glob",
    feature = "ident",
    feature = "ip",
    feature = "schedule",
    feature = "secret",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
/// Registers the enum `T`, with its cases and `methods`, each of a case.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn register<T: RegisteredEnum + RegisteredClass>(
    methods: Vec<FunctionBuilder<'static>>,
) -> ext_php_rs::error::Result<()> {
    register_with::<T>(methods, Vec::new())
}

#[cfg(any(
    feature = "codegen",
    feature = "glob",
    feature = "http",
    feature = "schedule",
    feature = "secret",
    feature = "yaml"
))]
/// Registers the enum `T`, with its cases and no method: an enum whose
/// case is named as one of PHP's types or words, which `#[php_enum]`
/// refuses (`enumeration!`).
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn plain<T: RegisteredEnum + RegisteredClass>() -> ext_php_rs::error::Result<()> {
    register::<T>(Vec::new())
}

/// Registers the enum `T`, with its cases, `methods`, each a method of its
/// cases, and `statics`, each a static method of the enum, which reads no
/// `$this`.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn register_with<T: RegisteredEnum + RegisteredClass>(
    methods: Vec<FunctionBuilder<'static>>,
    statics: Vec<FunctionBuilder<'static>>,
) -> ext_php_rs::error::Result<()> {
    let mut builder = EnumBuilder::new(T::CLASS_NAME).docs(T::DOC_COMMENTS);
    for case in T::CASES {
        builder = builder.case(case);
    }
    for method in methods {
        builder = builder.method(method, MethodFlags::Public);
    }
    for method in statics {
        builder = builder.method(method, MethodFlags::Public.union(MethodFlags::Static));
    }
    builder
        .registration(|entry, arguments| {
            T::get_metadata().set_ce(entry);
            T::get_metadata().set_arg_info(arguments);
        })
        .register()
}

#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "crypto",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "named",
    feature = "units",
    feature = "webhook"
))]
/// The case a method was called on.
///
/// # Errors
///
/// An `Error` where `$this` is no case of `T`, which PHP never calls a
/// method of a case with.
pub(crate) fn this<T: RegisteredEnum>(call: &mut ExecuteData) -> Result<T, PhpException> {
    // Made before it is known to be needed, as PHP calls a method of a case
    // on a case, and a closure for it would be code no call runs.
    let none = crate::failure::failed("a method of a case", "it was called on none");
    let case = call
        .get_self()
        .and_then(|case| T::from_zend_object(case).ok());
    case.ok_or(none)
}

#[cfg(any(feature = "crypto", feature = "statement"))]
/// The parameter `bytes` of a method of an enum: bytes from someone else,
/// a file or what is hashed, which may be a key or a password, so no trace
/// shows it.
pub(crate) fn bytes() -> Arg<'static> {
    Arg::new("bytes", DataType::String).sensitive()
}

#[cfg(any(feature = "codegen", feature = "locale", feature = "named"))]
/// The parameter `text` of a method of a case: a string from someone
/// else, a name or a description, which no trace shows.
pub(crate) fn text() -> Arg<'static> {
    Arg::new("text", DataType::String).sensitive()
}

#[cfg(any(
    feature = "codegen",
    feature = "crypto",
    feature = "locale",
    feature = "named",
    feature = "statement",
    feature = "webhook"
))]
/// What `argument`, the parameter `name`, was given, as `T`.
///
/// # Errors
///
/// The `TypeError` ext-php-rs throws for a value of another type.
pub(crate) fn given<'a, T: FromZval<'a>>(
    argument: &'a mut Arg<'_>,
    name: &str,
) -> Result<T, PhpException> {
    argument
        .zval()
        .and_then(|value| T::from_zval(value.dereference()))
        .ok_or_else(|| invalid(name))
}

#[cfg(any(feature = "codegen", feature = "locale", feature = "webhook"))]
/// What `argument`, the parameter `name`, was given, as `T`, or nothing
/// where it was left out or given `null`.
///
/// # Errors
///
/// The `TypeError` ext-php-rs throws for a value of another type.
pub(crate) fn maybe<'a, T: FromZval<'a>>(
    argument: &'a mut Arg<'_>,
    name: &str,
) -> Result<Option<T>, PhpException> {
    match argument.zval() {
        Some(value) if !value.dereference().is_null() => T::from_zval(value.dereference())
            .map(Some)
            .ok_or_else(|| invalid(name)),
        _ => Ok(None),
    }
}

#[cfg(any(
    feature = "codegen",
    feature = "crypto",
    feature = "locale",
    feature = "named",
    feature = "statement",
    feature = "webhook"
))]
/// The `TypeError` ext-php-rs throws for an argument of another type.
pub(crate) fn invalid(name: &str) -> PhpException {
    PhpException::new(
        format!("Invalid value given for argument `{name}`."),
        0,
        ext_php_rs::zend::ce::type_error(),
    )
}

#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "crypto",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "named",
    feature = "statement",
    feature = "units",
    feature = "webhook"
))]
/// Hands PHP what a method answered: its value, or the exception it threw.
pub(crate) fn answer<T: IntoZval>(answered: &mut Zval, answer: Result<T, PhpException>) {
    let set = answer.and_then(|value| value.set_zval(answered, false).map_err(PhpException::from));
    if let Err(thrown) = set {
        thrown.throw();
    }
}
