//! Holders of a claim that live and end as a test says.

use std::collections::BTreeMap;
use std::sync::Arc;

use lunarlight_claim::{Life, Presence, PresenceError, Present};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Presence`] in memory: the presences it makes are `presence-1`,
/// `presence-2` and so on. Each lives until it is dropped, or until the test
/// ends it as a process that dies would. Its clones are one host.
#[derive(Debug, Clone, Default)]
pub struct FakePresence(Arc<Held<Host>>);

#[derive(Default)]
struct Host {
    made: usize,
    /// Each presence that was made and not forgotten.
    known: BTreeMap<String, Life>,
    blind: bool,
    fails: Option<PresenceError>,
}

/// A presence, gone once it is dropped.
struct Shown {
    host: FakePresence,
    name: String,
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.host.end(&self.name);
    }
}

impl FakePresence {
    /// A host nobody is present on.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the holder whose presence is `name`, as a process that dies
    /// does, whether or not the test holds it still.
    pub fn end(&self, name: &str) {
        if let Some(life) = self.0.lock().known.get_mut(name) {
            *life = Life::Gone;
        }
    }

    /// Has the host say [`Life::Unknown`] of everybody where `blind` says
    /// so, as a host does of a holder on another machine.
    pub fn blind(&self, blind: bool) {
        self.0.lock().blind = blind;
    }

    /// Fails to make the next presence, with `error`.
    pub fn fail_next(&self, error: PresenceError) {
        self.0.lock().fails = Some(error);
    }

    /// The presences that were made and not forgotten, living or gone: what
    /// a test asks to see that none is left behind.
    #[must_use]
    pub fn known(&self) -> Vec<String> {
        self.0.lock().known.keys().cloned().collect()
    }

    fn enter_now(&self) -> Result<Present, PresenceError> {
        let mut host = self.0.lock();
        if let Some(error) = host.fails.take() {
            return Err(error);
        }
        // No test makes `usize::MAX` presences.
        host.made = host.made.saturating_add(1);
        let name = format!("presence-{}", host.made);
        host.known.insert(name.clone(), Life::Lives);
        let shown = Shown {
            host: self.clone(),
            name: name.clone(),
        };
        Ok(Present::new(name, shown))
    }

    fn ask_now(&self, name: &str) -> Life {
        let host = self.0.lock();
        if host.blind {
            return Life::Unknown;
        }
        host.known.get(name).copied().unwrap_or(Life::Unknown)
    }
}

impl Presence for FakePresence {
    async fn enter(&self) -> Result<Present, PresenceError> {
        awaited(|| self.enter_now()).await
    }

    async fn ask(&self, name: &str) -> Life {
        awaited(|| self.ask_now(name)).await
    }

    async fn forget(&self, name: &str) {
        awaited(|| self.0.lock().known.remove(name)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    #[test]
    fn a_presence_lives_until_it_is_dropped_ended_or_forgotten() {
        let host = FakePresence::new();
        let first = finished(host.enter()).unwrap();
        let second = finished(host.clone().enter()).unwrap();
        assert_eq!(first.name(), Some("presence-1"));
        assert_eq!(second.name(), Some("presence-2"));
        let ask = |name| finished(host.ask(name));
        assert_eq!(ask("presence-1"), Life::Lives);
        drop(first);
        assert_eq!(ask("presence-1"), Life::Gone);
        assert_eq!(ask("presence-2"), Life::Lives);
        host.end("presence-2");
        assert_eq!(ask("presence-2"), Life::Gone);
        assert_eq!(ask("presence-3"), Life::Unknown);
        finished(host.forget("presence-1"));
        assert_eq!(ask("presence-1"), Life::Unknown);
        assert_eq!(host.known(), ["presence-2"]);
    }

    #[test]
    fn a_host_is_blind_and_fails_as_it_is_told() {
        let host = FakePresence::new();
        let held = finished(host.enter()).unwrap();
        host.blind(true);
        assert_eq!(finished(host.ask("presence-1")), Life::Unknown);
        host.blind(false);
        assert_eq!(finished(host.ask("presence-1")), Life::Lives);
        drop(held);

        let error = PresenceError::new("read-only");
        host.fail_next(error.clone());
        assert_eq!(finished(host.enter()).unwrap_err(), error);
        assert_eq!(finished(host.enter()).unwrap().name(), Some("presence-2"));
    }
}
