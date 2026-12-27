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

#[test]
fn what_another_says_is_a_message_of_its_own_id_and_english() {
    let told = Message::new("acme.told", "it is a".to_owned()).private("name", "a");
    let message = Message::of(&told);
    assert_eq!(message.to_string(), "it is a");
    assert_eq!(message.said(), told.said());
    assert_eq!(Message::of(&Closed(true)).said().id(), "acme.closed.early");
}

struct Shut;

crate::says!(Shut => Message::plain("acme.shut", "the shop is shut"));

#[test]
fn a_type_that_says_one_thing_names_its_message_beside_it() {
    assert_eq!(Shut.to_string(), "the shop is shut");
    assert_eq!(Shut.said(), Said::new("acme.shut"));
}

#[test]
fn a_message_outlives_the_text_it_was_made_of() {
    let owned = {
        let name = "a".to_owned();
        let message = Message::new("acme.a", format!("it is {name}"));
        message.public("name", name.as_str()).into_owned()
    };
    assert_eq!(owned.to_string(), "it is a");
    assert_eq!(owned.said(), Said::new("acme.a").public("name", "a"));
}

#[test]
fn a_message_with_no_argument_is_fixed() {
    assert_eq!(Message::plain("acme.a", "closed").fixed(), Some("closed"));
    assert_eq!(Message::new("acme.a", "closed".to_owned()).fixed(), None);
}
