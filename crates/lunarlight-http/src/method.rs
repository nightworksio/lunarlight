//! What a request does to the resource it names.

use std::fmt;

/// An HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    /// `GET`: read it.
    Get,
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
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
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
}
