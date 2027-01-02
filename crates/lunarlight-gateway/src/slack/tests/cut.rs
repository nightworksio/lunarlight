//! What a session is where the work it draws in is ended.

use super::*;
use crate::cut::{Cut, ended};

/// A session connected as [`FIRST`], whose next draw is cut.
fn cut() -> Session<Cut> {
    let mut session = Session::new(Secret::new(TOKEN), Settings::new(), Cut::default()).unwrap();
    session.start();
    session.answered(at(0), &Ok(opened()));
    session.random.next();
    session
}

#[test]
fn a_connection_whose_end_was_cut_short_is_lost_as_it_is_told_again() {
    let mut session = cut();
    assert!(ended(|| session.closed(at(1), FIRST, None)));
    assert_eq!(
        session.closed(at(1), FIRST, None),
        [lost(Some(FIRST), Lost::Closed(None), 1_000)]
    );
    assert_eq!(session.deadline(), Some(at(1_001)));
}

#[test]
fn the_next_connection_whose_end_was_cut_short_is_lost_as_it_is_told_again() {
    let mut session = cut();
    session
        .received(at(1), FIRST, r#"{"type": "hello"}"#)
        .unwrap();
    let renewed = session.deadline().unwrap();
    session.tick(renewed);
    session.answered(renewed, &Ok(opened()));
    assert!(ended(|| session.closed(renewed, SECOND, None)));
    assert_eq!(
        session.closed(renewed, SECOND, None),
        [lost(Some(SECOND), Lost::Closed(None), 1_000)]
    );
}
