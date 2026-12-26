//! The directory of the application every host is held to,
//! `lunarlight_moth::conformance`, on a host that keeps files and streams
//! bodies: the cases of `vectors/moth/hosts/files/` ask it.

use std::error::Error;

use lunarlight_clock::{Clock, Timestamp};
use lunarlight_crypto::SharedKey;
use lunarlight_files::{FEWEST_KEY_BYTES, Grants, OpenedFiles, StagedFiles};
use lunarlight_moth::{App, Hold};
use lunarlight_secret::Secret;

use crate::{AppFiles, Served};

/// Each byte of the key its grants are signed with, which is no secret: the
/// cases hold grants of it.
pub const KEY: u8 = 7;

/// The route its grants are for.
pub const ROUTE: &str = "files";

/// The clock its grants are checked by, which stands a second into 1970, so
/// that a grant of a case holds however long after it was written.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stopped;

/// Where [`Stopped`] stands.
const STANDS: Timestamp = Timestamp::constant(1, 0);

impl Clock for Stopped {
    fn now(&self) -> Timestamp {
        STANDS
    }
}

/// `app`, with `files`, the host's own, served below `/files`.
///
/// # Errors
///
/// Where a route cannot be added, which none of these is.
pub fn serving<C, K, F>(app: App<C, K>, files: F) -> Result<App<C, K>, Box<dyn Error>>
where
    C: Send + Sync + 'static,
    K: Hold,
    F: OpenedFiles + StagedFiles + Send + 'static,
{
    let key = SharedKey::new(Secret::new(vec![KEY; FEWEST_KEY_BYTES]))?;
    let grants = Grants::new(key, ROUTE, Stopped)?;
    Ok(app.serve_files("/files", Served::new(files, grants))?)
}
