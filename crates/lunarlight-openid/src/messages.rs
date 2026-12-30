//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::Sentence;
use lunarlight_said::{Message, Says};

/// What is the token, or a part of it, by its name in the protocol.
pub(crate) fn refused_malformed(what: &str) -> Message<'_> {
    let english = format!("the {what} is not in its form");
    Message::new("openid.refused.malformed", english).public("what", what)
}

/// A key checks the signature a token carries.
pub(crate) const fn refused_wrong_signature() -> Message<'static> {
    Message::plain(
        "openid.refused.wrong_signature",
        "no key verifies the token",
    )
}

/// The timing is one of the messages under `timing`, the end of this sentence.
pub(crate) fn refused_outside_tolerance(timing: &dyn Says) -> Message<'_> {
    let english = format!("the token's time is not accepted: it {timing}");
    Message::new("openid.refused.outside_tolerance", english).public("timing", timing.said())
}

/// The keys are the issuer's, published as a JSON Web Key Set.
pub(crate) const fn refused_unusable_key() -> Message<'static> {
    Message::plain(
        "openid.refused.unusable_key",
        "a key is not written the way the issuer's keys are written",
    )
}

/// The token says which key signed it.
pub(crate) const fn refused_unknown_key() -> Message<'static> {
    Message::plain(
        "openid.refused.unknown_key",
        "the token names a key that is not known here",
    )
}

/// The token is a signed text, a JSON Web Token, that says who presented it.
pub(crate) const fn refused_algorithm() -> Message<'static> {
    Message::plain(
        "openid.refused.algorithm",
        "the token is signed with an algorithm that is not accepted",
    )
}

/// The header is the first part of the token, whose members say how it is signed.
pub(crate) const fn refused_critical() -> Message<'static> {
    Message::plain(
        "openid.refused.critical",
        "the token marks a member of its header as critical, an extension that is not understood",
    )
}

/// RSA is the name of a kind of key and stays as it is; the rules are the program's own.
pub(crate) const fn refused_unfit_key() -> Message<'static> {
    Message::plain(
        "openid.refused.unfit_key",
        "the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take",
    )
}

/// The token says who made it.
pub(crate) const fn refused_wrong_issuer() -> Message<'static> {
    Message::plain(
        "openid.refused.wrong_issuer",
        "the token was issued by someone else",
    )
}

/// The token says who it was made for.
pub(crate) const fn refused_wrong_audience() -> Message<'static> {
    Message::plain(
        "openid.refused.wrong_audience",
        "the token was issued for someone else",
    )
}

/// The token belongs to one attempt to sign in.
pub(crate) const fn refused_wrong_nonce() -> Message<'static> {
    Message::plain(
        "openid.refused.wrong_nonce",
        "the token was issued for another sign-in",
    )
}

/// The program asks for a recent sign-in.
pub(crate) const fn refused_stale_sign_in() -> Message<'static> {
    Message::plain(
        "openid.refused.stale_sign_in",
        "the token says the user signed in longer ago than is accepted",
    )
}

/// A claim is a thing the token says, by its name in the token, such as sub.
pub(crate) fn refused_wrong_claim(what: &str) -> Message<'_> {
    let english = format!("the token carries no accepted value of the claim {what}");
    Message::new("openid.refused.wrong_claim", english).public("what", what)
}

/// Its time is too long ago.
pub(crate) const fn timing_expired() -> Message<'static> {
    Message::plain("openid.timing.expired", "has expired")
}

/// It holds from a later time.
pub(crate) const fn timing_not_yet() -> Message<'static> {
    Message::plain("openid.timing.not_yet", "is not valid yet")
}

/// Its time is later than that of the machine that read it.
pub(crate) const fn timing_issued_ahead() -> Message<'static> {
    Message::plain(
        "openid.timing.issued_ahead",
        "was issued ahead of this clock",
    )
}

/// Its two times are in the wrong order.
pub(crate) const fn timing_backward() -> Message<'static> {
    Message::plain("openid.timing.backward", "expires before it was issued")
}

/// The time from its issue to its end is too long.
pub(crate) const fn timing_too_long() -> Message<'static> {
    Message::plain(
        "openid.timing.too_long",
        "is valid for longer than is accepted",
    )
}

/// The time it ends is missing.
pub(crate) const fn timing_no_expiry() -> Message<'static> {
    Message::plain("openid.timing.no_expiry", "says no time it expires")
}

/// The time it was made is missing.
pub(crate) const fn timing_no_issue() -> Message<'static> {
    Message::plain("openid.timing.no_issue", "says no time it was issued")
}

/// Times are written as a count of seconds since the start of 1970.
pub(crate) const fn timing_not_whole() -> Message<'static> {
    Message::plain(
        "openid.timing.not_whole",
        "says a time that is not a whole number of seconds from 1970",
    )
}

/// What was wrong with the token, and then what to correct, each a message of its own.
#[cfg(feature = "problem")]
pub(crate) fn detail_refused<'m>(refused: &'m dyn Says, correct: &'m dyn Says) -> Message<'m> {
    let english = format!("{refused}: {correct}");
    Message::new("openid.detail.refused", english)
        .private("refused", refused.said())
        .public("correct", correct.said())
}

/// What happened, for every reason a token is refused.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.what",
        "A signed token was refused.",
    )
}

/// Whoever presented the token is not taken to be who it says.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.means",
        "Nobody was signed in by it.",
    )
}

/// Whoever presented the token reads this, and may have forged it, so it says nothing of what was wrong.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_presenter() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.presenter",
        "If the issuer did issue it, have whoever runs the program read its log.",
    )
}

/// The keys are the issuer's, published at the address its configuration names.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_key() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.key",
        "Fetch the issuer's keys again, not more than once in a while.",
    )
}

/// The machine is the one the program runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_clock() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.clock",
        "Check that the clock of this machine is right.",
    )
}

/// The issuer is whoever made the token.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_timing() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.timing",
        "If the issuer did issue it, have it write each time as whole seconds from 1970, an expiry after the time it issues, and no longer a lifetime than is accepted.",
    )
}

/// An extension is a member of the token's header that has to be understood.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_critical() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.critical",
        "If the issuer did issue it, have it sign without critical extensions: none is understood here.",
    )
}

/// RSA is the name of a kind of key and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_unfit_key() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.unfit_key",
        "Check that the issuer's keys say what each is for, and that its RSA keys are as long as the rules take.",
    )
}

/// The user is whoever the token is about.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_sign_in() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.sign_in",
        "Have the user sign in again.",
    )
}

/// A claim is a thing the token says, and a pattern what the program accepts of it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_claim() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.claim",
        "If the issuer did issue it, check the patterns its claims are held to.",
    )
}

/// The rules are what the program asks of a token: its issuer, its audience and its algorithms.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_rules() -> Sentence<'static> {
    Sentence::plain(
        "openid.explained.refused.todo.rules",
        "If the issuer did issue it, check the rules the token is held to against what the issuer says of its tokens.",
    )
}
