//! Every vector of the engines the bridge carries, answered through its
//! surface of JSON and bytes on the host.
//!
//! Each module reads the whole of `vectors/<component>/` when the test
//! runs, through `lunarlight-testkit`, and answers each vector as a binding
//! over the bridge would: the request written as JSON, the answer read back
//! from JSON, and every question the bridge asks answered by a host of the
//! test's own. What a vector's `input` and `expect` hold is in the
//! component's `README.md` under `vectors/`, for every implementation that
//! reads them. A binding over the bridge answers the vectors as these do,
//! so a language whose package holds the same shapes needs nothing of its
//! own to be right.
//!
//! The runners reach the surface through [`surface`] alone, so a binding
//! that answers through a surface of the same shape, as `lunarlight-c`
//! does through its C ABI, runs these very runners over its own.

/// The surface the runners answer through: the bridge's own, where a
/// feature carries an engine whose vectors are run.
#[cfg(all(
    test,
    any(
        feature = "cassette",
        feature = "cloudevents",
        feature = "doctor",
        feature = "egress",
        feature = "hls",
        feature = "http",
        feature = "locale",
        feature = "messageformat",
        feature = "openid",
        feature = "problem",
        feature = "redact",
        feature = "secret",
        feature = "session",
        feature = "statement",
        feature = "token",
        feature = "trace",
        feature = "webauthn",
        feature = "webhook",
        feature = "zones"
    )
))]
mod surface {
    pub use lunarlight_bridge::*;
}

#[cfg(test)]
mod cassette;
#[cfg(test)]
mod cloudevents;
#[cfg(test)]
mod doctor;
#[cfg(test)]
mod egress;
#[cfg(test)]
mod hls;
#[cfg(test)]
mod http;
#[cfg(test)]
mod locale;
#[cfg(test)]
mod messageformat;
#[cfg(test)]
mod openid;
#[cfg(test)]
mod problem;
#[cfg(test)]
mod redact;
#[cfg(test)]
mod schedule;
#[cfg(test)]
mod secret;
#[cfg(test)]
mod session;
#[cfg(test)]
mod statement;
#[cfg(test)]
mod time;
#[cfg(test)]
mod token;
#[cfg(test)]
mod trace;
#[cfg(test)]
mod webauthn;
#[cfg(test)]
mod webhook;
