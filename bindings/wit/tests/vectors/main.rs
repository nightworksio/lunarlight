//! Every vector of the engines the bridge carries, answered through the
//! component by the bridge's own runners.
//!
//! This is built into a component of its own, which imports the world that
//! `lunarlight-wit-component` exports. `tests/wasmtime.mjs` composes the two
//! and runs them under wasmtime, so each vector crosses the boundary between
//! two components as an application's call does: its request a value of the
//! world's types, its answer one too, and every secret a handle.
//!
//! The runners are the bridge's files, which reach the surface through
//! `crate::surface` alone. Here that surface reads the JSON they write as the
//! world's types, with the rows the component writes its own by
//! (`src/bound.rs`), calls the component, and writes its answer as JSON.
//!
//! A vector may ask what no value of a type can say, such as a step of a code
//! that is half a number. No caller of the component can ask it, so the
//! bridge answers it here, and `surface::unsaid` holds the operations that
//! happens for to a list.

// Beside a component there is nothing to call, so elsewhere this is empty.
#![cfg(all(target_os = "wasi", target_env = "p2"))]

#[cfg(test)]
#[macro_use]
#[path = "../../src/bound.rs"]
mod bound;
#[cfg(test)]
#[path = "../../src/shapes.rs"]
mod shapes;

/// The world from its caller's side.
#[cfg(test)]
#[allow(
    clippy::ref_option_ref,
    reason = "a secret that may be left out is lent, and serde's derive takes a reference to the field"
)]
mod caller {
    bound! {
        inline: r"
            package nightworksio:caller;

            world caller {
                import nightworksio:lunarlight/carried@0.1.0;
                import nightworksio:lunarlight/secret@0.1.0;
                import nightworksio:lunarlight/said@0.1.0;
                import nightworksio:lunarlight/cassette@0.1.0;
                import nightworksio:lunarlight/cloudevents@0.1.0;
                import nightworksio:lunarlight/doctor@0.1.0;
                import nightworksio:lunarlight/egress@0.1.0;
                import nightworksio:lunarlight/hls@0.1.0;
                import nightworksio:lunarlight/http@0.1.0;
                import nightworksio:lunarlight/locale@0.1.0;
                import nightworksio:lunarlight/messageformat@0.1.0;
                import nightworksio:lunarlight/openid@0.1.0;
                import nightworksio:lunarlight/problem@0.1.0;
                import nightworksio:lunarlight/redact@0.1.0;
                import nightworksio:lunarlight/schedule@0.1.0;
                import nightworksio:lunarlight/session@0.1.0;
                import nightworksio:lunarlight/statement@0.1.0;
                import nightworksio:lunarlight/time@0.1.0;
                import nightworksio:lunarlight/token@0.1.0;
                import nightworksio:lunarlight/trace@0.1.0;
                import nightworksio:lunarlight/webauthn@0.1.0;
                import nightworksio:lunarlight/webhook@0.1.0;
            }
        ",
        path: "wit",
        world: "nightworksio:caller/caller",
    }
}

#[cfg(test)]
mod calls;
#[cfg(test)]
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
