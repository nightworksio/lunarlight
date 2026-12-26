//! A form a page posts: its fields read as a type of the application's,
//! or its parts, each a field or a file.

mod fields;

use std::any::type_name;
use std::fmt;
use std::sync::Arc;

use http::StatusCode;
use http::header::CONTENT_TYPE;
use lunarlight_http::form::{Form as Read, FormKind, Limits as FormLimits};
use lunarlight_http::multipart::{self, Boundary};
use lunarlight_http::percent::decode_text;
use lunarlight_http::{FormError, MediaType, MultipartError, media};
use serde::de::DeserializeOwned;

use self::fields::Fields;
use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::wiring::Wiring;

/// What it means that a form was refused: nothing it asked for was done.
const UNDONE: &str = "The request was not acted on.";

/// A form's fields, read as a `T`: the body of a request a page posts as
/// `application/x-www-form-urlencoded`.
///
/// # Read
///
/// A body is read only where the request says it is a form, in one
/// `Content-Type`, or it is refused as [`Refusal::Media`]. It is read as
/// `lunarlight-http` reads a form, within that reader's own limits of a
/// mebibyte and a thousand fields, and strictly: a `%` that starts no
/// escape, or a name or a value whose bytes are no UTF-8, refuses it, so
/// a value is one text and is never read two ways. Either is a
/// [`FormRefused`] of the kind `form`.
///
/// The fields are then read into `T` through serde, a struct or a map. A
/// number is read from the digits of its value, a `bool` from `true`,
/// `false` or the `on` a ticked checkbox sends, and an enum's variant by
/// its name. A list is every value of its name, in order; a name given
/// twice where one value is read is refused, as which is meant cannot be
/// told. An `Option` is none where the field is not sent, and where it is
/// sent empty, as a browser sends a text input left blank.
///
/// Fields that are not a `T` are refused as [`FormRefused::Unfit`], a
/// `422`, which names the field where `T` names it and never what a value
/// holds: it may be a password.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, Form};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct SignUp {
///     name: String,
///     age: Option<u8>,
///     #[serde(default)]
///     news: bool,
/// }
///
/// async fn sign_up(Form(sent): Form<SignUp>) -> String {
///     format!("{} {:?} {}", sent.name, sent.age, sent.news)
/// }
///
/// let app = App::new(()).post("/sign-up", sign_up)?;
/// let request = http::Request::post("/sign-up")
///     .header("content-type", "application/x-www-form-urlencoded")
///     .body(b"name=Ada+L&age=&news=on".to_vec())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.body(), b"Ada L None true");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Form<T>(pub T);

/// The type it holds alone: a field of a form may be a password.
impl<T> fmt::Debug for Form<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Form({})", type_name::<T>())
    }
}

impl<C, T: DeserializeOwned> Extract<C> for Form<T> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::whole_body("a form")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let said = content_type(incoming).and_then(MediaType::parse);
        if said.is_none_or(|said| said.essence() != media::FORM) {
            return Err(Refusal::Media {
                expected: media::FORM,
            });
        }
        let body = incoming.body();
        let read =
            Read::read(body, FormLimits::new()).map_err(|fault| FormRefused::Unread { fault })?;
        // A form's reader takes a `%` that starts no escape as itself, and
        // bytes that are no UTF-8 as U+FFFD; the body is refused for either.
        // Read whole, with `+` a space, it decodes strictly where each name
        // and value does: an escape holds no `&` or `=`, and no character
        // of UTF-8 holds an ASCII byte.
        std::str::from_utf8(body)
            .ok()
            .and_then(|text| decode_text(&text.replace('+', " ")).ok())
            .ok_or(FormRefused::Undecoded)?;
        T::deserialize(Fields::of(&read))
            .map(Self)
            .map_err(|unfit| FormRefused::Unfit { field: unfit.0 }.into())
    }
}

/// Why a body is not the form a handler reads: answered as a
/// [`Refusal::Feature`] of the kind [`FormRefused::kind`] names, which an
/// application names a code for through
/// [`FeatureRefusal::refused`](crate::FeatureRefusal::refused).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormRefused {
    /// A `%` of the body starts no escape, or a name or a value of it is
    /// no UTF-8. `400`, of the kind `form`.
    Undecoded,
    /// The body is longer than a form's reader reads, or has more fields:
    /// `413` where it is too long, `400` otherwise, of the kind `form`.
    Unread {
        /// The reader's refusal, which holds nothing of the form.
        fault: FormError,
    },
    /// The fields are not the ones the handler reads: one it needs is
    /// missing, is given twice, or is not of its kind. `422`, of the kind
    /// `form_unfit`.
    Unfit {
        /// The field, where the type the handler reads names it: its own
        /// name for it, and never one the request wrote.
        field: Option<&'static str>,
    },
}

impl FormRefused {
    /// The kind it is answered under, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Undecoded | Self::Unread { .. } => "form",
            Self::Unfit { .. } => "form_unfit",
        }
    }

    /// The status it is answered with.
    #[must_use]
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Unread { fault } if matches!(fault.reason(), FormKind::TooLong) => {
                StatusCode::PAYLOAD_TOO_LARGE
            }
            Self::Undecoded | Self::Unread { .. } => StatusCode::BAD_REQUEST,
            Self::Unfit { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        }
    }
}

impl fmt::Display for FormRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undecoded => {
                f.write_str("the body is not a form whose names and values decode to text")
            }
            Self::Unread { fault } => {
                write!(f, "the body is not a form the application reads: {fault}")
            }
            Self::Unfit { field: Some(field) } => write!(
                f,
                "the form's fields are not the ones the handler reads, at `{field}`"
            ),
            Self::Unfit { field: None } => {
                f.write_str("the form's fields are not the ones the handler reads")
            }
        }
    }
}

impl From<FormRefused> for Refusal {
    fn from(refused: FormRefused) -> Self {
        let (what, todo) = match refused {
            FormRefused::Undecoded | FormRefused::Unread { .. } => (
                "The request's body is not a form the application reads.",
                "Send the body as a form writes one: each name and value in UTF-8, with each `%` the start of an escape, within the bounds the detail names.",
            ),
            FormRefused::Unfit { .. } => (
                "The request's form does not have the fields the application reads.",
                "Send the fields the route reads, each once and of its kind: the detail names the first that differs where it can.",
            ),
        };
        FeatureRefusal::new(refused, refused.kind(), refused.status())
            .explained(what, UNDONE, todo)
            .into()
    }
}

/// A form posted in parts, `multipart/form-data`: each part a field's
/// value or a file, as `lunarlight-http` reads one.
///
/// A body is read only where the request says it is one, in one
/// `Content-Type`, or it is refused as [`Refusal::Media`]. It is read
/// between the lines of the boundary that header names, within the
/// application's [`Limits::most_multipart`](crate::Limits::most_multipart)
/// and under its body limit, which is checked before any extractor runs:
/// an application that takes files raises the two together. A body that
/// is not read is a [`MultipartRefused`], which says the reader's kind,
/// the byte of the body and the part.
///
/// A part's name and a file's name are text a stranger wrote. A file is
/// stored under a name of the application's own, or under its
/// [`safe_name`](lunarlight_http::multipart::Part::safe_name) where that
/// is one, and never under the name as sent. What a part says its content
/// is, is the sender's word alone.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, Multipart, Refusal};
///
/// async fn upload(Multipart(form): Multipart) -> Result<String, Refusal> {
///     let Ok(Some(file)) = form.get("file") else {
///         return Err(Refusal::Missing { name: "file".to_owned() });
///     };
///     Ok(format!("{:?}: {} bytes", file.safe_name(), file.content().len()))
/// }
///
/// let app = App::new(()).post("/upload", upload)?;
/// let body = "--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\n\
///     hello\r\n--x--\r\n";
/// let request = http::Request::post("/upload")
///     .header("content-type", "multipart/form-data; boundary=x")
///     .body(body.as_bytes().to_vec())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.body(), br#"Some("a.txt"): 5 bytes"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Multipart(pub lunarlight_http::Multipart);

impl<C> Extract<C> for Multipart {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::whole_body("a form in parts")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let said = content_type(incoming);
        let media = said.and_then(MediaType::parse);
        if media.is_none_or(|media| media.essence() != multipart::MEDIA) {
            return Err(Refusal::Media {
                expected: multipart::MEDIA,
            });
        }
        let boundary = said
            .and_then(Boundary::of)
            .ok_or(MultipartRefused::Unbounded)?;
        let limits = incoming.limits().most_multipart();
        lunarlight_http::Multipart::read(incoming.body(), &boundary, limits)
            .map(Self)
            .map_err(|fault| MultipartRefused::Unread { fault }.into())
    }
}

/// Why a body is not the form in parts a handler reads: answered as a
/// [`Refusal::Feature`] of the kind `multipart`, which an application
/// names a code for through
/// [`FeatureRefusal::refused`](crate::FeatureRefusal::refused).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MultipartRefused {
    /// The request's `Content-Type` names no boundary its parts are told
    /// apart by, or more than one, or one RFC 2046 does not write. `400`.
    Unbounded,
    /// The body is not read: `413` where it or a part of it is longer than
    /// is read, `400` otherwise.
    Unread {
        /// The reader's refusal: its kind, the byte of the body and the
        /// part, and nothing of the body.
        fault: MultipartError,
    },
}

impl MultipartRefused {
    /// The kind it is answered under, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        "multipart"
    }

    /// The status it is answered with.
    #[must_use]
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Unread { fault } if fault.reason().is_too_long() => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Unbounded | Self::Unread { .. } => StatusCode::BAD_REQUEST,
        }
    }
}

impl fmt::Display for MultipartRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbounded => {
                f.write_str("the request's Content-Type names no one boundary of a form in parts")
            }
            Self::Unread { fault } => {
                write!(
                    f,
                    "the body is not a form in parts the application reads: {fault}"
                )
            }
        }
    }
}

impl From<MultipartRefused> for Refusal {
    fn from(refused: MultipartRefused) -> Self {
        FeatureRefusal::new(refused, refused.kind(), refused.status())
            .explained(
                "The request's body is not a form in parts the application reads.",
                UNDONE,
                "Send the body as RFC 7578 writes multipart/form-data, its boundary named once in the Content-Type, within the bounds the detail names.",
            )
            .into()
    }
}

/// What `incoming` says its body is, in one `Content-Type`: of two, which
/// one is meant cannot be told.
fn content_type(incoming: &Incoming) -> Option<&str> {
    let mut said = incoming.headers().get_all(CONTENT_TYPE).iter();
    let (Some(first), None) = (said.next(), said.next()) else {
        return None;
    };
    first.to_str().ok()
}

#[cfg(test)]
mod tests;
