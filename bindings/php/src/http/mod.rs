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
//!
//! A request and a response are values too, and nothing here sends one: a
//! flow an application writes, signed by a session, is sent through the
//! application's own sender, a callable, as the crate sends one through
//! its port.

mod authorization;
mod base;
mod caching;
mod coding;
mod conditional;
mod cookie;
mod csp;
mod date;
mod errors;
mod faults;
mod flow;
mod form;
pub(crate) mod headed;
mod headers;
mod host;
mod idempotency;
mod jar;
mod link;
mod local;
mod media;
mod method;
mod multipart;
mod next;
mod percent;
mod poll;
mod proxy;
mod range;
mod reference;
pub(crate) mod refusal;
mod refused;
mod request;
mod response;
mod retirement;
mod security;
mod session;
mod shown;
mod structured;
mod target;
mod template;
mod unanswered;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendHashTable, Zval};

pub(crate) use authorization::{Authorization, HeaderCredential};
pub(crate) use base::{Base, Plain};
pub(crate) use caching::{CacheControl, CacheControlError, CacheControlFault, CacheDirective};
pub(crate) use coding::ContentCoding;
pub(crate) use conditional::{Conditions, EntityTag, Revision, Weighed};
pub(crate) use cookie::{Cookies, SameSite, SetCookie};
pub(crate) use csp::{Csp, CspDirective, CspSource, Nonce};
pub(crate) use date::HttpDate;
pub(crate) use errors::{
    AuthorityError, AuthorityFault, BaseError, BaseFault, ByteRangeError, ByteRangeKind,
    CookieError, CookieKind, CredentialError, CredentialKind, FillError, FillFault, FormError,
    FormKind, HeaderError, HeaderKind, HostNameError, HostNameFault, IdempotencyKeyError,
    IdempotencyKeyKind, JarError, JarKind, LinkError, LinkFault, MultipartError, MultipartKind,
    NotHere, NotHereKind, PercentError, PercentKind, StructuredError, StructuredFault, TargetError,
    TargetKind, TemplateError, TemplateFault,
};
pub(crate) use faults::{
    CallError, CallKind, NextPageError, NextPageFault, PartError, PartKind, SessionError,
    SessionKind, Untaken,
};
pub(crate) use flow::Step;
pub(crate) use form::{Form, FormLimits};
pub(crate) use headed::headed;
pub(crate) use headers::Headers;
pub(crate) use host::HostName;
pub(crate) use idempotency::IdempotencyKey;
pub(crate) use jar::{Jar, Scope};
pub(crate) use link::{Link, WrittenLink};
pub(crate) use local::Listening;
pub(crate) use media::{MediaReading, MediaType};
pub(crate) use method::Method;
pub(crate) use multipart::{Boundary, FormPart, Multipart, MultipartLimits};
pub(crate) use next::NextPage;
pub(crate) use percent::Percent;
pub(crate) use poll::{After, Cursor, ReadBack, Stamped, Validators};
pub(crate) use proxy::{Client, Forwarding, Proxy};
pub(crate) use range::{ByteRange, ByteRanges, ContentRange, Part, RangeAnswer};
pub(crate) use reference::Reference;
#[cfg(any(feature = "cassette", feature = "ci", feature = "oauth"))]
pub(crate) use refusal::Kind;
pub(crate) use refused::ServiceRefusal;
pub(crate) use request::Request;
pub(crate) use response::Response;
pub(crate) use retirement::{Retirement, RetirementError, RetirementFault};
pub(crate) use security::{
    OpenerPolicy, Quota, ReferrerPolicy, ResourcePolicy, SecurityHeaders, SecurityPart,
};
pub(crate) use session::Session;
pub(crate) use shown::{ShownHeaders, ShownHeadersError, ShownHeadersFault};
pub(crate) use structured::{Bare, InnerList, Item, Structured};
pub(crate) use target::{QueryReading, Target};
pub(crate) use template::PathTemplate;
pub(crate) use unanswered::HttpError;
#[cfg(feature = "cassette")]
pub(crate) use unanswered::UnansweredKind;
pub(crate) use unanswered::UnconnectedKind;

use crate::cases;
use crate::failure;
use crate::identity::Classes;
use crate::secret::{Handed, Secret, SecretText};

/// The classes of the component. Its enums are registered when PHP starts
/// the extension, as `startup` says.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<HeaderError>()
        .identity_class::<HostNameError>()
        .identity_class::<CredentialError>()
        .identity_class::<PercentError>()
        .identity_class::<CookieError>()
        .identity_class::<JarError>()
        .identity_class::<StructuredError>()
        .identity_class::<LinkError>()
        .identity_class::<TargetError>()
        .identity_class::<BaseError>()
        .identity_class::<AuthorityError>()
        .identity_class::<IdempotencyKeyError>()
        .identity_class::<FormError>()
        .identity_class::<MultipartError>()
        .identity_class::<TemplateError>()
        .identity_class::<FillError>()
        .identity_class::<ByteRangeError>()
        .identity_class::<NotHere>()
        .identity_class::<ShownHeadersError>()
        .identity_class::<ShownHeaders>()
        .identity_class::<Headers>()
        .identity_class::<HostName>()
        .identity_class::<HttpDate>()
        .identity_class::<Authorization>()
        .identity_class::<HeaderCredential>()
        .identity_class::<Percent>()
        .identity_class::<MediaType>()
        .identity_class::<ContentCoding>()
        .identity_class::<Structured>()
        .identity_class::<Bare>()
        .identity_class::<Item>()
        .identity_class::<InnerList>()
        .identity_class::<Link>()
        .identity_class::<WrittenLink>()
        .identity_class::<Reference>()
        .identity_class::<Target>()
        .identity_class::<Base>()
        .identity_class::<IdempotencyKey>()
        .identity_class::<FormLimits>()
        .identity_class::<Form>()
        .identity_class::<MultipartLimits>()
        .identity_class::<Boundary>()
        .identity_class::<FormPart>()
        .identity_class::<Multipart>()
        .identity_class::<PathTemplate>()
        .identity_class::<ByteRange>()
        .identity_class::<ByteRanges>()
        .identity_class::<Part>()
        .identity_class::<ContentRange>()
        .identity_class::<RangeAnswer>()
        .identity_class::<Client>()
        .identity_class::<Proxy>()
        .identity_class::<Listening>()
        .identity_class::<SetCookie>()
        .identity_class::<Cookies>()
        .identity_class::<Jar>()
        .identity_class::<HttpError>()
        .identity_class::<CallError>()
        .identity_class::<NextPageError>()
        .identity_class::<PartError>()
        .identity_class::<SessionError>()
        .identity_class::<Request>()
        .identity_class::<Response>()
        .identity_class::<NextPage>()
        .identity_class::<Validators>()
        .identity_class::<Stamped>()
        .identity_class::<Cursor>()
        .identity_class::<ReadBack>()
        .identity_class::<Step>()
        .identity_class::<Session>()
        .identity_class::<CspSource>()
        .identity_class::<Nonce>()
        .identity_class::<Csp>()
        .identity_class::<SecurityHeaders>()
        .identity_class::<Quota>()
        .identity_class::<RetirementError>()
        .identity_class::<Retirement>()
        .identity_class::<CacheControlError>()
        .identity_class::<CacheDirective>()
        .identity_class::<CacheControl>()
        .identity_class::<EntityTag>()
        .identity_class::<Revision>()
        .identity_class::<Conditions>()
}

/// Registers the component's enums, whose cases are named as every
/// language names them, `Empty` among them, which `#[php_enum]` refuses,
/// `UnansweredKind` and `Refusal`, whose cases have methods, and the
/// interface `Flow`.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let steps: &[fn() -> ext_php_rs::error::Result<()>] = &[
        cases::plain::<HeaderKind>,
        cases::plain::<ShownHeadersFault>,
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
        cases::plain::<MultipartKind>,
        cases::plain::<TemplateFault>,
        cases::plain::<FillFault>,
        cases::plain::<ByteRangeKind>,
        cases::plain::<NotHereKind>,
        cases::plain::<MediaReading>,
        cases::plain::<QueryReading>,
        cases::plain::<UnconnectedKind>,
        cases::plain::<SameSite>,
        cases::plain::<Scope>,
        cases::plain::<Plain>,
        cases::plain::<Method>,
        cases::plain::<Forwarding>,
        cases::plain::<CallKind>,
        cases::plain::<NextPageFault>,
        cases::plain::<PartKind>,
        cases::plain::<SessionKind>,
        cases::plain::<Untaken>,
        cases::plain::<After>,
        cases::plain::<CspDirective>,
        cases::plain::<SecurityPart>,
        cases::plain::<ReferrerPolicy>,
        cases::plain::<OpenerPolicy>,
        cases::plain::<ResourcePolicy>,
        cases::plain::<RetirementFault>,
        cases::plain::<CacheControlFault>,
        cases::plain::<Weighed>,
        unanswered::startup,
        refused::startup,
        flow::startup,
    ];
    steps.iter().try_for_each(|step| step())
}

/// The value an object PHP made with no constructor would hold, which
/// PHP never makes of a final class of an extension.
///
/// # Errors
///
/// An `Error` where it holds none.
pub(crate) fn held<T>(value: Option<&T>) -> Result<&T, PhpException> {
    value.ok_or_else(crate::thrown::unmade_object)
}

/// A copy of `value` that `change` made, for an object each of whose
/// settings answers a new one.
///
/// # Errors
///
/// As `held()`.
pub(crate) fn changed<T: Clone>(
    value: Option<&T>,
    change: impl FnOnce(T) -> T,
) -> Result<Option<T>, PhpException> {
    Ok(Some(change(held(value)?.clone())))
}

/// The value an object of the class `C` holds, read from it by `inner`,
/// where `value` is one: a request or an answer a PHP callable hands back.
///
/// # Errors
///
/// A `TypeError` that says `wanted` where `value` is no `C`, and as
/// `held()`.
pub(crate) fn held_by<C: ext_php_rs::class::PhpClass, T: Clone>(
    value: &Zval,
    wanted: &str,
    inner: impl FnOnce(&C) -> Option<&T>,
) -> Result<T, PhpException> {
    let object = value.extract::<ext_php_rs::types::ClassRef<C>>();
    let object = object.ok_or_else(|| failure::type_error(wanted))?;
    held(inner(&object)).cloned()
}

/// The headers of the request or the answer `value` holds, as `headers`
/// reads them: one place for each that hands its headers over.
///
/// # Errors
///
/// As `held()`.
pub(crate) fn headers_of<T>(
    value: Option<&T>,
    headers: impl FnOnce(&T) -> &lunarlight_http::Headers,
) -> Result<Headers, PhpException> {
    Ok(Headers(headers(held(value)?).clone()))
}

/// What `read` gives of the value `value` holds, as PHP's text: one place
/// for every getter that hands a text of a value over as it is written.
///
/// # Errors
///
/// As `held()`.
pub(crate) fn text_from<T>(
    value: Option<&T>,
    read: impl FnOnce(&T) -> &str,
) -> Result<String, PhpException> {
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
) -> Result<Option<String>, PhpException> {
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
) -> Result<ZBox<ZendHashTable>, PhpException> {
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
pub(crate) fn pairs_of(given: &ZendHashTable) -> Result<Vec<(&Zval, &Zval)>, PhpException> {
    given
        .values()
        .map(|pair| {
            // A pair is an array of two members, so it has a first and a
            // second, and anything else has none to give.
            let pair = pair.array().filter(|pair| pair.len() == 2);
            let mut members = pair.into_iter().flat_map(ZendHashTable::values);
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
pub(crate) fn text_of(value: &Zval) -> Result<String, PhpException> {
    value
        .str()
        .map(str::to_owned)
        .ok_or_else(|| failure::type_error("a text of UTF-8 was expected"))
}

/// `value` as the value of the header `name`: itself where it is a
/// `Secret` or a `SecretText`, and a text as a received one is held, a
/// secret but where `name` is a header that is shown, such as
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
) -> Result<lunarlight_secret::SecretText, PhpException> {
    let Some(text) = value.str() else {
        return SecretText::of(value).map(|text| text.0);
    };
    // The crate holds one value for each it is handed, so the one it holds
    // is the value, held as the crate holds a received header. The fold
    // starts from an empty text, which the one value always replaces, so
    // no copy of the value is made to be thrown away.
    let received = lunarlight_http::Headers::received([(name, text)]);
    let empty = lunarlight_secret::SecretText::plain(String::new());
    Ok(received.iter().fold(empty, |_, (_, value)| value.clone()))
}

/// `value` as a URL: itself where it is a `SecretText`, a secret where it
/// is a `Secret`, and plain where it is a text.
///
/// # Errors
///
/// As `SecretText::of()` refuses it.
pub(crate) fn url_of(value: &Zval) -> Result<lunarlight_secret::SecretText, PhpException> {
    SecretText::of(value).map(|text| text.0)
}

/// The bytes of `body`, a text or a `Secret`, and whether it was a
/// `Secret`, which a request shows by its length alone.
///
/// # Errors
///
/// A `TypeError` where it is neither.
pub(crate) fn body_of(body: &Zval) -> Result<(Vec<u8>, bool), PhpException> {
    let given =
        Handed::of(body).ok_or_else(|| failure::type_error("a body is a string or a Secret"))?;
    Ok((given.bytes().to_vec(), matches!(given, Handed::Secret(_))))
}

/// `given` as a status code, which is three digits.
///
/// # Errors
///
/// A `ValueError` where it is not.
pub(crate) fn status_of(given: i64) -> Result<u16, PhpException> {
    u16::try_from(given)
        .ok()
        .filter(|status| (100..=999).contains(status))
        .ok_or_else(|| failure::value_error("a status is three digits, from 100"))
}

#[cfg(any(
    feature = "activitypub",
    feature = "ci",
    feature = "gateway",
    feature = "mail",
    feature = "oauth"
))]
/// A number a service answered a component's request with, its status or
/// its code, as PHP's integer, where it answered one. Each component's
/// refusal says it as the crate's number, the same way for every service.
pub(crate) fn answered_number(answered: Option<impl Into<i64>>) -> Option<i64> {
    answered.map(Into::into)
}

#[cfg(any(feature = "mail", feature = "oauth"))]
/// A name a service gave its refusal, as PHP's string, where it gave one.
/// Each component's refusal names it the same way for every service.
pub(crate) fn answered_text(answered: Option<impl Into<String>>) -> Option<String> {
    answered.map(Into::into)
}

#[cfg(any(feature = "ci", feature = "mail"))]
/// What a service said of its refusal, with anything that reads as a
/// credential withheld, where it said anything.
pub(crate) fn answered_said(said: Option<&lunarlight_withheld::Quoted>) -> Option<String> {
    said.map(|said| said.as_str().to_owned())
}
