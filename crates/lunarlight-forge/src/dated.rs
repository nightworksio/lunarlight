//! A read that keeps the `Date` its answer was written at beside the
//! item, for a caller that holds a lease by the forge's own clock.

use jiff::Timestamp;
use lunarlight_http::{Flow, Request, Response, Step};

use crate::error::Error;
use crate::single::Get;

/// An item read, and when the forge wrote the answer it came in, as that
/// answer's `Date` names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dated<T> {
    item: T,
    date: Option<Timestamp>,
}

impl<T> Dated<T> {
    /// The item.
    #[must_use]
    pub const fn item(&self) -> &T {
        &self.item
    }

    /// The item, taken.
    #[must_use]
    pub fn into_item(self) -> T {
        self.item
    }

    /// When the forge wrote the answer, by its own clock, as the answer's
    /// `Date` names it, where it names one that is read as RFC 9110 writes
    /// one: a caller that holds a lease by an item's time, as a variable
    /// written as a lock is, measures it against this and not its own
    /// clock, which may drift from the forge's.
    #[must_use]
    pub const fn date(&self) -> Option<Timestamp> {
        self.date
    }
}

/// The flow of a read that keeps its answer's `Date`, as [`Get::dated`]
/// makes it: the item with when the forge wrote it, or nothing where the
/// forge has none, or shows none to the token.
#[derive(Debug)]
pub struct Dating<T>(Get<T>);

impl<T> Get<T> {
    /// The same read, keeping the `Date` of the answer the item came in
    /// beside it.
    #[must_use]
    pub const fn dated(self) -> Dating<T> {
        Dating(self)
    }
}

impl<T> Flow for Dating<T> {
    type Output = Option<Dated<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.0.start()
    }

    /// # Errors
    ///
    /// As [`Get`]'s.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let date = response.date();
        let found = self.0.found(&response)?;
        Ok(Step::Done(found.map(|item| Dated { item, date })))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::exchange::response;

    use super::*;
    use crate::api::Limits;
    use crate::testing::github;

    #[test]
    fn a_read_keeps_the_date_its_answer_names() {
        let release = r#"{"tag_name":"v1","html_url":"https://example/v1"}"#;
        let mut read = github(Limits::default()).release("v1").unwrap().dated();
        let first = read.start();
        assert!(first.url.expose().ends_with("/releases/tags/v1"));
        let sent = ("Date", "Sun, 08 Nov 2026 22:00:00 GMT");
        let release_read = read.0.found(&response(200, &[sent], release));
        let found = Dated {
            item: release_read.unwrap().unwrap(),
            date: Some("2026-11-08T22:00:00Z".parse().unwrap()),
        };
        let dated = read.answer(response(200, &[sent], release)).unwrap();
        assert!(matches!(&dated, Step::Done(Some(dated)) if *dated == found));
        assert_eq!(
            found.date().map(|date| date.to_string()).as_deref(),
            Some("2026-11-08T22:00:00Z")
        );
        assert_eq!(found.item().tag(), "v1");
        assert_eq!(found.clone().into_item().tag(), "v1");
        let undated = read.answer(response(200, &[("Date", "yesterday")], release));
        let unwritten = Dated {
            date: None,
            ..found
        };
        assert!(matches!(&undated, Ok(Step::Done(Some(undated))) if *undated == unwritten));
        let gone = read.answer(response(404, &[sent], "{}")).unwrap();
        assert!(matches!(gone, Step::Done(None)));
    }
}
