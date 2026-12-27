//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.key.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.what", "The key cannot be read.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.key.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.means", "Nothing was signed, checked or sealed with it.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.explained.key.armour`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_armour() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.armour", "Give the key as one PEM block, such as a PRIVATE KEY or a PUBLIC KEY, with no text around it and no password on it.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.key.copy`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_copy() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.copy", "Copy the key again from where it was made, whole, in the form it was given in.")
}

/// A key is what a program signs, checks or seals with. RSA, EC, P-256, P-384 and Ed25519 are names.
///
/// `crypto.explained.key.unsupported`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_unsupported() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.unsupported", "Give an RSA key, an EC key on P-256 or P-384, an Ed25519 key, or a shared secret.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.key.invalid`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_invalid() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.invalid", "Make a new key with a tool that writes keys, and give that one.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.key.too_large`
#[cfg(feature = "problem")]
pub(crate) const fn explained_key_too_large() -> Sentence<'static> {
    Sentence::plain("crypto.explained.key.too_large", "Check that it is the key you meant, and give one key at a time.")
}

/// A key is what a program signs, checks or seals with. An algorithm is a way to sign.
///
/// `crypto.explained.failure.wrong_key_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_wrong_key_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.wrong_key_what", "The key is not one for this algorithm.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.failure.wrong_key_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_wrong_key_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.wrong_key_means", "Nothing was signed or checked with it.")
}

/// A key is what a program signs, checks or seals with. An algorithm is a way to sign.
///
/// `crypto.explained.failure.wrong_key_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_wrong_key_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.wrong_key_todo", "Give a key of the kind the algorithm takes, or choose the algorithm the key was made for.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.failure.refused_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_refused_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.refused_what", "The key is refused.")
}

/// A key is what a program signs, checks or seals with. Two sides agree a secret by their keys.
///
/// `crypto.explained.failure.refused_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_refused_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.refused_means", "Nothing was signed, checked, agreed or sealed with it.")
}

/// A key is what a program signs, checks or seals with. RSA, EC and P-256 are names.
///
/// `crypto.explained.failure.refused_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_refused_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.refused_todo", "Make a new key of a common size with a tool that writes keys, such as RSA of 2048 to 4096 bits or EC on P-256, and give that one.")
}

/// An algorithm is a way to sign.
///
/// `crypto.explained.failure.unsupported_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsupported_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsupported_what", "The algorithm is not supported here.")
}

/// An algorithm is a way to sign.
///
/// `crypto.explained.failure.unsupported_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsupported_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsupported_means", "Nothing was signed or checked.")
}

/// An algorithm is a way to sign, and an implementation the code that carries it out.
///
/// `crypto.explained.failure.unsupported_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsupported_todo", "Choose another algorithm, or an implementation that supports this one.")
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.explained.failure.unsupported_key_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsupported_key_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsupported_key_what", "The kind of key is not supported here.")
}

/// A key is what a program signs, checks or seals with. Its public half is what others check with.
///
/// `crypto.explained.failure.unsupported_key_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsupported_key_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsupported_key_means", "No public key was given for it.")
}

/// A key is what a program signs, checks or seals with. An implementation is the code that carries it out.
///
/// `crypto.explained.failure.unsupported_key_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsupported_key_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsupported_key_todo", "Give a key of another kind, or choose an implementation built with this one.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.unsealable_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsealable_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsealable_what", "Nothing can be sealed here.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.unsealable_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsealable_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsealable_means", "The value was not sealed, and nothing was stored.")
}

/// To seal a value is to encrypt it so that a change is seen. A host is where the program runs.
///
/// `crypto.explained.failure.unsealable_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsealable_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsealable_todo", "Seal it on a host that has a source of random bytes.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.unsealed_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsealed_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsealed_what", "The sealed value cannot be opened.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.unsealed_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsealed_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsealed_means", "It was sealed under another key, for another purpose or bound to other data, or it was changed since.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.unsealed_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_unsealed_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.unsealed_todo", "Check that the key is the one it was sealed under; if the key was replaced, seal the value again.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.too_long_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_too_long_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.too_long_what", "The value is too long to be sealed.")
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.explained.failure.too_long_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_too_long_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.too_long_means", "Nothing was sealed or sent.")
}

/// The message is one pushed to a browser, and padding is bytes that hide how long it is.
///
/// `crypto.explained.failure.too_long_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_too_long_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.too_long_todo", "Send less in the message, or less padding, and fetch the rest when it arrives.")
}

/// A body is encrypted in pieces of one size, its records.
///
/// `crypto.explained.failure.uncodable_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_uncodable_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.uncodable_what", "The body cannot be coded as asked.")
}

/// To seal a value is to encrypt it so that a change is seen. Random bytes are drawn for it.
///
/// `crypto.explained.failure.uncodable_means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_uncodable_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.uncodable_means", "Nothing was sealed, and nothing was drawn for it.")
}

/// A body is encrypted in pieces of one size, its records. The key id is a name of the key sent with it.
///
/// `crypto.explained.failure.uncodable_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_failure_uncodable_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.failure.uncodable_todo", "Code it in records of at least 18 bytes, under a key id of at most 255 bytes.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.means", "Nothing the token says was believed.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.malformed_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_malformed_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.malformed_what", "The token is not a signed token in its compact form.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. The name base64url is that of a way to write bytes.
///
/// `crypto.explained.jws.malformed_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_malformed_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.malformed_todo", "Send the token as it was issued, whole: three parts in base64url joined by dots.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.algorithm_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_algorithm_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.algorithm_what", "The token is signed in a way that is not accepted.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. An algorithm is a way to sign.
///
/// `crypto.explained.jws.algorithm_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_algorithm_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.algorithm_todo", "Have the issuer sign with an algorithm that is accepted here.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.critical_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_critical_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.critical_what", "The token asks for an extension that is not understood here.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. Its header says how it is signed. What is in backquotes is written so.
///
/// `crypto.explained.jws.critical_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_critical_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.critical_todo", "Have the issuer sign without critical extensions: a header that marks a member with `crit` is never accepted.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.unknown_key_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_unknown_key_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.unknown_key_what", "The token names a key that is not among the keys given.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.unknown_key_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_unknown_key_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.unknown_key_todo", "Fetch the issuer's keys again, and not more often than once in a while: anyone can name a key that does not exist.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. An algorithm is a way to sign.
///
/// `crypto.explained.jws.unfit_key_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_unfit_key_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.unfit_key_what", "The key the token names is not one for its algorithm.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. An algorithm is a way to sign.
///
/// `crypto.explained.jws.unfit_key_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_unfit_key_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.unfit_key_todo", "Check that the issuer's keys say what each is for, and that the token is signed with the algorithm of its key.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.unusable_key_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_unusable_key_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.unusable_key_what", "The key the token names cannot be used.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.unusable_key_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_unusable_key_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.unusable_key_todo", "Check the keys that were given: the key is of a kind, a size or a form that is not read or not taken here.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.wrong_signature_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_wrong_signature_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.wrong_signature_what", "The token's signature is not its key's.")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.explained.jws.wrong_signature_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_wrong_signature_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.wrong_signature_todo", "Get a new token from the issuer; one that was changed, or signed by someone else, is never accepted.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.jws.chain_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_chain_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.chain_what", "The certificates the token carries do not vouch for its key.")
}

/// A token is a signed text that says who somebody is, in the form called JWS. A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.explained.jws.chain_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_jws_chain_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.jws.chain_todo", "Check that the roots given are the issuer's, and that the clock is right; a token that carries certificates no root signed is never accepted.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.explained.pem.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.means", "Nothing was read from it or written.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.explained.pem.armour_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_armour_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.armour_what", "The text is not one PEM block.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.explained.pem.armour_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_armour_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.armour_todo", "Give one block, whole, with no text around it and no headers in it.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.explained.pem.label_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_label_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.label_what", "The block's label is not one PEM allows.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label. ASCII is the plain characters.
///
/// `crypto.explained.pem.label_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_label_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.label_todo", "Name the block in printable ASCII, such as CERTIFICATE, with single spaces between words.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.explained.pem.private_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_private_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.private_what", "The block holds a private key.")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label. `PrivateKey` is a name in the code and stays as it is.
///
/// `crypto.explained.pem.private_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pem_private_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.pem.private_todo", "Read and write a private key as a PrivateKey, which keeps it secret.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
///
/// `crypto.explained.vapid.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.means", "No token was signed, and nothing was sent.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
///
/// `crypto.explained.vapid.curve_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_curve_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.curve_what", "The key is not one a VAPID token is signed with.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. P-256 is a name.
///
/// `crypto.explained.vapid.curve_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_curve_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.curve_todo", "Make a key on P-256, such as a Web Push library makes, and give that one.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
///
/// `crypto.explained.vapid.unpaired_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_unpaired_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.unpaired_what", "The key carries no public half.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. JWK, base64url and PEM are ways to write a key.
///
/// `crypto.explained.vapid.unpaired_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_unpaired_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.unpaired_todo", "Give the key as a JWK, as the pair of base64url texts a Web Push library writes, or as PEM written with its public point, as OpenSSL writes it.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. The contact says who runs the server.
///
/// `crypto.explained.vapid.subject_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_subject_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.subject_what", "The contact is not a mail or web address.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. The contact says who runs the server.
///
/// `crypto.explained.vapid.subject_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_subject_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.subject_todo", "Give a mailto: address, such as mailto:push@example.com, or an https: address of a page that says who to contact.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. An origin is the scheme and the host of an address.
///
/// `crypto.explained.vapid.audience_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_audience_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.audience_what", "The push service is not named by its origin.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. The endpoint is the address a push is sent to.
///
/// `crypto.explained.vapid.audience_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_audience_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.audience_todo", "Name the push service by the scheme and host of the subscription's endpoint, such as https://push.example.net.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
///
/// `crypto.explained.vapid.lifetime_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_lifetime_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.lifetime_what", "The token would not last as long as a push service allows.")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
///
/// `crypto.explained.vapid.lifetime_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_vapid_lifetime_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.vapid.lifetime_todo", "Ask for a token that lasts at least a second and at most 24 hours; 12 hours is usual.")
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.explained.password.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.means", "No password was set or checked with it.")
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.explained.password.malformed_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_malformed_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.malformed_what", "The text is not a password hash that is read here.")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id, bcrypt and Qt's form are ways to make one, and PHC the name of a form. What is in backquotes is written so.
///
/// `crypto.explained.password.malformed_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_malformed_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.malformed_todo", "Give the hash as the program that made it wrote it, whole: Argon2id in its PHC string, bcrypt from `$2b$`, or Qt's `@ByteArray(…)`.")
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.explained.password.unsupported_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_unsupported_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.unsupported_what", "The hash is of a kind that is not read here.")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id and bcrypt are ways to make one.
///
/// `crypto.explained.password.unsupported_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.unsupported_todo", "Have the program make it with Argon2id, version 19, or with bcrypt.")
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.explained.password.too_costly_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_too_costly_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.too_costly_what", "The hash costs more to check than is allowed here.")
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.explained.password.too_costly_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_too_costly_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.too_costly_todo", "Make it again at a lower cost, or allow more where it is read.")
}

/// A password is kept as its hash, a value the password cannot be read from. The parameters say how much work it takes.
///
/// `crypto.explained.password.invalid_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_invalid_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.invalid_what", "No hash is made with these parameters.")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id and bcrypt are ways to make one; its passes and lanes say how. The salt is random bytes in it.
///
/// `crypto.explained.password.invalid_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_invalid_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.invalid_todo", "Give Argon2id at least 8 KiB a lane, one pass and one lane, bcrypt a cost of 4 to 31, and a salt of the length the form takes.")
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.explained.password.below_floor_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_below_floor_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.below_floor_what", "The hash would be cheap to guess against.")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id, bcrypt and Qt's form are ways to make one, and the floor is the least work it may take. What is in backquotes is written so.
///
/// `crypto.explained.password.below_floor_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_below_floor_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.below_floor_todo", "Make it at the floor or above: Argon2id of at least 7 MiB and five passes, or 19 MiB and two, bcrypt at cost 10 or more, or Qt's form at 10000 iterations or more. A test, or a system that checks cheaper hashes it cannot change, makes it with `below_floor`.")
}

/// A password is kept as its hash, a value the password cannot be read from. The name bcrypt is that of a way to make one.
///
/// `crypto.explained.password.too_long_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_too_long_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.too_long_what", "The password is longer than bcrypt reads.")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id is a way to make one.
///
/// `crypto.explained.password.too_long_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_too_long_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.too_long_todo", "Choose a password of at most 72 bytes, or a form that reads all of it, such as Argon2id.")
}

/// A password is kept as its hash, a value the password cannot be read from. The name bcrypt is that of a way to make one.
///
/// `crypto.explained.password.nul_byte_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_nul_byte_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.nul_byte_what", "The password holds a character bcrypt stops at.")
}

/// A password is kept as its hash, a value the password cannot be read from. NUL is the name of a character.
///
/// `crypto.explained.password.nul_byte_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_nul_byte_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.nul_byte_todo", "Choose a password without a NUL character.")
}

/// A password is kept as its hash, a value the password cannot be read from. The salt is random bytes in it.
///
/// `crypto.explained.password.unsalted_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_unsalted_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.unsalted_what", "No salt could be drawn.")
}

/// A password is kept as its hash, a value the password cannot be read from. A host is where the program runs.
///
/// `crypto.explained.password.unsalted_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_password_unsalted_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.password.unsalted_todo", "Make the hash on a host that has a source of random bytes.")
}
