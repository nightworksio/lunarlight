//! `Lunarlight\Http\…`: HTTP's values as the crate reads and writes them,
//! over the crate.
//!
//! A header, a cookie, an `Authorization`, a form and a link's target may
//! each carry a credential, so each is held as the crate holds it, in a
//! `SecretText` or a `Secret`: an object that holds one shows its
//! redaction in every dump, has no string, cannot be serialised, and
//! gives the value only through a method whose name says so, and every
//! parameter that may carry one is a `SensitiveParameter`, which no trace
//! shows. What carries none, a host name, a media type, a base and a
//! target's path, is a plain value, a read-only property served by a
//! getter.
//!
//! A refusal names its fault, and the byte it is at where it has one, and
//! never the text it was read from, in the crate's words. A jar is told
//! the time by the clock it was given, the extension's own or PSR-20's,
//! each time it keeps or offers a cookie.

mod authorization;
mod base;
mod cookie;
mod date;
mod errors;
mod form;
mod headers;
mod host;
mod idempotency;
mod jar;
mod link;
mod local;
mod media;
mod method;
mod percent;
mod proxy;
mod range;
mod reference;
pub(crate) mod refusal;
mod structured;
mod target;
mod template;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::exception::PhpResult;
use ext_php_rs::types::{ZendHashTable, Zval};

pub(crate) use authorization::{Authorization, HeaderCredential};
pub(crate) use base::{Base, Plain};
pub(crate) use cookie::{Cookies, SameSite, SetCookie};
pub(crate) use date::HttpDate;
pub(crate) use errors::{
    AuthorityError, AuthorityFault, BaseError, BaseFault, ByteRangeError, ByteRangeKind,
    CookieError, CookieKind, CredentialError, CredentialKind, FillError, FillFault, FormError,
    FormKind, HeaderError, HeaderKind, HostNameError, HostNameFault, IdempotencyKeyError,
    IdempotencyKeyKind, JarError, JarKind, LinkError, LinkFault, NotHere, NotHereKind,
    PercentError, PercentKind, StructuredError, StructuredFault, TargetError, TargetKind,
    TemplateError, TemplateFault,
};
pub(crate) use form::{Form, FormLimits};
pub(crate) use headers::Headers;
pub(crate) use host::HostName;
pub(crate) use idempotency::IdempotencyKey;
pub(crate) use jar::{Jar, Scope};
pub(crate) use link::{Link, WrittenLink};
pub(crate) use local::Listening;
pub(crate) use media::{MediaReading, MediaType};
pub(crate) use method::Method;
pub(crate) use percent::Percent;
pub(crate) use proxy::{Client, Forwarding, Proxy};
pub(crate) use range::{ByteRange, ByteRanges, ContentRange, Part, RangeAnswer};
pub(crate) use reference::Reference;
pub(crate) use structured::{Bare, InnerList, Item, Structured};
pub(crate) use target::Target;
pub(crate) use template::PathTemplate;

use crate::cases;
use crate::failure;
use crate::secret::{Secret, SecretText};

/// The classes of the component. Its enums are registered when PHP starts
/// the extension, as `startup` says.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<HeaderError>()
        .class::<HostNameError>()
        .class::<CredentialError>()
        .class::<PercentError>()
        .class::<CookieError>()
        .class::<JarError>()
        .class::<StructuredError>()
        .class::<LinkError>()
        .class::<TargetError>()
        .class::<BaseError>()
        .class::<AuthorityError>()
        .class::<IdempotencyKeyError>()
        .class::<FormError>()
        .class::<TemplateError>()
        .class::<FillError>()
        .class::<ByteRangeError>()
        .class::<NotHere>()
        .class::<Headers>()
        .class::<HostName>()
        .class::<HttpDate>()
        .class::<Authorization>()
        .class::<HeaderCredential>()
        .class::<Percent>()
        .class::<MediaType>()
        .class::<Structured>()
        .class::<Bare>()
        .class::<Item>()
        .class::<InnerList>()
        .class::<Link>()
        .class::<WrittenLink>()
        .class::<Reference>()
        .class::<Target>()
        .class::<Base>()
        .class::<IdempotencyKey>()
        .class::<FormLimits>()
        .class::<Form>()
        .class::<PathTemplate>()
        .class::<ByteRange>()
        .class::<ByteRanges>()
        .class::<Part>()
        .class::<ContentRange>()
        .class::<RangeAnswer>()
        .class::<Client>()
        .class::<Proxy>()
        .class::<Listening>()
        .class::<SetCookie>()
        .class::<Cookies>()
        .class::<Jar>()
}

/// Registers the component's enums, whose cases are named as every
/// language names them, `Empty` among them, which `#[php_enum]` refuses.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let steps: &[fn() -> ext_php_rs::error::Result<()>] = &[
        cases::plain::<HeaderKind>,
        cases::plain::<HostNameFault>,
        cases::plain::<CredentialKind>,
        cases::plain::<PercentKind>,
        cases::plain::<CookieKind>,
        cases::plain::<JarKind>,
        cases::plain::<StructuredFault>,
        cases::plain::<LinkFault>,
        cases::plain::<TargetKind>,
        cases::plain::<BaseFault>,
        cases::plain::<AuthorityFault>,
        cases::plain::<IdempotencyKeyKind>,
        cases::plain::<FormKind>,
        cases::plain::<TemplateFault>,
        cases::plain::<FillFault>,
        cases::plain::<ByteRangeKind>,
        cases::plain::<NotHereKind>,
        cases::plain::<MediaReading>,
        cases::plain::<SameSite>,
        cases::plain::<Scope>,
        cases::plain::<Plain>,
        cases::plain::<Method>,
        cases::plain::<Forwarding>,
    ];
    steps.iter().try_for_each(|step| step())
}

#[cfg(feature = "problem")]
/// What an error PHP made with no constructor explains itself as, which
/// PHP never makes of a final class of an extension: that it was not made
/// by the extension, so nothing it says can be told.
pub(crate) fn unmade(code: &crate::problem::Code) -> crate::problem::Problem {
    crate::problem::Problem::of(lunarlight_problem::Problem::new(
        code.held(),
        "The error was not made by the extension.",
        "It says nothing of what went wrong.",
        "Catch the error the extension throws, and explain that one.",
    ))
}

/// The value an object PHP made with no constructor would hold, which
/// PHP never makes of a final class of an extension.
///
/// # Errors
///
/// An `Error` where it holds none.
pub(crate) fn held<T>(value: Option<&T>) -> PhpResult<&T> {
    value.ok_or_else(crate::thrown::unmade_object)
}

/// What `read` gives of the value `value` holds, as PHP's text: one place
/// for every getter that hands a text of a value over as it is written.
///
/// # Errors
///
/// As `held()`.
pub(crate) fn text_from<T>(value: Option<&T>, read: impl FnOnce(&T) -> &str) -> PhpResult<String> {
    held(value).map(|value| read(value).to_owned())
}

/// As `text_from()`, of a text a value may not have.
///
/// # Errors
///
/// As `held()`.
pub(crate) fn maybe_text_from<T>(
    value: Option<&T>,
    read: impl FnOnce(&T) -> Option<&str>,
) -> PhpResult<Option<String>> {
    held(value).map(|value| read(value).map(str::to_owned))
}

/// Each name and value of `pairs`, as a list of two-member arrays: what a
/// list of headers, of a form's fields or of a link's parameters is in
/// PHP, in its order.
///
/// # Errors
///
/// Memory for the arrays.
pub(crate) fn listed<V: ext_php_rs::convert::IntoZval>(
    pairs: impl IntoIterator<Item = (String, V)>,
) -> PhpResult<ZBox<ZendHashTable>> {
    let mut listed = ZendHashTable::new();
    for (name, value) in pairs {
        let mut pair = ZendHashTable::new();
        pair.push(name)?;
        pair.push(value)?;
        listed.push(pair)?;
    }
    Ok(listed)
}

/// `secret` as PHP's `Secret`.
pub(crate) fn secret(secret: &lunarlight_secret::Secret<String>) -> Zval {
    Secret::object(secret)
}

/// `text` as PHP's `SecretText`.
pub(crate) const fn secret_text(text: lunarlight_secret::SecretText) -> SecretText {
    SecretText(text)
}

/// Each member of `given`, a list of pairs PHP handed over, as its two
/// members.
///
/// # Errors
///
/// A `TypeError` where a member is not a list of two.
pub(crate) fn pairs_of(given: &ZendHashTable) -> PhpResult<Vec<(&Zval, &Zval)>> {
    given
        .values()
        .map(|pair| {
            let pair = pair
                .array()
                .filter(|pair| pair.len() == 2)
                .ok_or_else(|| failure::type_error("each is a pair of a name and a value"))?;
            let mut members = pair.values();
            members
                .next()
                .zip(members.next())
                .ok_or_else(|| failure::type_error("each is a pair of a name and a value"))
        })
        .collect()
}

/// `value` as text, which it has to be.
///
/// # Errors
///
/// A `TypeError` where it is not a string of UTF-8, which says nothing of
/// it.
pub(crate) fn text_of(value: &Zval) -> PhpResult<String> {
    value
        .str()
        .map(str::to_owned)
        .ok_or_else(|| failure::type_error("a text of UTF-8 was expected"))
}

/// `value` as the value of the header `name`: itself where it is a
/// `Secret` or a `SecretText`, and a text as a received one is held, a
/// secret but where `name` is a header known to carry none, such as
/// `Content-Type`. A token handed over as a plain text is then never shown
/// by a dump of the headers it is in, which says nothing of which header it
/// rides in.
///
/// # Errors
///
/// As `SecretText::of()` refuses it.
pub(crate) fn header_value_of(
    name: &str,
    value: &Zval,
) -> PhpResult<lunarlight_secret::SecretText> {
    let Some(text) = value.str() else {
        return SecretText::of(value).map(|text| text.0);
    };
    let held = lunarlight_http::Headers::received([(name, text)]);
    Ok(held.into_iter().next().map_or_else(
        || lunarlight_secret::SecretText::secret(lunarlight_secret::Secret::new(text.to_owned())),
        |(_, value)| value.clone(),
    ))
}
