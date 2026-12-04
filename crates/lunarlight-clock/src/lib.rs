//! Layer 0, base: the ports a component reads the time and waits through.
//!
//! A component that asks the operating system for the time cannot be tested
//! at a chosen instant, and cannot run where there is no operating system to
//! ask, as in a Worker. So the time is handed in through `Clock`. Waiting is
//! a separate port, `Timer`, because most components only read the time, and
//! one that never sleeps should not need a host that can.
//!
//! TODO(P1.2): lift `Clock` and `Timer` from Herald's and Lemonfiber's ports.
//! Nothing is here yet.

#![forbid(unsafe_code)]
