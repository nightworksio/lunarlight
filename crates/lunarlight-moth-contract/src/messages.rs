//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Sentence, Whole};

/// The body is what the request sends, and a place in it is a part that is not as it has to be. The type is what the application reads the body as.
///
/// `moth_contract.refused.type.at`
pub(crate) fn refused_type_at(places: impl Into<Whole>) -> Sentence<'static> {
    let places: Whole = places.into();
    let english = if places.get() == 1 {
        String::from("the body is off its type at 1 place")
    } else {
        format!("the body is off its type at {places} places")
    };
    Sentence::new("moth_contract.refused.type.at", english)
        .public("places", places)
}

/// The body is what the request sends, and a place in it is a part that is not as it has to be. The type is what the application reads the body as.
///
/// `moth_contract.refused.type.beyond`
pub(crate) fn refused_type_beyond(places: impl Into<Whole>) -> Sentence<'static> {
    let places: Whole = places.into();
    let english = if places.get() == 1 {
        String::from("the body is off its type at more than 1 place")
    } else {
        format!("the body is off its type at more than {places} places")
    };
    Sentence::new("moth_contract.refused.type.beyond", english)
        .public("places", places)
}

/// The body is what the request sends, and a place in it is a part that is not as it has to be. The type is what the application reads the body as.
///
/// `moth_contract.refused.rules.at`
pub(crate) fn refused_rules_at(places: impl Into<Whole>) -> Sentence<'static> {
    let places: Whole = places.into();
    let english = if places.get() == 1 {
        String::from("the body breaks the rules of its route at 1 place")
    } else {
        format!("the body breaks the rules of its route at {places} places")
    };
    Sentence::new("moth_contract.refused.rules.at", english)
        .public("places", places)
}

/// The body is what the request sends, and a place in it is a part that is not as it has to be. The type is what the application reads the body as.
///
/// `moth_contract.refused.rules.beyond`
pub(crate) fn refused_rules_beyond(places: impl Into<Whole>) -> Sentence<'static> {
    let places: Whole = places.into();
    let english = if places.get() == 1 {
        String::from("the body breaks the rules of its route at more than 1 place")
    } else {
        format!("the body breaks the rules of its route at more than {places} places")
    };
    Sentence::new("moth_contract.refused.rules.beyond", english)
        .public("places", places)
}

/// The limits are how large and how deep a body may be to be checked.
///
/// `moth_contract.refused.unchecked`
pub(crate) const fn refused_unchecked() -> Sentence<'static> {
    Sentence::plain("moth_contract.refused.unchecked", "the body cannot be held to its type within the limits")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.type.what`
pub(crate) const fn explained_type_what() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.type.what", "The request's body is not of the type the route reads.")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.type.means`
pub(crate) const fn explained_type_means() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.type.means", "Nothing was done: the body was refused before the route read it.")
}

/// `errors` is the name of a part of the answer, and stays as it is. A keyword is a word of a schema, such as minLength.
///
/// `moth_contract.explained.type.todo`
pub(crate) const fn explained_type_todo() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.type.todo", "Mend each place the answer names in `errors`, by the keyword it does not meet, and send the request again.")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.rules.what`
pub(crate) const fn explained_rules_what() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.rules.what", "The request's body breaks a rule of the route.")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.rules.means`
pub(crate) const fn explained_rules_means() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.rules.means", "Nothing was done with the body.")
}

/// `errors` is the name of a part of the answer, and stays as it is. A rule is one the application holds the body to.
///
/// `moth_contract.explained.rules.todo`
pub(crate) const fn explained_rules_todo() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.rules.todo", "Mend each place the answer names in `errors`, by the rule it breaks, and send the request again.")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.unchecked.what`
pub(crate) const fn explained_unchecked_what() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.unchecked.what", "The request's body could not be checked against the type the route reads.")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.unchecked.means`
pub(crate) const fn explained_unchecked_means() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.unchecked.means", "Nothing was done: the body is larger or deeper than a body of its type is checked within.")
}

/// The body is what the request sends; the route is the part of the application that reads it.
///
/// `moth_contract.explained.unchecked.todo`
pub(crate) const fn explained_unchecked_todo() -> Sentence<'static> {
    Sentence::plain("moth_contract.explained.unchecked.todo", "Send a smaller body.")
}
