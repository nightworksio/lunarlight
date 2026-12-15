//! OTLP over gRPC as far as it is bytes: the path each signal's service is
//! called at, a message framed as gRPC frames one, and the status a
//! collector answers with, read. What sends it over HTTP/2 is a runtime's,
//! and stands in a crate of its own: this one names none.
//!
//! An export over gRPC is a request as any other here, sent through the
//! `lunarlight_http::Http` port to a client that speaks HTTP/2 and hands
//! the answer's trailers back among its headers, as `lunarlight-trace-grpc`
//! does; so a tracer, a meter and a logger send over gRPC as they send
//! over HTTP, and count what came of it alike.

use crate::export::Signal;

/// The media type of a gRPC call whose messages are protobuf.
pub const GRPC: &str = "application/grpc";

/// The header, or the trailer, a gRPC answer says its status in.
pub const STATUS: &str = "grpc-status";

/// The header, or the trailer, a gRPC answer says why in, where its status
/// is not `0`.
pub const MESSAGE: &str = "grpc-message";

/// The status of a call that went well.
pub const OK: u32 = 0;

/// The status of a call whose answer said none, as gRPC reads one: an
/// error of an unknown kind.
pub const UNKNOWN: u32 = 2;

/// The statuses OTLP says a client may send again after: the call was
/// cancelled, ran out of time, found the collector out of room, was
/// aborted, out of range, the collector away, or its data lost.
pub const RETRYABLE: [u32; 7] = [1, 4, 8, 10, 11, 14, 15];

/// The most bytes of one message read from a gRPC answer: a partial
/// success, which is a few hundred.
const MOST_MESSAGE: usize = 64 << 10;

/// The path the collector's service for `signal` is called at: its
/// service's full name and its one method, `Export`.
#[must_use]
pub const fn path(signal: Signal) -> &'static str {
    match signal {
        Signal::Traces => "/opentelemetry.proto.collector.trace.v1.TraceService/Export",
        Signal::Metrics => "/opentelemetry.proto.collector.metrics.v1.MetricsService/Export",
        Signal::Logs => "/opentelemetry.proto.collector.logs.v1.LogsService/Export",
    }
}

/// `message` framed as gRPC frames one: a byte that says it is not
/// compressed, its length in four bytes, big-endian, and the message.
#[must_use]
pub fn framed(message: &[u8]) -> Vec<u8> {
    let length = u32::try_from(message.len()).unwrap_or(u32::MAX);
    let mut framed = Vec::with_capacity(message.len().saturating_add(5));
    framed.push(0);
    framed.extend_from_slice(&length.to_be_bytes());
    framed.extend_from_slice(message);
    framed
}

/// The first message `body` frames; none where it frames none whole, or
/// one that is compressed, which no request here asked for, or one longer
/// than a collector's answer is.
#[must_use]
pub fn unframed(body: &[u8]) -> Option<&[u8]> {
    let (&compressed, rest) = body.split_first()?;
    if compressed != 0 {
        return None;
    }
    let (length, rest) = rest.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
    if length > MOST_MESSAGE {
        return None;
    }
    rest.get(..length)
}

/// The status a gRPC answer's headers and trailers say, `status` being
/// the value of its `grpc-status`: [`UNKNOWN`] where it says none, or one
/// that is no number, as gRPC reads such an answer.
#[must_use]
pub fn status(status: Option<&str>) -> u32 {
    status
        .and_then(|status| status.trim().parse().ok())
        .unwrap_or(UNKNOWN)
}

#[cfg(test)]
mod tests;
