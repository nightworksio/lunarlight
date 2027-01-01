//! What the tests of more than one module share.

use crate::body::Body;
use crate::cassette::{Answered, Asked, Cassette, Exchange};

pub(crate) fn asked(url: &str) -> Asked {
    Asked {
        method: "GET".to_owned(),
        url: url.to_owned(),
        headers: Vec::new(),
        body: Body::new(""),
    }
}

pub(crate) fn answered(status: u16, body: &str) -> Answered {
    Answered {
        status,
        headers: Vec::new(),
        body: Body::new(body),
    }
}

pub(crate) fn exchange(request: Asked, response: Answered) -> Exchange {
    Exchange {
        request,
        answer: Ok(response),
        unconnected: None,
        latency_ms: None,
    }
}

pub(crate) fn cassette(exchanges: Vec<Exchange>) -> Cassette {
    Cassette {
        recorded_at: None,
        exchanges,
    }
}

/// `headers`, each written as one line.
pub(crate) fn headers(lines: &[&str]) -> Vec<(String, String)> {
    let lines = lines.iter().map(|line| line.split_once(": ").unwrap());
    lines
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}
