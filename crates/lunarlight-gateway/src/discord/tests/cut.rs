//! What a session is where the work it draws in is ended.

use super::*;
use crate::cut::{Cut, ended};

#[test]
fn a_connection_whose_end_was_cut_short_keeps_its_session_until_it_is_told_again() {
    let mut session = Session::new(
        Secret::new(TOKEN),
        Identify::new(513),
        Settings::new(),
        Cut::default(),
    );
    session.start(at(0));
    let hello = r#"{"op": 10, "d": {"heartbeat_interval": 41250}}"#;
    session.received(at(1), hello).unwrap();
    let ready = r#"{"op": 0, "s": 1, "t": "READY", "d": {"session_id": "session", "resume_gateway_url": "wss://resume.discord.gg/"}}"#;
    session.received(at(2), ready).unwrap();
    session.random.next();
    // A code after which no session is taken up again.
    assert!(ended(|| session.closed(at(3), Some(4009))));
    assert!(session.session_id().is_some());
    assert_eq!(
        session.closed(at(3), Some(4009)),
        [lost(Lost::Closed(Some(4009)), 1_000)]
    );
    assert!(session.session_id().is_none());
}
