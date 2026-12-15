//! One message posted, looked up by its id: where it can be read.
//!
//! Slack answers a message posted with its timestamp alone, and a link to
//! the message is asked of it apart, so that an application that tells
//! someone where to read a post links to the message itself.

use lunarlight_http::{Request, Response};

use crate::act::segment;
use crate::answer::{MOST_ANSWER_BYTES, Posted, member, object};
use crate::error::{Error, Kind};
use crate::post::web;
use crate::target::{Target, Way};
use crate::vendor::Vendor;

impl Target {
    /// The request for the link to `message`, which this target posted:
    /// Slack's `chat.getPermalink`, of the target's channel and the
    /// message's timestamp, and its workspace where the target is
    /// [`in_team`](Self::in_team)
    /// (<https://docs.slack.dev/reference/methods/chat.getPermalink/>).
    /// It reads at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API, whose
    /// other vendors give a message's link where they give one, in their
    /// answer to it; [`Kind::BadId`] where `message` is another vendor's
    /// or has no id.
    pub fn permalink(&self, message: &Posted) -> Result<Request, Error> {
        let (Way::Api { base, place, .. }, Vendor::Slack) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let ts = self.aimed(message)?;
        let url = format!(
            "{base}/chat.getPermalink?channel={}&message_ts={}{}",
            segment(place),
            segment(ts),
            self.team_query('&'),
        );
        Ok(self.reading(url, MOST_ANSWER_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`permalink`](Self::permalink) wrote, says: the link to the
    /// message.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), such as [`Kind::Refused`] with Slack's
    /// `message_not_found` for a message that is not there; and
    /// [`Kind::BadId`] where the answer names no link that is a web
    /// address.
    pub fn read_permalink(&self, response: &Response) -> Result<String, Error> {
        let vendor = self.vendor;
        self.read(response)?;
        response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES)
            .and_then(object)
            .and_then(|read| {
                member(&read, "permalink").and_then(|link| link.as_str().map(ToOwned::to_owned))
            })
            .filter(|link| web(link))
            .ok_or_else(|| {
                Error::of(Kind::BadId, vendor).answered(response.status, None, None, None)
            })
    }
}

#[cfg(test)]
mod tests;
