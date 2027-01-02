//! Layer 2, engines, runtime adapter: `lunarlight-llm`'s `Infer` port over
//! the models Cloudflare Workers AI runs, through a Worker's binding.
//!
//! `WorkersAi` is an `Infer` over the binding a Worker has to Workers AI,
//! `env.AI`. It hands `env.AI.run` the model and the inputs an `Inference`
//! holds, and reads what the binding resolves to with `Inference::read` and
//! what it throws with `Inference::failed`. So the answer is bounded, held
//! to the schema and told apart by its kind in `lunarlight-llm`, as a
//! provider's is over HTTP.
//!
//! It exists on `wasm32-unknown-unknown`, beside the JavaScript host that
//! has the binding: anywhere else this crate is empty. A program that
//! reaches Workers AI from elsewhere asks its REST API, a chat-completions
//! server, through `lunarlight-llm`'s `Api::chat`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod binding;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use binding::WorkersAi;
