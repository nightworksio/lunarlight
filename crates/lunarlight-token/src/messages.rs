//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The token is a text of three parts, and this one is not.
///
/// `token.refused.malformed`
pub(crate) const fn refused_malformed() -> Message<'static> {
    Message::plain("token.refused.malformed", "the token is not written as a token is")
}

/// A token names the key it was signed with, and the program holds no key of that name.
///
/// `token.refused.unknown_key`
pub(crate) const fn refused_unknown_key() -> Message<'static> {
    Message::plain("token.refused.unknown_key", "the token names a key that is not held")
}

/// An algorithm is how a key signs. The token names another than its key has.
///
/// `token.refused.wrong_algorithm`
pub(crate) const fn refused_wrong_algorithm() -> Message<'static> {
    Message::plain("token.refused.wrong_algorithm", "the token asks to be checked otherwise than its key is")
}

/// A key checks the signature a token carries.
///
/// `token.refused.bad_signature`
pub(crate) const fn refused_bad_signature() -> Message<'static> {
    Message::plain("token.refused.bad_signature", "the token's signature does not hold")
}

/// A purpose is what a token is for, such as an invite.
///
/// `token.refused.wrong_purpose`
pub(crate) const fn refused_wrong_purpose() -> Message<'static> {
    Message::plain("token.refused.wrong_purpose", "the token was made for another purpose")
}

/// The issuer is the application that made the token.
///
/// `token.refused.wrong_issuer`
pub(crate) const fn refused_wrong_issuer() -> Message<'static> {
    Message::plain("token.refused.wrong_issuer", "the token was made by another issuer")
}

/// The audience is the application the token is meant for.
///
/// `token.refused.wrong_audience`
pub(crate) const fn refused_wrong_audience() -> Message<'static> {
    Message::plain("token.refused.wrong_audience", "the token is for another audience")
}

/// A token can name the time from which it is good.
///
/// `token.refused.not_yet_valid`
pub(crate) const fn refused_not_yet_valid() -> Message<'static> {
    Message::plain("token.refused.not_yet_valid", "the token is not valid yet")
}

/// A token names the time until which it is good.
///
/// `token.refused.expired`
pub(crate) const fn refused_expired() -> Message<'static> {
    Message::plain("token.refused.expired", "the token has expired")
}

/// A token is good for one use.
///
/// `token.refused.already_used`
pub(crate) const fn refused_already_used() -> Message<'static> {
    Message::plain("token.refused.already_used", "the token was used before")
}

/// A key id is the name of a key. What is in backquotes is written so and stays as it is.
///
/// `token.unmade.bad_key_id`
pub(crate) fn unmade_bad_key_id(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a key id is not 1 to {most} ASCII letters, digits, `-` and `_`, or names two keys");
    Message::new("token.unmade.bad_key_id", english)
        .public("most", most)
}

/// A shared key is a secret two programs both know.
///
/// `token.unmade.weak_key`
pub(crate) fn unmade_weak_key(fewest: impl Into<Whole>) -> Message<'static> {
    let fewest: Whole = fewest.into();
    let english = format!("a shared key is shorter than the {fewest} bytes a token is signed with");
    Message::new("token.unmade.weak_key", english)
        .public("fewest", fewest)
}

/// Ed25519 is the name of a way to sign.
///
/// `token.unmade.wrong_key`
pub(crate) const fn unmade_wrong_key() -> Message<'static> {
    Message::plain("token.unmade.wrong_key", "the key is not an Ed25519 key")
}

/// A purpose is the name of what a token is for; JWT is the name of the form it is written in. What is in backquotes is written so and stays as it is.
///
/// `token.unmade.bad_purpose`
pub(crate) fn unmade_bad_purpose(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the purpose is not 1 to {most} ASCII letters, digits, `-` and `_`, or is a standard type of JWT");
    Message::new("token.unmade.bad_purpose", english)
        .public("most", most)
}

/// How long a token was asked to be good for is outside these bounds.
///
/// `token.unmade.bad_lasts`
pub(crate) fn unmade_bad_lasts(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a token lasts from a second to {most} seconds");
    Message::new("token.unmade.bad_lasts", english)
        .public("most", most)
}

/// The subject is whom or what a token is about.
///
/// `token.unmade.bad_subject`
pub(crate) fn unmade_bad_subject(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the subject is empty, or longer than {most} bytes");
    Message::new("token.unmade.bad_subject", english)
        .public("most", most)
}

/// The issuer is the application that makes the token.
///
/// `token.unmade.bad_issuer`
pub(crate) fn unmade_bad_issuer(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the issuer is empty, or longer than {most} bytes");
    Message::new("token.unmade.bad_issuer", english)
        .public("most", most)
}

/// The audience is the application the token is meant for.
///
/// `token.unmade.bad_audience`
pub(crate) fn unmade_bad_audience(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the audience is empty, or longer than {most} bytes");
    Message::new("token.unmade.bad_audience", english)
        .public("most", most)
}

/// The clock is that of the machine the application runs on.
///
/// `token.unmade.bad_time`
pub(crate) const fn unmade_bad_time() -> Message<'static> {
    Message::plain("token.unmade.bad_time", "the clock reads a time no token is written at")
}

/// A store keeps the hash of a token in its place. What is in backquotes is written so and stays as it is.
///
/// `token.unmade.bad_hash`
pub(crate) const fn unmade_bad_hash() -> Message<'static> {
    Message::plain("token.unmade.bad_hash", "a kept hash is not `sha256:` and 64 lowercase hex digits")
}

/// A code is the digits a person types; TOTP is the name of the codes an authenticator app shows.
///
/// `token.unmade.bad_digits`
pub(crate) fn unmade_bad_digits(fewest: impl Into<Whole>, most: impl Into<Whole>, totp_fewest: impl Into<Whole>, totp_most: impl Into<Whole>) -> Message<'static> {
    let fewest: Whole = fewest.into();
    let most: Whole = most.into();
    let totp_fewest: Whole = totp_fewest.into();
    let totp_most: Whole = totp_most.into();
    let english = format!("a code has {fewest} to {most} digits, and a TOTP code {totp_fewest} to {totp_most}");
    Message::new("token.unmade.bad_digits", english)
        .public("fewest", fewest)
        .public("most", most)
        .public("totp_fewest", totp_fewest)
        .public("totp_most", totp_most)
}

/// The code is the digits a person types.
///
/// `token.unmade.bad_code`
pub(crate) const fn unmade_bad_code() -> Message<'static> {
    Message::plain("token.unmade.bad_code", "the code is not as many ASCII digits as the codes have")
}

/// A store keeps a hash of a code in its place. What is in backquotes is written so and stays as it is.
///
/// `token.unmade.bad_kept`
pub(crate) const fn unmade_bad_kept() -> Message<'static> {
    Message::plain("token.unmade.bad_kept", "a kept code is not `hmac-sha256:` and 64 lowercase hex digits")
}

/// The secret is what an authenticator app makes its codes from; base32 is the way it is written.
///
/// `token.unmade.bad_secret`
pub(crate) fn unmade_bad_secret(fewest: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let fewest: Whole = fewest.into();
    let most: Whole = most.into();
    let english = format!("a TOTP secret is not base32 of {fewest} to {most} bytes");
    Message::new("token.unmade.bad_secret", english)
        .public("fewest", fewest)
        .public("most", most)
}

/// A step is the number of the half minute a code is shown in.
///
/// `token.unmade.bad_step`
pub(crate) fn unmade_bad_step(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a TOTP step is not a whole number from 0 to {most}");
    Message::new("token.unmade.bad_step", english)
        .public("most", most)
}

/// An authenticator app lists a code under the name of an application, its issuer, and of an account. What is in backquotes is written so and stays as it is.
///
/// `token.unmade.bad_label`
pub(crate) fn unmade_bad_label(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("an authenticator app's issuer or account is empty, longer than {most} bytes, or holds a `:`");
    Message::new("token.unmade.bad_label", english)
        .public("most", most)
}

/// It is said where a token is made as well as where one is read.
///
/// `token.unmade.crypto`
pub(crate) const fn unmade_crypto() -> Message<'static> {
    Message::plain("token.unmade.crypto", "the key could not sign or check the token")
}

/// A token is made of random bytes, so that nobody can guess it.
///
/// `token.unmade.unrandom`
pub(crate) const fn unmade_unrandom() -> Message<'static> {
    Message::plain("token.unmade.unrandom", "no random bytes could be drawn")
}

/// The reason is a message of its own, which says why nothing was signed or checked.
///
/// `token.because.crypto`
pub(crate) fn because_crypto(reason: &dyn Says) -> Message<'_> {
    let english = format!("the key could not sign or check the token: {reason}");
    Message::new("token.because.crypto", english)
        .private("reason", reason.said())
}

/// The reason is a message of its own, which says why the source of the random bytes gave none.
///
/// `token.because.unrandom`
pub(crate) fn because_unrandom(reason: &dyn Says) -> Message<'_> {
    let english = format!("no random bytes could be drawn: {reason}");
    Message::new("token.because.unrandom", english)
        .private("reason", reason.said())
}

/// It is all whoever presented the token is told, whatever was wrong with it.
///
/// `token.explained.refused.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("token.explained.refused.what", "The token is not accepted.")
}

/// It is the token that is presented, by whoever followed a link or typed it.
///
/// `token.explained.refused.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("token.explained.refused.means", "Whoever presented it is not let in, and nothing it opens was done.")
}

/// It is said to the person who followed a link or typed the token.
///
/// `token.explained.refused.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.refused.todo", "Ask for a new link or token, and use it once, as it was sent and before it expires.")
}

/// It follows what was wrong with what the application itself gave.
///
/// `token.explained.unmade`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade() -> Sentence<'static> {
    Sentence::plain("token.explained.unmade", "No token was made or read.")
}

/// A key signs a token, or checks the signature of one.
///
/// `token.explained.key.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_what() -> Sentence<'static> {
    Sentence::plain("token.explained.key.what", "A key is not one tokens are signed or read with.")
}

/// A shared key is a secret two programs both know; Ed25519 is the name of a way to sign. What is in backquotes is written so and stays as it is.
///
/// `token.explained.key.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.key.todo", "Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes or more, or an Ed25519 key.")
}

/// A token carries its purpose, how long it is good, and whom it is about, by and for.
///
/// `token.explained.carried.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_carried_what() -> Sentence<'static> {
    Sentence::plain("token.explained.carried.what", "What a token was asked to carry is outside what a token carries.")
}

/// The subject is whom the token is about, the issuer who makes it and the audience whom it is for; JWT is the name of the form it is written in. What is in backquotes is written so and stays as it is.
///
/// `token.explained.carried.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_carried_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.carried.todo", "Name the purpose by 1 to 64 letters, digits, `-` and `_`, and not as a standard type of JWT such as `at`, let it last from a second to 400 days, and keep a subject, an issuer and an audience from 1 to 128 bytes.")
}

/// The clock is that of the machine the application runs on.
///
/// `token.explained.time.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_time_what() -> Sentence<'static> {
    Sentence::plain("token.explained.time.what", "The clock reads a time no token is written at.")
}

/// The host is the machine or the platform the application runs on.
///
/// `token.explained.time.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_time_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.time.todo", "Check the host's clock.")
}

/// A store keeps the hash of a token in its place.
///
/// `token.explained.hash.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_hash_what() -> Sentence<'static> {
    Sentence::plain("token.explained.hash.what", "A kept hash of a token is not written as one.")
}

/// SHA-256 is the name of a hash. What is in backquotes is written so and stays as it is.
///
/// `token.explained.hash.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_hash_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.hash.todo", "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256.")
}

/// A one-time code is the digits a person types.
///
/// `token.explained.code.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_code_what() -> Sentence<'static> {
    Sentence::plain("token.explained.code.what", "A one-time code is not written as one.")
}

/// TOTP is the name of the codes an authenticator app shows; a code is kept as a hash of it. What is in backquotes is written so and stays as it is.
///
/// `token.explained.code.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_code_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.code.todo", "Give codes 6 to 10 digits, and TOTP codes 6 to 8, and keep a code as `hmac-sha256:` and the 64 lowercase hex digits its keeping wrote.")
}

/// TOTP is the name of the codes an authenticator app shows; it makes them from the secret.
///
/// `token.explained.secret.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_secret_what() -> Sentence<'static> {
    Sentence::plain("token.explained.secret.what", "A TOTP secret is not written as one.")
}

/// The base32 is the way the secret is written.
///
/// `token.explained.secret.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_secret_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.secret.todo", "Give the secret as the base32 an authenticator app shows, of 16 to 64 bytes; draw a new one as 20 random bytes.")
}

/// TOTP is the name of the codes an authenticator app shows; a step is the number of the half minute a code is shown in.
///
/// `token.explained.step.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_step_what() -> Sentence<'static> {
    Sentence::plain("token.explained.step.what", "A TOTP step is not one a code is worked out at.")
}

/// The check is that of a code before this one; it answers the step the code was of.
///
/// `token.explained.step.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_step_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.step.todo", "Give a step as a whole number from 0 to 2^53 - 1: the step a check answered, kept as it was answered.")
}

/// An authenticator app shows the codes a person signs in with.
///
/// `token.explained.label.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_label_what() -> Sentence<'static> {
    Sentence::plain("token.explained.label.what", "An authenticator app cannot list a code under the name it was given.")
}

/// What is in backquotes is written so and stays as it is.
///
/// `token.explained.label.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_label_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.label.todo", "Name the application and the account by 1 to 128 bytes each, with no `:` in either.")
}

/// A key signs a token, or checks the signature of one.
///
/// `token.explained.crypto.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_crypto_what() -> Sentence<'static> {
    Sentence::plain("token.explained.crypto.what", "The key could not sign or check a token here.")
}

/// A signer and a verifier are the parts of the program that sign and check; the two names are of ways to do so.
///
/// `token.explained.crypto.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_crypto_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.crypto.todo", "Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take.")
}

/// A token is made of random bytes, so that nobody can guess it.
///
/// `token.explained.unrandom.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_what() -> Sentence<'static> {
    Sentence::plain("token.explained.unrandom.what", "No random bytes could be drawn.")
}

/// The host is the machine or the platform the application runs on.
///
/// `token.explained.unrandom.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_todo() -> Sentence<'static> {
    Sentence::plain("token.explained.unrandom.todo", "Check that the host has a source of random bytes; no token is made from a weaker one.")
}
