//! `Lunarlight\Http\Method`: what a request does to the resource it
//! names.

use super::refusal::kinds;

kinds!(
    /// An HTTP method, by the name HTTP spells it with.
    Method = "Lunarlight\\Http\\Method", default Get, into_and_from lunarlight_http::Method, [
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
