//! `Lunarlight\Http\Method`: what a request does to the resource it
//! names.

use super::refusal::kinds;

kinds!(
    /// An HTTP method, by the name HTTP spells it with.
    Method = "Lunarlight\\Http\\Method", default Get, [
        /// `GET`: read it.
        Get = "Get": "GET",
        /// `HEAD`: read what a `GET` would be answered with, but for the
        /// body.
        Head = "Head": "HEAD",
        /// `POST`: hand it something to act on.
        Post = "Post": "POST",
        /// `PUT`: replace it.
        Put = "Put": "PUT",
        /// `PATCH`: change part of it.
        Patch = "Patch": "PATCH",
        /// `DELETE`: take it away.
        Delete = "Delete": "DELETE",
    ]
);

impl Method {
    /// The crate's method this one is.
    pub(crate) const fn read(self) -> lunarlight_http::Method {
        match self {
            Self::Get => lunarlight_http::Method::Get,
            Self::Head => lunarlight_http::Method::Head,
            Self::Post => lunarlight_http::Method::Post,
            Self::Put => lunarlight_http::Method::Put,
            Self::Patch => lunarlight_http::Method::Patch,
            Self::Delete => lunarlight_http::Method::Delete,
        }
    }
}
