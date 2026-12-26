//! What an answer says of a route that is going: since when it is
//! deprecated (`Deprecation`, RFC 9745), when it goes (`Sunset`, RFC 8594),
//! and by a `Link` what follows it and where the change is explained.
//!
//! ```
//! use lunarlight_http::Retirement;
//!
//! let retirement = Retirement::read("2026-06-30T00:00:00Z", Some("2027-06-30T00:00:00Z"))?
//!     .followed_by("/v2/notes")?;
//! assert_eq!(
//!     retirement.write(),
//!     [
//!         ("deprecation", "@1782777600".to_owned()),
//!         ("sunset", "Wed, 30 Jun 2027 00:00:00 GMT".to_owned()),
//!         ("link", r#"</v2/notes>; rel="successor-version""#.to_owned()),
//!     ]
//! );
//! # Ok::<(), lunarlight_http::RetirementError>(())
//! ```

use std::fmt;
use std::time::SystemTime;

use jiff::Timestamp;
use jiff::fmt::rfc2822::DateTimePrinter;

/// The characters a link's target in a `Link` cannot hold beside a space,
/// a control character and what is past ASCII: they would end it.
const ENDS: [char; 3] = ['<', '>', '"'];

/// A route that is going: since when it is deprecated, the moment it goes,
/// what follows it, and where the change is explained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retirement {
    since: Timestamp,
    sunset: Option<Timestamp>,
    successor: Option<String>,
    documentation: Option<String>,
}

impl Retirement {
    /// Deprecated since `since`, which may be to come, and gone at `sunset`
    /// where that is decided, each an RFC 3339 timestamp and kept to its
    /// second.
    ///
    /// # Errors
    ///
    /// [`RetirementError::Moment`] where one is no timestamp, or before
    /// 1970, and [`RetirementError::Order`] where it goes before it is
    /// deprecated, which RFC 9745, section 4, forbids.
    pub fn read(since: &str, sunset: Option<&str>) -> Result<Self, RetirementError> {
        let since = moment(since)?;
        let sunset = sunset.map(moment).transpose()?;
        if sunset.is_some_and(|sunset| sunset < since) {
            return Err(RetirementError::Order);
        }
        Ok(Self {
            since,
            sunset,
            successor: None,
            documentation: None,
        })
    }

    /// The same, followed by what is at `target`, a URL or a path
    /// (`successor-version`, RFC 5829).
    ///
    /// # Errors
    ///
    /// [`RetirementError::Target`] where `target` is empty or holds a
    /// character no link's target does.
    pub fn followed_by(mut self, target: &str) -> Result<Self, RetirementError> {
        self.successor = Some(linked(target)?);
        Ok(self)
    }

    /// The same, explained to a person at `target`, a URL or a path
    /// (`deprecation`, RFC 9745, section 3).
    ///
    /// # Errors
    ///
    /// As [`followed_by`](Self::followed_by).
    pub fn explained_at(mut self, target: &str) -> Result<Self, RetirementError> {
        self.documentation = Some(linked(target)?);
        Ok(self)
    }

    /// The moment it is deprecated since.
    #[must_use]
    pub const fn since(&self) -> Timestamp {
        self.since
    }

    /// The moment it goes, where that is decided.
    #[must_use]
    pub const fn sunset(&self) -> Option<Timestamp> {
        self.sunset
    }

    /// What follows it, where something does.
    #[must_use]
    pub fn successor(&self) -> Option<&str> {
        self.successor.as_deref()
    }

    /// Where the change is explained, where it is.
    #[must_use]
    pub fn documentation(&self) -> Option<&str> {
        self.documentation.as_deref()
    }

    /// Whether the moment it goes has come at `now`: never where none is
    /// decided.
    #[must_use]
    pub fn is_over(&self, now: SystemTime) -> bool {
        let now = Timestamp::try_from(now).ok();
        self.sunset
            .zip(now)
            .is_some_and(|(sunset, now)| sunset <= now)
    }

    /// Each header's name in lower case and its value, in one order.
    #[must_use]
    pub fn write(&self) -> Vec<(&'static str, String)> {
        let mut headers = vec![("deprecation", format!("@{}", self.since.as_second()))];
        let printer = DateTimePrinter::new();
        // A timestamp is of the years an HTTP date writes, from 1970.
        let sunset = self
            .sunset
            .and_then(|at| printer.timestamp_to_rfc9110_string(&at).ok());
        headers.extend(sunset.map(|date| ("sunset", date)));
        let links: Vec<String> = [
            (&self.successor, "successor-version"),
            (&self.documentation, "deprecation"),
        ]
        .into_iter()
        .filter_map(|(target, relation)| {
            target
                .as_ref()
                .map(|target| format!("<{target}>; rel=\"{relation}\""))
        })
        .collect();
        if !links.is_empty() {
            headers.push(("link", links.join(", ")));
        }
        headers
    }
}

/// The moment `text` names, to its second.
fn moment(text: &str) -> Result<Timestamp, RetirementError> {
    text.parse::<Timestamp>()
        .ok()
        .filter(|at| *at >= Timestamp::UNIX_EPOCH)
        .and_then(|at| Timestamp::from_second(at.as_second()).ok())
        .ok_or(RetirementError::Moment)
}

/// `target`, where a `Link` can hold it as it is.
fn linked(target: &str) -> Result<String, RetirementError> {
    let held = |c: char| c.is_ascii_graphic() && !ENDS.contains(&c);
    if target.is_empty() || !target.chars().all(held) {
        return Err(RetirementError::Target);
    }
    Ok(target.to_owned())
}

/// Why a route's retirement cannot be said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RetirementError {
    /// A moment is no RFC 3339 timestamp from 1970 on.
    Moment,
    /// The route goes before it is deprecated.
    Order,
    /// A link's target is empty, or holds a character no target does.
    Target,
}

impl RetirementError {
    /// The error's kind, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Moment => "moment",
            Self::Order => "order",
            Self::Target => "target",
        }
    }
}

impl fmt::Display for RetirementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Moment => "a moment of a retirement is no RFC 3339 timestamp from 1970 on",
            Self::Order => "the route goes before it is deprecated",
            Self::Target => "a link's target is empty or holds a character no target does",
        })
    }
}

impl std::error::Error for RetirementError {}

#[cfg(test)]
mod tests;
