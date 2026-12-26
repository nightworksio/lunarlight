//! What a server says of the limits it holds a client to: the
//! `RateLimit-Policy` and `RateLimit` fields of the IETF draft that
//! [`DRAFT`] names.
//!
//! The draft is no standard yet, and its versions name their parameters
//! differently, so the version is named in one place and the fields are
//! written in one place, here. A [`Policy`] says what a limit allows, and a
//! [`Standing`] what a client has left of one.
//!
//! ```
//! use core::time::Duration;
//!
//! use lunarlight_http::quota::{self, Policy, Standing};
//!
//! let minute = Policy::new("per-client", 50).window(Duration::from_secs(60));
//! let left = Standing::new("per-client", 12).window(Duration::from_millis(30_500));
//! assert_eq!(quota::policies(&[minute]).as_deref(), Some(r#""per-client";q=50;w=60"#));
//! assert_eq!(quota::standings(&[left]).as_deref(), Some(r#""per-client";a=12;w=31"#));
//! ```

use core::time::Duration;

use crate::structured::{Bare, Item, Member, Parameters, write_list};

/// The version of the draft the fields are written by.
pub const DRAFT: &str = "draft-ietf-httpapi-ratelimit-headers-12";

/// The field that says what each limit allows.
pub const POLICY: &str = "ratelimit-policy";

/// The field that says what is left of a limit.
pub const LIMIT: &str = "ratelimit";

/// What a limit allows: so many requests, in a window where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    name: String,
    quota: u64,
    window: Option<Duration>,
}

impl Policy {
    /// The limit `name`, which allows `quota` requests.
    #[must_use]
    pub fn new(name: impl Into<String>, quota: u64) -> Self {
        Self {
            name: name.into(),
            quota,
            window: None,
        }
    }

    /// The same, in `window`: written in whole seconds, rounded up, and a
    /// second at least, as the draft has no window of none.
    #[must_use]
    pub const fn window(mut self, window: Duration) -> Self {
        self.window = Some(window);
        self
    }
}

/// What a client has left of a limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    name: String,
    left: u64,
    window: Option<Duration>,
}

impl Standing {
    /// The limit `name`, with `left` requests left of it.
    #[must_use]
    pub fn new(name: impl Into<String>, left: u64) -> Self {
        Self {
            name: name.into(),
            left,
            window: None,
        }
    }

    /// The same, for `window`: written in whole seconds, rounded up, so
    /// that a client that waits it out is not early.
    #[must_use]
    pub const fn window(mut self, window: Duration) -> Self {
        self.window = Some(window);
        self
    }

    /// The limit's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How many requests are left.
    #[must_use]
    pub const fn left(&self) -> u64 {
        self.left
    }
}

/// The value of [`POLICY`] that says `policies`, in their order; nothing
/// where there are none, or where one cannot be written: a name that is
/// not printable ASCII, or a number past the 15 digits a structured field
/// holds.
///
/// The draft names a limit once in a field, whatever the case of its
/// letters, so of two of one name the first is written.
#[must_use]
pub fn policies(policies: &[Policy]) -> Option<String> {
    let limits = policies.iter().map(|policy| {
        let window = policy
            .window
            .map(|window| window.max(Duration::from_secs(1)));
        (policy.name.as_str(), "q", policy.quota, window)
    });
    written(limits)
}

/// The value of [`LIMIT`] that says `standings`, in their order, as
/// [`policies`] writes its own.
#[must_use]
pub fn standings(standings: &[Standing]) -> Option<String> {
    let limits = standings
        .iter()
        .map(|standing| (standing.name.as_str(), "a", standing.left, standing.window));
    written(limits)
}

/// The list of each limit: its name, its count under its key, and its
/// window in whole seconds, a part of one a whole one.
fn written<'l>(
    limits: impl Iterator<Item = (&'l str, &'static str, u64, Option<Duration>)>,
) -> Option<String> {
    let mut names: Vec<&str> = Vec::new();
    let mut list = Vec::new();
    for (name, key, count, window) in limits {
        if names.iter().any(|held| held.eq_ignore_ascii_case(name)) {
            continue;
        }
        names.push(name);
        let mut parameters: Parameters = vec![(key.to_owned(), integer(count)?)];
        if let Some(window) = window {
            let part = u64::from(window.subsec_nanos() > 0);
            let seconds = window.as_secs().saturating_add(part);
            parameters.push(("w".to_owned(), integer(seconds)?));
        }
        list.push(Member::Item(Item {
            bare: Bare::String(name.to_owned()),
            parameters,
        }));
    }
    write_list(&list).ok().filter(|field| !field.is_empty())
}

/// `count` as a structured field holds a number.
fn integer(count: u64) -> Option<Bare> {
    i64::try_from(count).ok().map(Bare::Integer)
}

#[cfg(test)]
mod tests;
