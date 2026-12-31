use super::*;

#[test]
fn a_sentence_says_what_its_message_does() {
    let because = Sentence::plain("acme.because", "it is closed");
    let what = Sentence::new("acme.what", format!("Not sent, a: {because}."))
        .public("name", "a")
        .public("because", &because);
    assert_eq!(what.to_string(), "Not sent, a: it is closed.");
    assert_eq!(what.english(), "Not sent, a: it is closed.");
    let said = Said::new("acme.what")
        .public("name", "a")
        .public("because", Said::new("acme.because"));
    assert_eq!(what.said(), said);
    assert_eq!(format!("{what:?}"), format!("{said:?}"));
    assert_eq!(
        (because.fixed(), what.fixed()),
        (Some("it is closed"), None)
    );
    assert_eq!(what.clone().into_owned(), what);
    assert_eq!(Message::from(what.clone()).said(), said);
    assert_eq!(Said::from(what.clone()), said);
}

#[test]
fn a_message_with_a_private_argument_is_no_sentence() {
    let open = Message::plain("acme.a", "a").public("name", "a");
    assert_eq!(
        Sentence::of(open.clone()).map(Message::from),
        Some(open.clone())
    );
    let private = Message::plain("acme.b", "b").private("path", "/run");
    assert_eq!(Sentence::of(private.clone()), None);
    // However deep it is, and where another beside it is public.
    let around = open.public("because", private.said());
    assert_eq!(Sentence::of(around), None);
    let withheld = Message::plain("acme.c", "c").public("path", Argument::Withheld);
    assert_eq!(Sentence::of(withheld), None);
}

#[test]
fn a_phrase_is_said_in_a_sentence() {
    let phrase = Phrase::of("wait for an operator");
    let what = Sentence::new("acme.will", format!("The bot will {phrase}."))
        .public("what", phrase.clone());
    assert_eq!(what.to_string(), "The bot will wait for an operator.");
    assert_eq!(what.said(), Said::new("acme.will").public("what", phrase));
}
