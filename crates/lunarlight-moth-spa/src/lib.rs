//! Moth, a feature crate: a built single-page app, served by an application
//! beside its own routes.
//!
//! The app is `lunarlight-spa`'s, which checks it and answers for it. This
//! crate joins it to an application: [`AppSpa::spa`] adds a route for each
//! file and each path of it.
//!
//! ```
//! use lunarlight_moth::{App, TestHost};
//! use lunarlight_moth_spa::AppSpa;
//! use lunarlight_spa::{Asset, Page, Spa};
//! use lunarlight_testkit::answered;
//!
//! let page = r#"<!doctype html><script type="module" src="/app-3f9c2a1b.js"></script>"#;
//! let site = Spa::new(Page::new(page.as_bytes()))
//!     .asset(Asset::hashed("/app-3f9c2a1b.js", "text/javascript", &b"start()"[..]))
//!     .path("/")
//!     .path("/notes/{id}")
//!     .site()?;
//! let app = App::new(())
//!     .get("/api/notes", || async { "the notes" })?
//!     .spa(site)?;
//!
//! let host = answered(TestHost::start(app))??;
//! host.get("/notes/7").answer()?.status(200)?.text(page)?;
//! host.get("/api/notes").answer()?.text("the notes")?;
//! host.get("/api/note").answer()?.status(404)?.member("kind", &"not_found".into())?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Routes, and no fallback
//!
//! Each file and each path is a route of the application's table, a `GET`
//! and its `HEAD`. So everything the application serves is in its list of
//! routes; a path that is none of them is its own `404`, as a problem
//! document; one asked by another method is its `405`; and a route that
//! stands where the app has a path is refused as the application is built.
//!
//! What a request passes before a route, it passes before these: the guards,
//! the limits, the admissions and the middleware. A page is served to whoever
//! may reach it, so an application that signs people in lets the page through
//! and guards the API the page asks.
//!
//! # Its headers
//!
//! Every answer of the app carries the security headers `lunarlight-spa`
//! made for its page, in place of the application's: the page needs its own
//! policy, and a worker of the app is held to the one of its script.
//! `Strict-Transport-Security` is the application's still, as it knows
//! whether its clients come over TLS.
//!
//! # Hosts
//!
//! Every host serves it alike. On one that builds the application for each
//! request, as Spin and Fastly do, an app read from a list hashes nothing at
//! the start.
//!
//! A platform that serves static files itself does the hashed files better:
//! Workers' static assets, a CDN or a proxy in front of a process answer
//! them near the visitor, with no program run and none of its memory spent.
//!
//! Give them the files whose names hold a hash, and keep the page here: its
//! policy is made of it, and it is what tells an unknown path from one of
//! the app's. A path such a platform answers never reaches the application,
//! so its files and the app's page are of one build.
//!
//! # Its place
//!
//! A feature crate is a part an application may leave out, builds for both
//! wasm32 targets, and reaches no runtime. This one names Moth's core and
//! the components.
//!
//! With the `problem` feature, on by default as Moth's core has it, a
//! [`SpaError`] explains itself as a `lunarlight_problem::Problem` under the
//! application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
mod error;
#[cfg(feature = "problem")]
mod problem;

pub use app::AppSpa;
pub use error::SpaError;
