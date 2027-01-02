//! Every vector of the engines the bridge carries, answered through the C
//! ABI by the bridge's own runners.
//!
//! The runners are the bridge's files, which reach the surface through
//! `crate::surface` alone. Here that surface is written over this crate's
//! functions as a C caller calls them, so each vector crosses the ABI: its
//! request lent as a pointer and a length, its answer read back from the
//! buffer or the handle the library wrote, every question of the loop
//! answered through a task, and each handle freed with its own `_free`.

/// The surface the runners answer through: the bridge's, through the C
/// ABI.
#[cfg(test)]
#[path = "../surface/mod.rs"]
mod surface;

#[cfg(test)]
#[path = "../../../bridge/tests/vectors/cassette.rs"]
mod cassette;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/cloudevents.rs"]
mod cloudevents;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/doctor.rs"]
mod doctor;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/egress.rs"]
mod egress;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/hls.rs"]
mod hls;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/http.rs"]
mod http;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/locale.rs"]
mod locale;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/messageformat.rs"]
mod messageformat;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/openid.rs"]
mod openid;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/problem.rs"]
mod problem;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/redact.rs"]
mod redact;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/schedule.rs"]
mod schedule;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/secret.rs"]
mod secret;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/session.rs"]
mod session;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/statement.rs"]
mod statement;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/time.rs"]
mod time;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/token.rs"]
mod token;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/trace.rs"]
mod trace;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/webauthn.rs"]
mod webauthn;
#[cfg(test)]
#[path = "../../../bridge/tests/vectors/webhook.rs"]
mod webhook;
