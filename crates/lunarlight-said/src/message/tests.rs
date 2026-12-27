use super::*;
use crate::Whole;

#[test]
fn a_message_says_its_english_and_what_was_said() {
    let long = Message::new("acme.long", "longer than 3".to_owned())
        .public("most", Whole::from(3_u8))
        .private("name", "Robert");
    assert_eq!(long.to_string(), "longer than 3");
    assert_eq!(long.english(), "longer than 3");
    let said = Said::new("acme.long")
        .public("most", Whole::from(3_u8))
        .private("name", "Robert");
    assert_eq!(long.said(), said);
    assert_eq!(Said::from(long), said);
}

/// Its English holds every argument, so a `Debug` that showed it would show
/// the private ones.
#[test]
fn a_debug_shows_no_english() {
    let long = Message::new("acme.long", "Robert is long".to_owned()).private("name", "Robert");
    assert_eq!(
        format!("{long:?}"),
        "Said { id: \"acme.long\", arguments: [name: [withheld]] }"
    );
}

struct Closed(bool);

impl Closed {
    fn message(&self) -> Message<'_> {
        if self.0 {
            Message::plain("acme.closed.early", "it opens at eight")
        } else {
            Message::plain("acme.closed.late", "it is closed")
        }
    }
}

crate::says!(Closed);

#[test]
fn a_type_says_what_its_message_says() {
    assert_eq!(Closed(true).to_string(), "it opens at eight");
    assert_eq!(Closed(false).to_string(), "it is closed");
    assert_eq!(Closed(true).said(), Said::new("acme.closed.early"));
    assert_eq!(Closed(false).said().id(), "acme.closed.late");
}
