//! Writing a cassette.

use std::str::from_utf8;

use jiff::Timestamp;
use lunarlight_encoding::encode_base64;
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_json::{Indent, LineEnd, New};

use crate::body::{Body, pieces};
use crate::cassette::{Cassette, Exchange};
use crate::read::{ReadError, time};
use crate::{Limits, VERSION};

/// An exchange as the file writes it, with what it holds that is not
/// borrowed from the cassette: its numbers spelled, its headers each one
/// line, a body that is no text in Base64.
struct Written<'c> {
    method: &'c str,
    url: &'c str,
    request: Message<'c>,
    response: Option<(u16, Message<'c>)>,
    failure: Option<&'static str>,
    unconnected: Option<&'static str>,
    latency_ms: Option<u32>,
}

/// What a request and a response both hold: headers and a body.
struct Message<'c> {
    headers: Vec<String>,
    body: Form<'c>,
}

/// A body in the form the file writes it in.
#[derive(Default)]
struct Form<'c> {
    text: Option<Vec<&'c str>>,
    base64: Option<String>,
    omitted: Option<&'static str>,
    scrubbed: bool,
}

fn lines(headers: &[(String, String)]) -> Vec<String> {
    let lines = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"));
    lines.collect()
}

impl<'c> From<&'c Body> for Form<'c> {
    fn from(body: &'c Body) -> Self {
        let (bytes, scrubbed) = match body {
            Body::Held { bytes, scrubbed } => (bytes, *scrubbed),
            Body::Omitted(why) => {
                return Self {
                    omitted: Some(why.name()),
                    ..Self::default()
                };
            }
        };
        let text = from_utf8(bytes).map(pieces).ok();
        Self {
            base64: text.is_none().then(|| encode_base64(bytes)),
            text,
            omitted: None,
            scrubbed,
        }
    }
}

impl<'c> From<&'c Exchange> for Written<'c> {
    fn from(exchange: &'c Exchange) -> Self {
        let Exchange {
            request, answer, ..
        } = exchange;
        Self {
            method: &request.method,
            url: &request.url,
            request: Message {
                headers: lines(&request.headers),
                body: (&request.body).into(),
            },
            response: answer.as_ref().ok().map(|response| {
                let message = Message {
                    headers: lines(&response.headers),
                    body: (&response.body).into(),
                };
                (response.status, message)
            }),
            failure: answer.as_ref().err().copied().map(UnansweredKind::name),
            unconnected: exchange.why().map(UnconnectedKind::name),
            latency_ms: exchange.latency_ms,
        }
    }
}

// Each value below is written with its members in the order format v1
// gives them, and a member that says nothing left out, as v1 writes it.

impl Form<'_> {
    fn value(&self) -> New<'_> {
        let mut members = Vec::new();
        if let Some(text) = &self.text {
            members.push(("text", New::strings(text)));
        }
        if let Some(base64) = &self.base64 {
            members.push(("base64", New::String(base64)));
        }
        if let Some(omitted) = self.omitted {
            members.push(("omitted", New::String(omitted)));
        }
        if self.scrubbed {
            members.push(("scrubbed", New::Bool(true)));
        }
        New::Object(members)
    }
}

impl Message<'_> {
    /// The message, after the members `first`: a request's method and URL,
    /// or a response's status.
    fn value<'v>(&'v self, first: &[(&'v str, New<'v>)]) -> New<'v> {
        let mut members = first.to_vec();
        members.push(("headers", New::strings(&self.headers)));
        members.push(("body", self.body.value()));
        New::Object(members)
    }
}

impl Written<'_> {
    fn value(&self) -> New<'_> {
        let target = [
            ("method", New::String(self.method)),
            ("url", New::String(self.url)),
        ];
        let mut members = vec![("request", self.request.value(&target))];
        if let Some((status, response)) = &self.response {
            let status = [("status", New::from(*status))];
            members.push(("response", response.value(&status)));
        }
        if let Some(failure) = self.failure {
            members.push(("failure", New::String(failure)));
        }
        if let Some(unconnected) = self.unconnected {
            members.push(("unconnected", New::String(unconnected)));
        }
        if let Some(latency) = self.latency_ms {
            members.push(("latency_ms", New::from(latency)));
        }
        New::Object(members)
    }
}

impl Cassette {
    /// The cassette as its file holds it, ending in a newline. The same
    /// cassette is the same text wherever it is written: two spaces for
    /// each level, and strings quoted as `lunarlight_json::quoted` quotes
    /// them, which is how `JSON.stringify` and `serde_json` write them.
    ///
    /// # Errors
    ///
    /// When what it holds is nothing a reader takes, such as a URL that is not
    /// absolute, or it is longer than the default [`Limits`] let a file be:
    /// no file is written that a reader with its defaults cannot read.
    pub fn to_json(&self) -> Result<String, ReadError> {
        let recorded_at = self.recorded_at.map(whole);
        let exchanges: Vec<Written<'_>> = self.exchanges.iter().map(Into::into).collect();
        let mut file = vec![("version", New::from(VERSION))];
        if let Some(recorded_at) = &recorded_at {
            file.push(("recorded_at", New::String(recorded_at)));
        }
        file.push((
            "exchanges",
            New::Array(exchanges.iter().map(Written::value).collect()),
        ));
        let mut json = New::Object(file).indented(Indent::default(), LineEnd::Lf);
        json.push('\n');
        Self::from_json(&json, Limits::new())?;
        Ok(json)
    }
}

/// `time` without what is less than a second.
fn whole(time: Timestamp) -> String {
    format!("{time:.0}")
}

/// Whether the format writes `at`: not where it is before the year 0, as
/// the first instant there is, which a clock that failed tells, is.
pub(crate) fn writes(at: Timestamp) -> bool {
    time(&whole(at)).is_some()
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{UnansweredKind, UnconnectedKind};

    use crate::testing::{answered, asked, cassette, exchange, headers};

    #[test]
    fn what_cannot_be_read_is_not_written() {
        let written = |url| cassette(vec![exchange(asked(url), answered(200, ""))]).to_json();
        assert!(written("https://api.example/").is_ok());
        assert_eq!(written("/relative").unwrap_err().kind(), "invalid");
    }

    #[test]
    fn why_no_connection_was_made_is_written_where_it_tells_something() {
        let written = |answer, unconnected| {
            let mut told = exchange(asked("https://api.example/"), answered(200, ""));
            told.unconnected = unconnected;
            told.answer = answer;
            cassette(vec![told]).to_json().unwrap()
        };
        let down = || Err(UnansweredKind::Unconnected);
        let untrusted = Some(UnconnectedKind::Untrusted);
        assert!(
            written(down(), untrusted)
                .contains("\"failure\": \"unconnected\",\n      \"unconnected\": \"untrusted\"\n")
        );
        let plain = written(down(), None);
        assert!(plain.contains("\"failure\": \"unconnected\"\n"));
        assert_eq!(written(down(), Some(UnconnectedKind::Other)), plain);
        for (answer, held) in [
            (Err(UnansweredKind::TimedOut), Err(UnansweredKind::TimedOut)),
            (Ok(answered(200, "")), Ok(answered(200, ""))),
        ] {
            assert_eq!(written(answer, untrusted), written(held, None));
        }
    }

    #[test]
    fn a_time_is_written_in_whole_seconds() {
        let mut made = cassette(vec![]);
        made.recorded_at = Some("2027-01-15T08:00:00.999Z".parse().unwrap());
        assert_eq!(
            made.to_json().unwrap(),
            "{\n  \"version\": 1,\n  \"recorded_at\": \"2027-01-15T08:00:00Z\",\n  \"exchanges\": []\n}\n"
        );
    }

    #[test]
    fn a_header_is_one_line() {
        let mut request = asked("https://api.example/");
        request.headers = headers(&["Accept: */*", "X: a: b"]);
        let json = cassette(vec![exchange(request, answered(200, ""))]).to_json();
        assert!(json.unwrap().contains("\"X: a: b\"\n"));
    }
}
