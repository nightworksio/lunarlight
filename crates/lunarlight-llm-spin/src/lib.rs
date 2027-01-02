//! Layer 2, engines, runtime adapter: `lunarlight-llm`'s `Infer` port over
//! the models Spin runs, through its `llm` interface.
//!
//! `SpinLlm` is an `Infer` over `fermyon:spin/llm@2.0.0`'s `infer`. It
//! hands the interface the model and the one prompt an `Inference` holds,
//! with the most tokens and the ask's temperature.
//!
//! The text the model generated is read with `Inference::read_counted`,
//! with the tokens Spin counts apart, and an error the interface returns
//! with `Inference::failed`: the answer is held to the schema in
//! `lunarlight-llm`, as a provider's is over HTTP.
//!
//! The rest of what the interface takes, how the next token is drawn, is a
//! [`Sampling`], Spin's own unless the caller sets another.
//!
//! `SpinLlm` exists on `wasm32-wasip2`, in a component Spin runs: anywhere
//! else this crate holds the `Sampling` alone. The interface answers before
//! its call returns, so the port's future is answered when it is first
//! polled, and a component that runs no executor polls it once.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod sampling;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod spin;

pub use sampling::Sampling;
#[cfg(all(target_os = "wasi", target_env = "p2"))]
pub use spin::SpinLlm;
