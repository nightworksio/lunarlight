//! Tools, host: what a script asks of image registries, package registries,
//! versions and forges, as one command, `lunarlight-ask`.
//!
//! A script wants the tags of an image, the highest version of a package,
//! which of two versions is the later, or the releases of a repository. In
//! shell and in Python that is a `curl`, a page that was never asked for and
//! a token in the process list. The command asks through the kit's own
//! engines, `oci`, `registry`, `version` and `forge`, so a script in any
//! language has them by starting one program.
//!
//! ```text
//! lunarlight-ask oci manifest ghcr.io/acme/app:1.4 --platform linux/arm64
//! lunarlight-ask registry versions npm @acme/app
//! lunarlight-ask version compare tag 4.0.15-ls123 4.0.15-ls124 --form '{version}-ls{build}'
//! lunarlight-ask forge releases github acme/app --token-env GITHUB_TOKEN
//! ```
//!
//! It reads and never writes: no question changes anything at a service.
//!
//! # The questions
//!
//! | Question | What it answers |
//! |---|---|
//! | `oci tags <image>` | every tag of the image's repository |
//! | `oci manifest <image>` | its digest, and the platforms or the layers it lists, or the image of one `--platform` |
//! | `oci referrers <image>` | the signatures, attestations and bills of materials that refer to it, or those of one `--type` |
//! | `registry versions <registry> <package>` | its versions, the newest and the highest; `--pre-releases` lets the highest be one |
//! | `registry packages <registry> <namespace>` | the packages of a scope, a vendor, an owner or a namespace; a Python index lists none |
//! | `version read <scheme> <version>` | the version as its scheme writes it, and whether it is a pre-release |
//! | `version compare <scheme> <one> <other>` | how the one stands against the other, and the size of the step; `--form` says how two tags are written, and orders them by every number they hold |
//! | `version bump <message>` | the packages a dependency bot's title or commit message moves; `-` reads it from the standard input |
//! | `forge releases`, `tags`, `commits`, `issues`, `pulls` `<forge> <repository>` | each of them, listed |
//! | `forge release`, `tag`, `commit`, `issue`, `pull` `<forge> <repository> <name>` | one of them |
//! | `forge checks <forge> <repository> <commit>` | what each check of the commit came to |
//! | `forge file <forge> <repository> <path>` | the file, as text, or in base64 where it is none |
//! | `forge compare <forge> <repository> <base> <head>` | how far each is ahead of the other |
//!
//! A registry is `npm`, `crates-io`, `packagist`, `pypi` or `docker-hub`; a
//! scheme `semver`, `composer`, `pep440` or `tag`; a forge `github`,
//! `gitlab` or `forgejo`. `lunarlight-ask --help` lists every option.
//!
//! # The answer
//!
//! One JSON object, on one line of the standard output, and the exit code
//! `0`. Nothing else is written there: where there is no answer, the
//! standard output is empty.
//!
//! It holds what a service said, so every control character in it, every
//! character that shows as nothing and every `#` is written as JSON's escape
//! of it, and so in a problem: none acts on a terminal or on a CI's log, and
//! whatever reads the JSON reads the character. A script that prints one
//! shows it as it is.
//!
//! A listing is read page by page to its end, or says that it was not:
//! `whole` is `false` where it stopped with more to read. A script that acts
//! on what is *not* listed reads `whole` first.
//!
//! - A forge's listing stops at 1,000 items, or at `--most`.
//! - crates.io's and Docker Hub's versions stop after ten pages of a
//!   hundred, or after the pages `--most` takes, the newest read first.
//! - An image's tags, its referrers, a namespace's packages, and the
//!   versions of a registry that answers them all at once come in no order
//!   of age, so one longer than is read is refused as `ASK_TOO_LONG` and
//!   never cut. `--most` takes up to a million of an image's tags, and ten
//!   thousand of any other listing.
//! - `--page` asks for fewer items at a time, where a page is longer than is
//!   read: a hundred releases with long notes, say.
//!
//! # The problem
//!
//! Where there is no answer, one problem document (RFC 9457) on one line of
//! the standard error, as every component explains one: `code`, `detail`,
//! `means` and `todo`. The exit code says which kind of problem it is, for a
//! script that reads nothing else.
//!
//! Beside them it has the engine's own word for what went wrong as `kind`,
//! the status a service answered with as `answered`, what was said of it as
//! `said`, and `retry_after`, in seconds, where the service named a wait.
//!
//! ## `ASK_FAILED`
//!
//! Exit 1. The command could not do its own part: the answer could not be
//! written, or no client could be set up.
//!
//! ## `ASK_USAGE`
//!
//! Exit 2. The question is not one of these, or something in it is not
//! written as it should be. Nothing was asked of any service.
//!
//! ## `ASK_MISSING`
//!
//! Exit 3. What was asked for is not there, or the credential may not see
//! it: a forge answers the two alike.
//!
//! ## `ASK_REFUSED`
//!
//! Exit 4. The service asks for a credential that was not given, or refuses
//! the one that was.
//!
//! ## `ASK_LIMITED`
//!
//! Exit 5. The service's rate limit was reached. `retry_after` says when it
//! ends, where the service did.
//!
//! ## `ASK_KEPT_IN`
//!
//! Exit 6. The request would have led to an address that is not on the
//! public internet, or to a host `--inside` does not name. It was not sent.
//!
//! ## `ASK_UNREACHED`
//!
//! Exit 7. The service could not be reached, broke off, or answered that it
//! cannot answer now. Asking again may succeed.
//!
//! ## `ASK_LATE`
//!
//! Exit 8. The answer did not come whole within `--timeout`.
//!
//! ## `ASK_TOO_LONG`
//!
//! Exit 9. The service answered more than is read, and a cut answer would
//! have misled.
//!
//! ## `ASK_UNREADABLE`
//!
//! Exit 10. The service's answer is not what it should be.
//!
//! # The credential
//!
//! A credential is never an argument, as every process of a machine can read
//! another's. It comes from the environment or the standard input:
//!
//! - `--token-env NAME` reads the variable `NAME`, or the file `NAME_FILE`
//!   names;
//! - `--token-stdin` reads the standard input to its end, less one line
//!   ending;
//! - `--user NAME` is the account it is of, where the service asks for one:
//!   an image registry, a Python index and Docker Hub do.
//!
//! No variable is read that was not named, so a token lying in the
//! environment goes nowhere unasked. The credential is in no output: it is
//! taken out of every text of the answer and of the problem, should a
//! service say it back, and a refused argument is never quoted. A file that
//! is no text is answered in base64 as it is, whatever it holds. One of fewer
//! than 8 bytes is refused, as it stands in an answer by chance.
//!
//! # Where a request may lead
//!
//! To the public internet, over HTTPS. Each name is looked up once, every
//! address it stands for is judged, and the request goes to those that were,
//! so a name that leads inside is refused as `ASK_KEPT_IN` before anything
//! is sent. A redirect is followed five times at most, each held to the
//! same, and a credential goes to no other origin along with one.
//!
//! `--inside HOST` names a host of your own, and then **requests lead to
//! the hosts named so and to no other**, wherever each is, and over plain
//! HTTP where `--api` says so. Name every host the service leads to, its
//! token service among them.
//!
//! Where such a name leads is not judged, so name a host only where you
//! trust whoever answers for its name.
//!
//! `--api URL` is where the API is, for a service of your own or a mirror,
//! and `--token-service URL` another origin an image registry may send for a
//! token to. No proxy is used, whatever the environment names.
//!
//! # Bounds
//!
//! A question has 60 seconds in all, or `--timeout`, up to 600, and each
//! engine reads as many bytes of an answer as it documents and no more.
//! crates.io refuses a request that does not say who sends it, so a
//! question to it takes `--agent 'my-script (me@my-script.example)'`.
//!
//! A message somebody else wrote, as a pull request's title is, is handed to
//! `version bump -` on the standard input: as an argument it may be an option
//! or the `-` itself.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "problem")]
mod command;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;

#[cfg(feature = "problem")]
pub use command::{ANSWERED, CODES, USAGE, run, run_over};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why the
/// command has no answer into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
