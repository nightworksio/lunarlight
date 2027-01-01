//! The refusals of HTTP's values, each with the enum of its kinds: a
//! header, a host name, a credential, a percent-encoded text, a cookie
//! and a jar's keeping of one, a structured field, links, a request's
//! target, a base and an authority, an idempotency key, a form, a form
//! posted in parts, a path template and its filling, a byte range, and a request a local API does
//! not answer. Each names its fault, and the byte it is at where it has
//! one, and never the text: any of them may carry a credential.

use crate::entries::{invalid_argument_exception, runtime_exception};
use crate::http::refusal::{kinds, refusal};
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::thrown::thrown_by_factories;

kinds!(
    /// What part of a header cannot be written as one header.
    HeaderKind = "Lunarlight\\Http\\HeaderKind", default Name, [
        /// The name is no token of RFC 9110.
        Name = "Name": "name",
        /// The value is no field-value of RFC 9110 in ASCII.
        Value = "Value": "value",
    ]
);

refusal!(
    /// A header that cannot be written as one header: what part, the byte
    /// of it the fault is at, and the name of the secret the fault is in,
    /// where it is in one that has a name. It holds neither the header's
    /// name nor its value, so it may be printed.
    HeaderError = "Lunarlight\\Http\\HeaderError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::HeaderError, reason HeaderKind, at at, with {
        /// The name of the secret the fault is in, or `null` where it is in
        /// plain text, in a secret with no name, or in a header's name. A
        /// secret's name is no secret: it tells whoever reads the refusal
        /// which credential to mend.
        #[php(getter)]
        pub fn get_secret(&self) -> Option<String> {
            self.refusal.as_ref().and_then(|refusal| refusal.secret().map(str::to_owned))
        }
    }
);

kinds!(
    /// Why a text is no host name.
    HostNameFault = "Lunarlight\\Http\\HostNameFault", default Empty, [
        /// The text is empty.
        Empty = "Empty": "empty",
        /// The name is longer than 253 bytes.
        TooLong = "TooLong": "too_long",
        /// A label is empty.
        EmptyLabel = "EmptyLabel": "empty_label",
        /// A label is longer than 63 bytes.
        LabelTooLong = "LabelTooLong": "label_too_long",
        /// A byte is no letter, digit or hyphen.
        Character = "Character": "character",
        /// A label starts or ends with a hyphen.
        Hyphen = "Hyphen": "hyphen",
        /// The last label is a number, which a URL parser reads as an
        /// address.
        Numeric = "Numeric": "numeric",
    ]
);

refusal!(
    /// A text that is no host name: its first fault and the byte it is at.
    HostNameError = "Lunarlight\\Http\\HostNameError" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_http::HostNameError, reason HostNameFault, at at
);

kinds!(
    /// Why a credential cannot be written into a header as it is.
    CredentialKind = "Lunarlight\\Http\\CredentialKind", default Empty, [
        /// It is empty.
        Empty = "Empty": "empty",
        /// A byte is not printable ASCII or a space, or a space is at an
        /// end.
        Character = "Character": "character",
    ]
);

refusal!(
    /// A credential that cannot be written into a header as it is: why, and
    /// the byte of it the fault is at.
    CredentialError = "Lunarlight\\Http\\CredentialError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::CredentialError, reason CredentialKind, at at
);

kinds!(
    /// Why a percent-encoded text does not mean one thing.
    PercentKind = "Lunarlight\\Http\\PercentKind", default Escape, [
        /// A `%` starts no escape.
        Escape = "Escape": "escape",
        /// The bytes it decodes to are no UTF-8.
        Text = "Text": "text",
    ]
);

refusal!(
    /// A percent-encoded text that does not mean one thing: why, and the
    /// byte of the text the fault is at.
    PercentError = "Lunarlight\\Http\\PercentError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::PercentError, reason PercentKind, at at
);

kinds!(
    /// Why a cookie, or a `Cookie` header, is not written.
    CookieKind = "Lunarlight\\Http\\CookieKind", default Name, [
        /// The name is no token.
        Name = "Name": "name",
        /// The value is not one a cookie holds.
        Value = "Value": "value",
        /// An attribute would not read back as it was given.
        Attribute = "Attribute": "attribute",
    ]
);

refusal!(
    /// A cookie that is not written, as it would not read back.
    CookieError = "Lunarlight\\Http\\CookieError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::CookieError, reason CookieKind
);

kinds!(
    /// Why a jar does not keep a cookie.
    JarKind = "Lunarlight\\Http\\JarKind", default Url, [
        /// There is no URL it can be kept for.
        Url = "Url": "url",
        /// It holds a control character.
        Character = "Character": "character",
        /// Its name and value are past 4096 bytes.
        TooLong = "TooLong": "too_long",
        /// Its `Domain` is one the host is not within.
        Domain = "Domain": "domain",
        /// Its `Domain` is a public suffix.
        PublicSuffix = "PublicSuffix": "public_suffix",
        /// It is `Secure` and was set over plain `http`.
        Secure = "Secure": "secure",
        /// Plain `http` would set it in place of a secure one.
        Overwrite = "Overwrite": "overwrite",
        /// It is `SameSite=None` without `Secure`.
        SameSite = "SameSite": "same_site",
        /// Its name has a prefix it does not hold to.
        Prefix = "Prefix": "prefix",
    ]
);

refusal!(
    /// A cookie a jar does not keep: why. It names nothing of the cookie.
    JarError = "Lunarlight\\Http\\JarError" extends runtime_exception "\\RuntimeException",
    of lunarlight_http::JarError, reason JarKind
);

kinds!(
    /// Why a structured field is not read or written.
    StructuredFault = "Lunarlight\\Http\\StructuredFault", default Malformed, [
        /// The text is not in RFC 9651's grammar.
        Malformed = "Malformed": "malformed",
        /// The value is one RFC 9651 cannot write.
        Unwritable = "Unwritable": "unwritable",
    ]
);

refusal!(
    /// A structured field that is not read, and the byte where reading
    /// stopped, or a value that is not written. It never quotes the field.
    StructuredError = "Lunarlight\\Http\\StructuredError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::structured::StructuredError, reason StructuredFault, with {
        /// The byte where reading stopped, or `null` for a value that is
        /// not written.
        #[php(getter)]
        pub fn get_at(&self) -> Option<i64> {
            self.refusal
                .and_then(lunarlight_http::structured::StructuredError::at)
                .map(crate::number::whole)
        }
    }
);

kinds!(
    /// Why links are not read.
    LinkFault = "Lunarlight\\Http\\LinkFault", default TooLong, [
        /// The fields are longer than 16 KiB together.
        TooLong = "TooLong": "too_long",
        /// They hold more than 64 links, or a link more than 16 parameters.
        TooMany = "TooMany": "too_many",
        /// They are not written as RFC 8288 writes them.
        Malformed = "Malformed": "malformed",
    ]
);

refusal!(
    /// Links that are not read: why, and nothing of them.
    LinkError = "Lunarlight\\Http\\LinkError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::LinkError, reason LinkFault
);

kinds!(
    /// The first rule of the normal form a request's target breaks, in the
    /// order they are asked.
    TargetKind = "Lunarlight\\Http\\TargetKind", default TooLong, [
        /// It is longer than is read.
        TooLong = "TooLong": "too_long",
        /// It does not start with `/`.
        NotOrigin = "NotOrigin": "not_origin",
        /// A segment of its path is empty, `.` or `..`.
        Segment = "Segment": "segment",
        /// A byte is not one a target holds as it is.
        Character = "Character": "character",
        /// A `%` starts no escape.
        Escape = "Escape": "escape",
        /// An escape is of a control byte.
        Control = "Control": "control",
        /// An escape is of a byte written as it is in the normal form.
        NeedlessEscape = "NeedlessEscape": "needless_escape",
        /// The bytes a segment decodes to are no UTF-8.
        Text = "Text": "text",
        /// A segment decodes to one with a space at an end.
        Trimmed = "Trimmed": "trimmed",
        /// A parameter's name is percent-encoded.
        EncodedName = "EncodedName": "encoded_name",
    ]
);

refusal!(
    /// A request's target not in the normal form: the first rule it breaks
    /// and the byte that breaks it.
    TargetError = "Lunarlight\\Http\\TargetError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::TargetError, reason TargetKind, at at
);

kinds!(
    /// Why a URL is no base a credential may be sent below.
    BaseFault = "Lunarlight\\Http\\BaseFault", default Character, [
        /// A byte is a control, a space or past ASCII.
        Character = "Character": "character",
        /// Its host is past ASCII, to be written in its ASCII form (`xn--`).
        HostNotAscii = "HostNotAscii": "host_not_ascii",
        /// The scheme is neither `https` nor `http`.
        Scheme = "Scheme": "scheme",
        /// It is plain `http` where that is not allowed.
        Plain = "Plain": "plain",
        /// It carries a login.
        Login = "Login": "login",
        /// It has no host, or one that cannot be read.
        Host = "Host": "host",
        /// It has a query where none is taken.
        Query = "Query": "query",
        /// It has a fragment.
        Fragment = "Fragment": "fragment",
    ]
);

refusal!(
    /// A URL that is no base: its fault, and never the URL.
    BaseError = "Lunarlight\\Http\\BaseError" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_http::BaseError, reason BaseFault
);

kinds!(
    /// Why a URL's authority is no host and port.
    AuthorityFault = "Lunarlight\\Http\\AuthorityFault", default Host, [
        /// The host is empty or cannot be read.
        Host = "Host": "host",
        /// The port is no number a port is.
        Port = "Port": "port",
    ]
);

refusal!(
    /// An authority that is no host and port: its fault, and never the
    /// authority.
    AuthorityError = "Lunarlight\\Http\\AuthorityError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::base::AuthorityError, reason AuthorityFault
);

kinds!(
    /// Why a text is no idempotency key.
    IdempotencyKeyKind = "Lunarlight\\Http\\IdempotencyKeyKind", default Empty, [
        /// It is empty.
        Empty = "Empty": "empty",
        /// It is longer than 255 bytes.
        TooLong = "TooLong": "too_long",
        /// A byte is neither printable ASCII nor a space.
        Character = "Character": "character",
    ]
);

refusal!(
    /// A text that is no idempotency key: why, and the byte of the fault.
    IdempotencyKeyError = "Lunarlight\\Http\\IdempotencyKeyError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::IdempotencyKeyError, reason IdempotencyKeyKind, at at
);

kinds!(
    /// Why a form is not read, or a value not given.
    FormKind = "Lunarlight\\Http\\FormKind", default TooLong, [
        /// It is longer than is read.
        TooLong = "TooLong": "too_long",
        /// It has more fields than are read.
        TooMany = "TooMany": "too_many",
        /// The one value of a name was asked for, and more than one field
        /// has it.
        Repeated = "Repeated": "repeated",
    ]
);

refusal!(
    /// A form that is not read, or one value of a name that more than one
    /// field has: why, and nothing of the form.
    FormError = "Lunarlight\\Http\\FormError" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_http::FormError, reason FormKind
);

kinds!(
    /// Why a body is not read as a form's parts, or a part not answered.
    MultipartKind = "Lunarlight\\Http\\MultipartKind", default TooLong, [
        /// The body is longer than is read.
        TooLong = "TooLong": "too_long",
        /// No line of the body is its boundary.
        Unopened = "Unopened": "unopened",
        /// A line of the boundary neither starts a part nor ends the body.
        Delimiter = "Delimiter": "delimiter",
        /// A line of the boundary follows the one that ends the body.
        AfterClose = "AfterClose": "after_close",
        /// The body holds more parts than are read.
        TooMany = "TooMany": "too_many",
        /// A part's headers are longer than are read.
        HeaderTooLong = "HeaderTooLong": "header_too_long",
        /// A line of a part's headers is no header.
        Header = "Header": "header",
        /// A part has no one `Content-Disposition` of `form-data` that
        /// names it once.
        Disposition = "Disposition": "disposition",
        /// A part's name is longer than is read.
        NameTooLong = "NameTooLong": "name_too_long",
        /// A part's content is longer than is read.
        PartTooLong = "PartTooLong": "part_too_long",
        /// The body ends before the boundary that ends its last part.
        Unclosed = "Unclosed": "unclosed",
        /// The one part of a name was asked for, and more than one part
        /// has it.
        Repeated = "Repeated": "repeated",
    ]
);

refusal!(
    /// A body that is not read as a form's parts, or one part of a name
    /// that more than one part has: why, the byte of the body the fault is
    /// at and the part it is in, and nothing of the body.
    MultipartError = "Lunarlight\\Http\\MultipartError" extends invalid_argument_exception "\\InvalidArgumentException",
    told lunarlight_http::MultipartError, reason MultipartKind, at at, with {
        /// The part the fault is in, the first being 0, or `null` where it
        /// is in none.
        #[php(getter)]
        pub fn get_part(&self) -> Option<i64> {
            let part = self.refusal.as_ref().and_then(lunarlight_http::MultipartError::part);
            part.map(crate::number::whole)
        }
    }
);

kinds!(
    /// Why a text is no path template.
    TemplateFault = "Lunarlight\\Http\\TemplateFault", default TooLong, [
        /// It is longer than 2048 bytes.
        TooLong = "TooLong": "too_long",
        /// It does not start with `/`.
        Relative = "Relative": "relative",
        /// A byte is not one a path holds as it is.
        Character = "Character": "character",
        /// A segment is empty.
        EmptySegment = "EmptySegment": "empty_segment",
        /// A segment is `.` or `..`.
        DotSegment = "DotSegment": "dot_segment",
        /// A `{` is not closed.
        Unclosed = "Unclosed": "unclosed",
        /// A `}` was not opened.
        Unopened = "Unopened": "unopened",
        /// A `{` is inside a parameter.
        Nested = "Nested": "nested",
        /// A parameter's name is empty or no name.
        Name = "Name": "name",
        /// A parameter is named twice.
        Repeated = "Repeated": "repeated",
        /// Two parameters are side by side, which no path tells apart.
        Adjacent = "Adjacent": "adjacent",
        /// A parameter that takes the rest of a path is not the whole last
        /// segment.
        Rest = "Rest": "rest",
    ]
);

refusal!(
    /// A text that is no path template: why.
    TemplateError = "Lunarlight\\Http\\TemplateError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::TemplateError, reason TemplateFault
);

kinds!(
    /// Why a path template is not filled.
    FillFault = "Lunarlight\\Http\\FillFault", default Missing, [
        /// A parameter was given no value.
        Missing = "Missing": "missing",
        /// A value was given for a parameter the template does not have.
        Unknown = "Unknown": "unknown",
        /// A parameter was given two values.
        Repeated = "Repeated": "repeated",
        /// A parameter was given an empty value.
        Empty = "Empty": "empty",
        /// A value makes its segment `.` or `..`.
        Dot = "Dot": "dot",
        /// The base holds a query or a fragment.
        Base = "Base": "base",
    ]
);

refusal!(
    /// A path template that is not filled: why, and the parameter, whose
    /// name is the template's; never a value, as a path may carry a token.
    FillError = "Lunarlight\\Http\\FillError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::FillError, reason FillFault, with {
        /// The parameter the fault is of, or `null` for a base that holds a
        /// query or a fragment.
        #[php(getter)]
        pub fn get_parameter(&self) -> Option<String> {
            self.refusal.as_ref()?.parameter().map(str::to_owned)
        }
    }
);

kinds!(
    /// Why a `Range` or a `Content-Range` is not read.
    ByteRangeKind = "Lunarlight\\Http\\ByteRangeKind", default Unit, [
        /// Its unit is not `bytes`.
        Unit = "Unit": "unit",
        /// It is not written as RFC 9110 writes one.
        Malformed = "Malformed": "malformed",
        /// A number is past 64 bits.
        Number = "Number": "number",
        /// A range ends before it starts.
        Backwards = "Backwards": "backwards",
        /// The whole ends before the part.
        Beyond = "Beyond": "beyond",
        /// It asks for more ranges than are read.
        TooMany = "TooMany": "too_many",
    ]
);

refusal!(
    /// A `Range` or a `Content-Range` that is not read: why, and the byte
    /// of the field the fault is at.
    ByteRangeError = "Lunarlight\\Http\\ByteRangeError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::ByteRangeError, reason ByteRangeKind, at at
);

kinds!(
    /// Why a local API does not answer a request.
    NotHereKind = "Lunarlight\\Http\\NotHereKind", default Host, [
        /// Its `Host` is not a name the API answers to at its port.
        Host = "Host": "host",
        /// Its `Origin` is not one the API answers, or it has none and its
        /// `Sec-Fetch-Site` says `cross-site`.
        Origin = "Origin": "origin",
    ]
);

refusal!(
    /// A request a local API does not answer: why.
    NotHere = "Lunarlight\\Http\\NotHere" extends runtime_exception "\\RuntimeException",
    of lunarlight_http::NotHere, reason NotHereKind
);
