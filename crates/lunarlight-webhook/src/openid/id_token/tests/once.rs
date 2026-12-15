//! A token accepted once, through a store of the test's own, and released.

use std::future::{Future, ready};
use std::sync::Mutex;

use super::*;
use crate::seen::SeenError;

/// A store that remembers every id it is told, for as long as the test.
#[derive(Default)]
struct Remembered(Mutex<Vec<String>>);

impl Seen for Remembered {
    fn insert(
        &self,
        id: &str,
        _until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        let mut held = self.0.lock().unwrap();
        let new = !held.iter().any(|known| known == id);
        held.push(id.to_owned());
        ready(Ok(new))
    }

    fn release(&self, id: &str) -> impl Future<Output = Result<(), SeenError>> + Send {
        self.0.lock().unwrap().retain(|known| known != id);
        ready(Ok(()))
    }
}

#[test]
fn a_token_taken_once_is_refused_the_second_time() {
    let seen = Remembered::default();
    let now = Timestamp::from_second(NOW).unwrap();
    let token = signed(&claims());
    let accepted = checked(&rules(), &token).unwrap();
    let once = answered(accepted.clone().once(&seen, now))
        .unwrap()
        .unwrap();
    assert_eq!(once.subject(), accepted.subject());
    assert!(once.subject().is_some());
    assert_eq!(once.verified(), accepted.verified());
    let again = checked(&rules(), &token).unwrap();
    assert_eq!(
        answered(again.clone().once(&seen, now)).unwrap().err(),
        Some(Refused::Replayed)
    );
    // Released, as a token whose handling failed is, it is taken again.
    answered(once.verified().release(&seen)).unwrap().unwrap();
    assert!(answered(again.once(&seen, now)).unwrap().is_ok());
}
