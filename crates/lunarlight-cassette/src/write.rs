//! Writing a cassette.

use std::str::from_utf8;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use lunarlight_http::UnansweredKind;
use serde::Serialize;

use crate::body::{Body, pieces};
use crate::cassette::{Cassette, Exchange};
use crate::read::ReadError;
use crate::{Limits, VERSION};

/// The file. Its fields, and those below, are written in the order they are in.
#[derive(Serialize)]
struct File<'c> {
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    recorded_at: Option<String>,
    exchanges: Vec<Written<'c>>,
}

#[derive(Serialize)]
struct Written<'c> {
    request: Request<'c>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response: Option<Response<'c>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latency_ms: Option<u32>,
}

#[derive(Serialize)]
struct Request<'c> {
    method: &'c str,
    url: &'c str,
    headers: Vec<String>,
    body: Form<'c>,
}

#[derive(Serialize)]
struct Response<'c> {
    status: u16,
    headers: Vec<String>,
    body: Form<'c>,
}

#[derive(Serialize, Default)]
struct Form<'c> {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Vec<&'c str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    omitted: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scrubbed: Option<bool>,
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
            Body::Held { bytes, scrubbed } => (bytes, scrubbed.then_some(true)),
            Body::Omitted(why) => {
                return Self {
                    omitted: Some(why.name()),
                    ..Self::default()
                };
            }
        };
        let text = from_utf8(bytes).map(pieces).ok();
        Self {
            base64: text.is_none().then(|| STANDARD.encode(bytes)),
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
            request: Request {
                method: &request.method,
                url: &request.url,
                headers: lines(&request.headers),
                body: (&request.body).into(),
            },
            response: answer.as_ref().ok().map(|response| Response {
                status: response.status,
                headers: lines(&response.headers),
                body: (&response.body).into(),
            }),
            failure: answer.as_ref().err().copied().map(UnansweredKind::name),
            latency_ms: exchange.latency_ms,
        }
    }
}

impl Cassette {
    /// The cassette as its file holds it, ending in a newline. The same
    /// cassette is the same text wherever it is written.
    ///
    /// # Errors
    ///
    /// When what it holds is nothing a reader takes, such as a URL that is not
    /// absolute, or it is longer than the default [`Limits`] let a file be:
    /// no file is written that a reader with its defaults cannot read.
    pub fn to_json(&self) -> Result<String, ReadError> {
        let file = File {
            version: VERSION,
            recorded_at: self.recorded_at.map(whole),
            exchanges: self.exchanges.iter().map(Into::into).collect(),
        };
        let mut json = serde_json::to_string_pretty(&file).or(Err(ReadError::NotJson))?;
        json.push('\n');
        Self::from_json(&json, Limits::new())?;
        Ok(json)
    }
}

/// `time` without what is less than a second.
fn whole(time: Timestamp) -> String {
    format!("{time:.0}")
}

#[cfg(test)]
mod tests {
    use crate::testing::{answered, asked, cassette, exchange, headers};

    #[test]
    fn what_cannot_be_read_is_not_written() {
        let written = |url| cassette(vec![exchange(asked(url), answered(200, ""))]).to_json();
        assert!(written("https://api.example/").is_ok());
        assert_eq!(written("/relative").unwrap_err().kind(), "invalid");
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
