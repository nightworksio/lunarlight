//! What a request does to the resource it names.

use std::fmt;

/// An HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    /// `GET`: read it.
    Get,
    /// `HEAD`: read what a `GET` would be answered with, but for the body:
    /// whether it is there, how long it is and what it is tagged with.
    Head,
    /// `POST`: hand it something to act on.
    Post,
    /// `PUT`: replace it.
    Put,
    /// `PATCH`: change part of it.
    Patch,
    /// `DELETE`: take it away.
    Delete,
}

impl Method {
    /// The method as HTTP spells it, which is how every client takes one.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }

    /// Whether its answer carries a body: every method's but `HEAD`'s.
    ///
    /// The answer to a `HEAD` is a `GET`'s without its body (RFC 9110
    /// §9.3.2), and its `Content-Length` names the body a `GET` would be
    /// given. A client that read that as a body to come would wait for
    /// bytes that never come, or refuse the answer as longer than it reads,
    /// so a client reads none and answers with an empty body.
    #[must_use]
    pub const fn answered_with_body(self) -> bool {
        !matches!(self, Self::Head)
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_method_is_spelled_as_http_spells_it() {
        let methods = [
            (Method::Get, "GET"),
            (Method::Head, "HEAD"),
            (Method::Post, "POST"),
            (Method::Put, "PUT"),
            (Method::Patch, "PATCH"),
            (Method::Delete, "DELETE"),
        ];
        for (method, spelled) in methods {
            assert_eq!(method.as_str(), spelled);
            assert_eq!(method.to_string(), spelled);
        }
    }

    #[test]
    fn only_a_head_is_answered_without_a_body() {
        assert!(!Method::Head.answered_with_body());
        for method in [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ] {
            assert!(method.answered_with_body(), "{method}");
        }
    }
}
