//! What the host decides without the runtime, so that it is tested on any.

pub mod alarm;
pub mod application;
pub mod called;
#[cfg(feature = "gateway")]
pub mod gateway;
pub mod incoming;
pub mod instance;
pub mod jobs;
pub mod pair;
pub mod passes;
pub mod plan;
pub mod polling;
#[cfg(feature = "problem")]
mod problem;
pub mod settle;
pub mod unbound;
pub mod unsent;
pub mod unserved;
