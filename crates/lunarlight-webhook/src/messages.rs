//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// What is a header or a field of the delivery, by the name the vendor gives it.
///
/// `webhook.refused.missing`
pub(crate) fn refused_missing(what: &str) -> Message<'_> {
    let english = format!("the delivery carries no {what}");
    Message::new("webhook.refused.missing", english)
        .public("what", what)
}

/// What is a header or a field of the delivery, by the name the vendor gives it.
///
/// `webhook.refused.repeated`
pub(crate) fn refused_repeated(what: &str) -> Message<'_> {
    let english = format!("the delivery carries {what} more than once");
    Message::new("webhook.refused.repeated", english)
        .public("what", what)
}

/// What is a header or a field of the delivery, by the name the vendor gives it.
///
/// `webhook.refused.malformed`
pub(crate) fn refused_malformed(what: &str) -> Message<'_> {
    let english = format!("the delivery's {what} is not in its form");
    Message::new("webhook.refused.malformed", english)
        .public("what", what)
}

/// A key checks the signature a delivery carries.
///
/// `webhook.refused.wrong_signature`
pub(crate) const fn refused_wrong_signature() -> Message<'static> {
    Message::plain("webhook.refused.wrong_signature", "no key verifies the delivery")
}

/// The timing is one of the messages under `timing`, the end of this sentence.
///
/// `webhook.refused.outside_tolerance`
pub(crate) fn refused_outside_tolerance(timing: &dyn Says) -> Message<'_> {
    let english = format!("the delivery's time is not accepted: it {timing}");
    Message::new("webhook.refused.outside_tolerance", english)
        .public("timing", timing.said())
}

/// The same delivery came a second time.
///
/// `webhook.refused.replayed`
pub(crate) const fn refused_replayed() -> Message<'static> {
    Message::plain("webhook.refused.replayed", "the delivery was accepted before")
}

/// A delivery that carries no id of its own cannot be told from another.
///
/// `webhook.refused.unidentified`
pub(crate) const fn refused_unidentified() -> Message<'static> {
    Message::plain("webhook.refused.unidentified", "nothing signed in the delivery says which delivery it is")
}

/// The reason is what the store of accepted deliveries said, such as a database.
///
/// `webhook.refused.unkept`
pub(crate) fn refused_unkept(reason: &dyn Says) -> Message<'_> {
    let english = format!("whether the delivery was accepted before could not be kept: {reason}");
    Message::new("webhook.refused.unkept", english)
        .public("reason", reason.said())
}

/// The program was given none.
///
/// `webhook.refused.no_key`
pub(crate) const fn refused_no_key() -> Message<'static> {
    Message::plain("webhook.refused.no_key", "there is no key to verify the delivery with")
}

/// Each vendor writes its keys in a form of its own.
///
/// `webhook.refused.unusable_key`
pub(crate) const fn refused_unusable_key() -> Message<'static> {
    Message::plain("webhook.refused.unusable_key", "a key is not written the way this vendor writes its keys")
}

/// The delivery says which key signed it.
///
/// `webhook.refused.unknown_key`
pub(crate) const fn refused_unknown_key() -> Message<'static> {
    Message::plain("webhook.refused.unknown_key", "the delivery names a key that is not known here")
}

/// The address is the URL the delivery was sent to, which some vendors sign.
///
/// `webhook.refused.unaddressed`
pub(crate) const fn refused_unaddressed() -> Message<'static> {
    Message::plain("webhook.refused.unaddressed", "the vendor signs the address it sends to, which was not given")
}

/// The token is a signed text, a JSON Web Token, that says who sent the delivery.
///
/// `webhook.refused.algorithm`
pub(crate) const fn refused_algorithm() -> Message<'static> {
    Message::plain("webhook.refused.algorithm", "the token is signed with an algorithm that is not accepted")
}

/// The header is the first part of the token, whose members say how it is signed.
///
/// `webhook.refused.critical`
pub(crate) const fn refused_critical() -> Message<'static> {
    Message::plain("webhook.refused.critical", "the token marks a member of its header as critical, an extension that is not understood")
}

/// RSA is the name of a kind of key and stays as it is; the rules are the program's own.
///
/// `webhook.refused.unfit_key`
pub(crate) const fn refused_unfit_key() -> Message<'static> {
    Message::plain("webhook.refused.unfit_key", "the key the token names is not one for its algorithm, or is shorter than the RSA keys the rules take")
}

/// The token says who made it.
///
/// `webhook.refused.wrong_issuer`
pub(crate) const fn refused_wrong_issuer() -> Message<'static> {
    Message::plain("webhook.refused.wrong_issuer", "the token was issued by someone else")
}

/// The token says who it was made for.
///
/// `webhook.refused.wrong_audience`
pub(crate) const fn refused_wrong_audience() -> Message<'static> {
    Message::plain("webhook.refused.wrong_audience", "the token was issued for someone else")
}

/// The account is one of the vendor's, which the token was asked for.
///
/// `webhook.refused.wrong_account`
pub(crate) const fn refused_wrong_account() -> Message<'static> {
    Message::plain("webhook.refused.wrong_account", "the token was issued to another account")
}

/// The token belongs to one attempt to sign in.
///
/// `webhook.refused.wrong_nonce`
pub(crate) const fn refused_wrong_nonce() -> Message<'static> {
    Message::plain("webhook.refused.wrong_nonce", "the token was issued for another sign-in")
}

/// The program asks for a recent sign-in.
///
/// `webhook.refused.stale_sign_in`
pub(crate) const fn refused_stale_sign_in() -> Message<'static> {
    Message::plain("webhook.refused.stale_sign_in", "the token says the user signed in longer ago than is accepted")
}

/// A claim is a thing the token says, by its name in the token, such as sub.
///
/// `webhook.refused.wrong_claim`
pub(crate) fn refused_wrong_claim(what: &str) -> Message<'_> {
    let english = format!("the token carries no accepted value of the claim {what}");
    Message::new("webhook.refused.wrong_claim", english)
        .public("what", what)
}

/// Its time is too long ago.
///
/// `webhook.timing.expired`
pub(crate) const fn timing_expired() -> Message<'static> {
    Message::plain("webhook.timing.expired", "was signed too long ago, or has expired")
}

/// It holds from a later time.
///
/// `webhook.timing.not_yet`
pub(crate) const fn timing_not_yet() -> Message<'static> {
    Message::plain("webhook.timing.not_yet", "is not valid yet")
}

/// Its time is later than that of the machine that read it.
///
/// `webhook.timing.issued_ahead`
pub(crate) const fn timing_issued_ahead() -> Message<'static> {
    Message::plain("webhook.timing.issued_ahead", "was signed or issued ahead of this clock")
}

/// Its two times are in the wrong order.
///
/// `webhook.timing.backward`
pub(crate) const fn timing_backward() -> Message<'static> {
    Message::plain("webhook.timing.backward", "expires before it was issued")
}

/// The time from its issue to its end is too long.
///
/// `webhook.timing.too_long`
pub(crate) const fn timing_too_long() -> Message<'static> {
    Message::plain("webhook.timing.too_long", "is valid for longer than is accepted")
}

/// The time it ends is missing.
///
/// `webhook.timing.no_expiry`
pub(crate) const fn timing_no_expiry() -> Message<'static> {
    Message::plain("webhook.timing.no_expiry", "says no time it expires")
}

/// The time it was made is missing.
///
/// `webhook.timing.no_issue`
pub(crate) const fn timing_no_issue() -> Message<'static> {
    Message::plain("webhook.timing.no_issue", "says no time it was issued")
}

/// Times are written as a count of seconds since the start of 1970.
///
/// `webhook.timing.not_whole`
pub(crate) const fn timing_not_whole() -> Message<'static> {
    Message::plain("webhook.timing.not_whole", "says a time that is not a whole number of seconds from 1970")
}

/// The words are those of the store of accepted deliveries, such as a database.
///
/// `webhook.seen.failed`
pub(crate) fn seen_failed(reason: &str) -> Message<'_> {
    let english = String::from(reason);
    Message::new("webhook.seen.failed", english)
        .private("reason", reason)
}

/// Under this scheme a delivery carries a token and no signature.
///
/// `webhook.unsigned.presented`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_presented() -> Message<'static> {
    Message::plain("webhook.unsigned.presented", "the scheme signs nothing")
}

/// A key is a shared secret or a private key.
///
/// `webhook.unsigned.wrong_key`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_wrong_key() -> Message<'static> {
    Message::plain("webhook.unsigned.wrong_key", "the key is not of the kind the scheme signs with")
}

/// It is not written as the scheme writes keys.
///
/// `webhook.unsigned.unusable_key`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_unusable_key() -> Message<'static> {
    Message::plain("webhook.unsigned.unusable_key", "the key cannot be used")
}

/// The address is the URL the delivery is sent to.
///
/// `webhook.unsigned.unaddressed`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_unaddressed() -> Message<'static> {
    Message::plain("webhook.unsigned.unaddressed", "the scheme signs the address, and none was given")
}

/// The id is that of the delivery.
///
/// `webhook.unsigned.no_id`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_no_id() -> Message<'static> {
    Message::plain("webhook.unsigned.no_id", "the scheme signs an id, and none that can be signed was given")
}

/// A key may have an id it is known by.
///
/// `webhook.unsigned.no_key_id`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_no_key_id() -> Message<'static> {
    Message::plain("webhook.unsigned.no_key_id", "the scheme signs the id of the key, and the key has none")
}

/// Times are counted from the start of 1970.
///
/// `webhook.unsigned.time`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_time() -> Message<'static> {
    Message::plain("webhook.unsigned.time", "the time is before 1970")
}

/// A signature is bytes, which are no text.
///
/// `webhook.unsigned.encoding`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_encoding() -> Message<'static> {
    Message::plain("webhook.unsigned.encoding", "the scheme writes its signature as text")
}

/// The label is what stands before a signature in its header.
///
/// `webhook.unsigned.label`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_label() -> Message<'static> {
    Message::plain("webhook.unsigned.label", "the scheme names its signatures by a label no delivery can carry")
}

/// A header is a line of an HTTP request.
///
/// `webhook.unsigned.unwritable`
#[cfg(feature = "sign")]
pub(crate) const fn unsigned_unwritable() -> Message<'static> {
    Message::plain("webhook.unsigned.unwritable", "a header it would write cannot be written as one header")
}

/// What was wrong with the delivery, and then what to correct, each a message of its own.
///
/// `webhook.detail.refused`
#[cfg(feature = "problem")]
pub(crate) fn detail_refused<'m>(refused: &'m dyn Says, correct: &'m dyn Says) -> Message<'m> {
    let english = format!("{refused}: {correct}");
    Message::new("webhook.detail.refused", english)
        .private("refused", refused.said())
        .public("correct", correct.said())
}

/// What happened, for every reason a delivery is refused.
///
/// `webhook.explained.refused.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.what", "A webhook delivery was refused.")
}

/// What the delivery asked for was not done.
///
/// `webhook.explained.refused.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.means", "It was not acted on.")
}

/// Whoever sent the delivery reads this, and may have forged it, so it says nothing of what was wrong.
///
/// `webhook.explained.refused.todo.sender`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_sender() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.sender", "If the vendor sent it, have whoever runs the endpoint read its log.")
}

/// The settings are the vendor's own pages, where it shows the key.
///
/// `webhook.explained.refused.todo.key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_key() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.key", "Copy the key from the vendor's settings again, as it is written there.")
}

/// The Bot Framework is a product of Microsoft and stays as it is; a channel is a chat service it speaks to.
///
/// `webhook.explained.refused.todo.unknown_key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_unknown_key() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.unknown_key", "Fetch the issuer's keys again, not more than once in a while, and keep those endorsed for the channel where its keys name channels, as the Bot Framework's do; or copy the key from the vendor's settings again, as it is written there.")
}

/// The address is the URL the vendor sends its deliveries to.
///
/// `webhook.explained.refused.todo.unaddressed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_unaddressed() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.unaddressed", "Verify it with the address the vendor was given.")
}

/// The machine is the one the program runs on.
///
/// `webhook.explained.refused.todo.clock`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_clock() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.clock", "Check that the clock of this machine is right.")
}

/// The issuer is whoever made the token.
///
/// `webhook.explained.refused.todo.timing`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_timing() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.timing", "If the issuer did issue it, have it write each time as whole seconds from 1970, an expiry after the time it issues, and no longer a lifetime than is accepted.")
}

/// An extension is a member of the token's header that has to be understood.
///
/// `webhook.explained.refused.todo.critical`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_critical() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.critical", "If the issuer did issue it, have it sign without critical extensions: none is understood here.")
}

/// RSA is the name of a kind of key and stays as it is.
///
/// `webhook.explained.refused.todo.unfit_key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_unfit_key() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.unfit_key", "Check that the issuer's keys say what each is for, and that its RSA keys are as long as the rules take.")
}

/// The store is a database or another place the program keeps them.
///
/// `webhook.explained.refused.todo.store`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_store() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.store", "Check the store the accepted deliveries are kept in.")
}

/// The user is whoever the token is about.
///
/// `webhook.explained.refused.todo.sign_in`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_sign_in() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.sign_in", "Have the user sign in again.")
}

/// A claim is a thing the token says, and a pattern what the program accepts of it.
///
/// `webhook.explained.refused.todo.claim`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_claim() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.claim", "If the issuer did issue it, check the patterns its claims are held to.")
}

/// The delivery came a second time, which vendors do on purpose.
///
/// `webhook.explained.refused.todo.again`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_again() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.again", "Nothing, unless the vendor says it sent this delivery once.")
}

/// The body is what the delivery holds; parsing it first can change it.
///
/// `webhook.explained.refused.todo.vendor`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo_vendor() -> Sentence<'static> {
    Sentence::plain("webhook.explained.refused.todo.vendor", "If the vendor did send it, check that its key is the active one and that the body is verified before anything parses it.")
}

/// The store is a database or another place the program keeps them.
///
/// `webhook.explained.seen.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_seen_what() -> Sentence<'static> {
    Sentence::plain("webhook.explained.seen.what", "The store of accepted deliveries did not answer.")
}

/// What the delivery asked for was not done.
///
/// `webhook.explained.seen.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_seen_means() -> Sentence<'static> {
    Sentence::plain("webhook.explained.seen.means", "Whether the delivery was seen before is not known, so it was not acted on.")
}

/// The store is a database or another place the program keeps them.
///
/// `webhook.explained.seen.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_seen_todo() -> Sentence<'static> {
    Sentence::plain("webhook.explained.seen.todo", "Check the store the accepted deliveries are kept in.")
}

/// The delivery is one the program was to send.
///
/// `webhook.explained.unsigned.what`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_what() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.what", "A webhook delivery could not be signed.")
}

/// Whoever receives a delivery refuses one that is not signed.
///
/// `webhook.explained.unsigned.means`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_means() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.means", "Nothing was sent, as a delivery without its signature would be refused.")
}

/// The scheme is how the vendor signs, which this one does not.
///
/// `webhook.explained.unsigned.todo.presented`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_presented() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.presented", "Send the vendor's token as it is: the scheme makes no signature.")
}

/// The scheme is how the vendor signs.
///
/// `webhook.explained.unsigned.todo.key`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_key() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.key", "Give the key the scheme signs with, as its vendor writes it.")
}

/// The address is a URL.
///
/// `webhook.explained.unsigned.todo.unaddressed`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_unaddressed() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.unaddressed", "Give the address the delivery is sent to.")
}

/// The full stop is the character.
///
/// `webhook.explained.unsigned.todo.no_id`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_no_id() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.no_id", "Give the delivery an id that is not empty and holds no full stop.")
}

/// A key may have an id it is known by.
///
/// `webhook.explained.unsigned.todo.no_key_id`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_no_key_id() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.no_key_id", "Give the key the id it is known by.")
}

/// The machine is the one the program runs on.
///
/// `webhook.explained.unsigned.todo.time`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_time() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.time", "Check that the clock of this machine is right.")
}

/// The scheme is how the vendor signs.
///
/// `webhook.explained.unsigned.todo.scheme`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_scheme() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.scheme", "Sign under a scheme whose signature a delivery can carry.")
}

/// ASCII is the name of a set of characters and stays as it is.
///
/// `webhook.explained.unsigned.todo.unwritable`
#[cfg(all(feature = "problem", feature = "sign"))]
pub(crate) const fn explained_unsigned_todo_unwritable() -> Sentence<'static> {
    Sentence::plain("webhook.explained.unsigned.todo.unwritable", "Give an id, a key's id and a scheme in ASCII, with no line break or other control character, and no space or tab at either end.")
}
