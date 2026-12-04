//! Layer 1, values: an HTTP request and response as plain values, and the
//! port one is sent through.
//!
//! This is not a client. It is the shape a request has before any client
//! sees it, so that the egress policy, a recorder and a fake can all stand
//! between a component and the network without knowing which client sends.
//! A URL and a header value are `SecretText`, because both carry tokens, so
//! printing a request cannot print one. A status code is an answer, never an
//! error: the error type means that nothing answered.
//!
//! TODO(P1.3): merge Herald's and Lemonfiber's `http` ports as SPEC 2.2 says,
//! with the `DynHttp` wrapper. Nothing is here yet.

#![forbid(unsafe_code)]
