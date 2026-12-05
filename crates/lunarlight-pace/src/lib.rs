//! Layer 3, edges: how fast and how many outbound requests may go.
//!
//! A run that probes a service sends as fast as its loop turns, and a loop
//! that goes wrong sends without end. This holds the requests of a run to a
//! rate, and refuses them once the run's budget is spent, in front of any
//! `Http`. Where a request may go is the egress
//! policy's to say; this says how fast and how much.

#![forbid(unsafe_code)]
