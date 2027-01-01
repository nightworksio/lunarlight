//! The project `lunarlight-moth-cli`'s `new` writes for a native process,
//! `tests/starter/field-notes/`, built and run as cargo builds it: its
//! library, the host it serves the library on, its program and its own
//! tests, each from the file `new` writes, so the starter builds against
//! this host as it is.
//!
//! The files are the ones `new field-notes` writes, which that crate's
//! tests hold each of to. The project's manifest is kept as
//! `Cargo.toml.txt`: a `Cargo.toml` there is a package of its own to cargo,
//! which would leave the directory out of this crate's package.

// The project's tests and its program name its library by the project's
// name, as a package's targets do.
extern crate self as field_notes;

/// The project's library, the same on every host, and its `host`
/// module, this host's.
#[cfg(test)]
#[path = "starter/field-notes/src/lib.rs"]
mod library;

#[cfg(test)]
pub use library::*;

/// The project's own tests.
#[cfg(test)]
#[path = "starter/field-notes/tests/api.rs"]
mod api;

/// The project's program, which nothing here runs: it serves until the
/// process is told to stop.
#[cfg(test)]
#[allow(
    dead_code,
    clippy::disallowed_methods,
    reason = "a program's `main` reads its own arguments and environment, and is run by no test"
)]
#[path = "starter/field-notes/src/main.rs"]
mod program;

#[cfg(test)]
mod written {
    use std::error::Error;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use lunarlight_contract::{Contract, diff};
    use lunarlight_moth::TestHost;
    use lunarlight_store::{Current, Kv, MemoryKv, Pair, Stamped, StoreError, Versionstamp};
    use serde_json::json;

    /// The contract the project is written with.
    const RELEASED: &str = include_str!("starter/field-notes/openapi.json");

    #[test]
    fn the_contract_the_program_writes_is_the_released_one() -> Result<(), Box<dyn Error>> {
        let app = field_notes::app(MemoryKv::new())?;
        let document = field_notes::openapi(&app).ok_or("the application describes its routes")?;
        let (released, written) = (Contract::read(RELEASED)?, Contract::read(&document)?);
        let changed = diff(&released, &written);
        assert!(changed.differences().is_empty(), "{changed:?}");
        Ok(())
    }

    /// A store in which another note takes the next number first, as often
    /// as `races` says: a write held to what was read then writes nothing.
    struct Raced {
        kv: MemoryKv,
        races: AtomicUsize,
    }

    impl Current for Raced {}

    impl Kv for Raced {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
            self.kv.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, StoreError> {
            let fewer = |races: usize| races.checked_sub(1);
            let raced = self
                .races
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, fewer);
            if raced.is_ok() {
                return Ok(None);
            }
            self.kv.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, StoreError> {
            self.kv.delete_if(key, expected).await
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
            self.kv.list(prefix).await
        }
    }

    /// A note asks for its number eight times, and no more.
    #[tokio::test]
    async fn a_note_whose_number_another_took_asks_again() -> Result<(), Box<dyn Error>> {
        for (races, status) in [(7, 201), (8, 503)] {
            let store = Raced {
                kv: MemoryKv::new(),
                races: AtomicUsize::new(races),
            };
            let host = TestHost::start(field_notes::app(store)?).await?;
            let added = host
                .post("/notes")
                .header("x-api-version", "1")
                .json(&json!({"text": "Buy milk"}))
                .send()
                .await?;
            added.status(status)?;
        }
        Ok(())
    }
}
