//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};

/// It stands within a message, for a key that has no name.
///
/// `crypto.key.unnamed`
pub(crate) const fn key_unnamed() -> Message<'static> {
    Message::plain("crypto.key.unnamed", "the key")
}

/// It stands within a message. The name is that of the secret the key was read from, such as `SIGNING_KEY`.
///
/// `crypto.key.named`
pub(crate) fn key_named(name: &str) -> Message<'_> {
    let english = format!("the key {name}");
    Message::new("crypto.key.named", english)
        .public("name", name)
}

/// It stands within a message, for a key both sides hold.
///
/// `crypto.kind.shared`
pub(crate) const fn kind_shared() -> Message<'static> {
    Message::plain("crypto.kind.shared", "a shared secret")
}

/// It stands within a message. The name is that of a kind of key, such as RSA, Ed25519 or ML-DSA-44.
///
/// `crypto.kind.named`
pub(crate) fn kind_named(name: &str) -> Message<'_> {
    let english = format!("an {name} key");
    Message::new("crypto.kind.named", english)
        .public("name", name)
}

/// It stands within a message. EC is a kind of key, and the curve the name of one, such as P-256.
///
/// `crypto.kind.ec`
pub(crate) fn kind_ec(curve: &str) -> Message<'_> {
    let english = format!("an EC key on {curve}");
    Message::new("crypto.kind.ec", english)
        .public("curve", curve)
}

/// It stands within a message. The name is that of an algorithm, a way to sign, such as RS256.
///
/// `crypto.algorithm.named`
pub(crate) fn algorithm_named(name: &str) -> Message<'_> {
    let english = String::from(name);
    Message::new("crypto.algorithm.named", english)
        .public("name", name)
}

/// It stands within a message. The name is that of an algorithm, a way to sign, such as ES384, and the curve the name of one, such as P-256.
///
/// `crypto.algorithm.on_curve`
pub(crate) fn algorithm_on_curve<'m>(name: &'m str, curve: &'m str) -> Message<'m> {
    let english = format!("{name} on {curve}");
    Message::new("crypto.algorithm.on_curve", english)
        .public("name", name)
        .public("curve", curve)
}

/// A key is what a program signs, checks or seals with. The key is one of the messages under `key`, and the reason one of those under `reason`.
///
/// `crypto.unread`
pub(crate) fn unread<'m>(key: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{key} cannot be read: {reason}");
    Message::new("crypto.unread", english)
        .public("key", key.said())
        .public("reason", reason.said())
}

/// It ends the message `unread`. PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.reason.armour`
pub(crate) const fn reason_armour() -> Message<'static> {
    Message::plain("crypto.reason.armour", "it is not one PEM block of a key, with nothing around it but whitespace")
}

/// It ends the message `unread`. A key is what a program signs, checks or seals with.
///
/// `crypto.reason.encoding`
pub(crate) const fn reason_encoding() -> Message<'static> {
    Message::plain("crypto.reason.encoding", "its bytes are not written as the structure of a key is")
}

/// It ends the message `unread`. A JWK is a key written as JSON.
///
/// `crypto.reason.json`
pub(crate) const fn reason_json() -> Message<'static> {
    Message::plain("crypto.reason.json", "it is not a JWK of a key type with every member that type needs")
}

/// It ends the message `unread`. A key is what a program signs, checks or seals with.
///
/// `crypto.reason.unsupported`
pub(crate) const fn reason_unsupported() -> Message<'static> {
    Message::plain("crypto.reason.unsupported", "it is of an algorithm, a curve or a type that is not read here")
}

/// It ends the message `unread`. A key is what a program signs, checks or seals with.
///
/// `crypto.reason.invalid`
pub(crate) const fn reason_invalid() -> Message<'static> {
    Message::plain("crypto.reason.invalid", "a value in it has a length or a size that no key of its type has")
}

/// It ends the message `unread`. A key is what a program signs, checks or seals with.
///
/// `crypto.reason.too_large`
pub(crate) const fn reason_too_large() -> Message<'static> {
    Message::plain("crypto.reason.too_large", "it is larger than a key is read")
}

/// A key is what a program signs, checks or seals with. The algorithm and the kind of key to give are messages of their own.
///
/// `crypto.failure.wrong_key`
pub(crate) fn failure_wrong_key<'m>(key: &'m dyn Says, algorithm: &'m dyn Says, kind: &'m dyn Says) -> Message<'m> {
    let english = format!("{key} is not a key {algorithm} signs or verifies with; give {kind}");
    Message::new("crypto.failure.wrong_key", english)
        .public("key", key.said())
        .public("algorithm", algorithm.said())
        .public("kind", kind.said())
}

/// A key is what a program signs, checks or seals with.
///
/// `crypto.failure.refused`
pub(crate) fn failure_refused(key: &dyn Says) -> Message<'_> {
    let english = format!("{key} is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with");
    Message::new("crypto.failure.refused", english)
        .public("key", key.said())
}

/// A key is what a program signs, checks or seals with. The algorithm is a message of its own.
///
/// `crypto.failure.unsupported`
pub(crate) fn failure_unsupported(algorithm: &dyn Says) -> Message<'_> {
    let english = format!("no signature of {algorithm} is made or checked here");
    Message::new("crypto.failure.unsupported", english)
        .public("algorithm", algorithm.said())
}

/// A key is what a program signs, checks or seals with. The kind is one of the messages under `kind`.
///
/// `crypto.failure.unsupported_key`
pub(crate) fn failure_unsupported_key(kind: &dyn Says) -> Message<'_> {
    let english = format!("no public key of {kind} is given here");
    Message::new("crypto.failure.unsupported_key", english)
        .public("kind", kind.said())
}

/// A key is what a program signs, checks or seals with. The kind is one of the messages under `kind`.
///
/// `crypto.failure.unsupported_key_named`
pub(crate) fn failure_unsupported_key_named<'m>(key: &'m dyn Says, kind: &'m dyn Says) -> Message<'m> {
    let english = format!("no public key of {key}, {kind}, is given here");
    Message::new("crypto.failure.unsupported_key_named", english)
        .public("key", key.said())
        .public("kind", kind.said())
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.failure.unsealable`
pub(crate) fn failure_unsealable(key: &dyn Says) -> Message<'_> {
    let english = format!("nothing can be sealed under {key} here");
    Message::new("crypto.failure.unsealable", english)
        .public("key", key.said())
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.failure.unsealed`
pub(crate) fn failure_unsealed(key: &dyn Says) -> Message<'_> {
    let english = format!("what was sealed under {key} cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since");
    Message::new("crypto.failure.unsealed", english)
        .public("key", key.said())
}

/// To seal a value is to encrypt it so that a change is seen.
///
/// `crypto.failure.too_long`
pub(crate) fn failure_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the value is longer than the {limit} bytes it may have to be sealed");
    Message::new("crypto.failure.too_long", english)
        .public("limit", limit)
}

/// A body is encrypted in pieces of one size, its records. The key id is a name of the key sent with it.
///
/// `crypto.failure.uncodable`
pub(crate) fn failure_uncodable(fewest: impl Into<Whole>) -> Message<'static> {
    let fewest: Whole = fewest.into();
    let english = format!("a body is coded in records of at least {fewest} bytes, under a key id of at most 255 bytes");
    Message::new("crypto.failure.uncodable", english)
        .public("fewest", fewest)
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
///
/// `crypto.pem.armour`
pub(crate) const fn pem_armour() -> Message<'static> {
    Message::plain("crypto.pem.armour", "the text is not one PEM block with nothing around it")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label. ASCII is the plain characters.
///
/// `crypto.pem.label`
pub(crate) const fn pem_label() -> Message<'static> {
    Message::plain("crypto.pem.label", "the label is not printable ASCII with single spaces or hyphens between words")
}

/// PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label. `PrivateKey` is a name in the code and stays as it is.
///
/// `crypto.pem.private`
pub(crate) const fn pem_private() -> Message<'static> {
    Message::plain("crypto.pem.private", "the block holds a private key, which is read and written as a PrivateKey")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.jws.malformed`
pub(crate) const fn jws_malformed() -> Message<'static> {
    Message::plain("crypto.jws.malformed", "the token is not a JWS in its compact form")
}

/// A token is a signed text that says who somebody is, in the form called JWS. An algorithm is a way to sign.
///
/// `crypto.jws.algorithm`
pub(crate) const fn jws_algorithm() -> Message<'static> {
    Message::plain("crypto.jws.algorithm", "the token is signed with an algorithm that is not accepted")
}

/// A token is a signed text that says who somebody is, in the form called JWS. Its header says how it is signed.
///
/// `crypto.jws.critical`
pub(crate) const fn jws_critical() -> Message<'static> {
    Message::plain("crypto.jws.critical", "the token marks a member of its header as critical, an extension that is not understood")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.jws.unknown_key`
pub(crate) const fn jws_unknown_key() -> Message<'static> {
    Message::plain("crypto.jws.unknown_key", "the token names a key that is not among the keys given")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.jws.unfit_key`
pub(crate) const fn jws_unfit_key() -> Message<'static> {
    Message::plain("crypto.jws.unfit_key", "the key the token names is not one for the algorithm it is signed with")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.jws.unusable_key`
pub(crate) const fn jws_unusable_key() -> Message<'static> {
    Message::plain("crypto.jws.unusable_key", "the key the token names cannot be read or is refused; check the keys that were given")
}

/// A token is a signed text that says who somebody is, in the form called JWS.
///
/// `crypto.jws.wrong_signature`
pub(crate) const fn jws_wrong_signature() -> Message<'static> {
    Message::plain("crypto.jws.wrong_signature", "the token's signature is not its key's")
}

/// A token is a signed text that says who somebody is, in the form called JWS. The reason is one of the messages under `chain`.
///
/// `crypto.jws.chain`
pub(crate) fn jws_chain(reason: &dyn Says) -> Message<'_> {
    let english = format!("the token's certificates do not vouch for its key: {reason}");
    Message::new("crypto.jws.chain", english)
        .public("reason", reason.said())
}

/// A password is kept as its hash, a value the password cannot be read from.
///
/// `crypto.password.malformed`
pub(crate) const fn password_malformed() -> Message<'static> {
    Message::plain("crypto.password.malformed", "the text is not a password hash in a form that is read here")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id is a way to make one.
///
/// `crypto.password.unsupported`
pub(crate) const fn password_unsupported() -> Message<'static> {
    Message::plain("crypto.password.unsupported", "the hash is of a variant or a version not read here: Argon2id is read at version 19")
}

/// A password is kept as its hash, a value the password cannot be read from. Its cost is the work it takes to make it.
///
/// `crypto.password.too_costly`
pub(crate) const fn password_too_costly() -> Message<'static> {
    Message::plain("crypto.password.too_costly", "the hash costs more to check than is allowed here")
}

/// A password is kept as its hash, a value the password cannot be read from. The parameters say how much work it takes, and the salt is random bytes in it.
///
/// `crypto.password.invalid`
pub(crate) const fn password_invalid() -> Message<'static> {
    Message::plain("crypto.password.invalid", "no hash is made with these parameters or this salt")
}

/// A password is kept as its hash, a value the password cannot be read from. Argon2id, bcrypt and Qt's form are ways to make one, and the floor is the least work it may take.
///
/// `crypto.password.below_floor`
pub(crate) const fn password_below_floor() -> Message<'static> {
    Message::plain("crypto.password.below_floor", "the hash would cost less than the floor: Argon2id of 35840 KiB times its passes, such as 7 MiB and five passes, bcrypt at cost 10, or Qt's form at 10000 iterations")
}

/// A password is kept as its hash, a value the password cannot be read from. The name bcrypt is that of a way to make one.
///
/// `crypto.password.too_long`
pub(crate) const fn password_too_long() -> Message<'static> {
    Message::plain("crypto.password.too_long", "the password is longer than the 72 bytes bcrypt reads")
}

/// A password is kept as its hash, a value the password cannot be read from. The name bcrypt is that of a way to make one, and NUL that of a character.
///
/// `crypto.password.nul_byte`
pub(crate) const fn password_nul_byte() -> Message<'static> {
    Message::plain("crypto.password.nul_byte", "the password holds a NUL, where bcrypt stops reading")
}

/// A password is kept as its hash, a value the password cannot be read from. The salt is random bytes in it.
///
/// `crypto.password.unsalted`
pub(crate) const fn password_unsalted() -> Message<'static> {
    Message::plain("crypto.password.unsalted", "no random bytes could be drawn for the salt")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. EC, P-256 and ES256 are names.
///
/// `crypto.vapid.curve`
pub(crate) const fn vapid_curve() -> Message<'static> {
    Message::plain("crypto.vapid.curve", "the key is not an EC key on P-256, which ES256 signs with")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. JWK, base64url and PEM are ways to write a key.
///
/// `crypto.vapid.unpaired`
pub(crate) const fn vapid_unpaired() -> Message<'static> {
    Message::plain("crypto.vapid.unpaired", "the key carries no public half beside it; give it as a JWK, as the base64url pair, or as PEM written with its public point")
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. The contact says who runs the server.
///
/// `crypto.vapid.subject`
pub(crate) fn vapid_subject(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the contact is not a mailto: address or an https: address of at most {most} bytes");
    Message::new("crypto.vapid.subject", english)
        .public("most", most)
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. An origin is the scheme and the host of an address.
///
/// `crypto.vapid.audience`
pub(crate) fn vapid_audience(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the push service is not named by an https origin of at most {most} bytes");
    Message::new("crypto.vapid.audience", english)
        .public("most", most)
}

/// A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
///
/// `crypto.vapid.lifetime`
pub(crate) fn vapid_lifetime(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a token is good for at least a second and at most {most} hours");
    Message::new("crypto.vapid.lifetime", english)
        .public("most", most)
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.certificate.too_large`
pub(crate) const fn certificate_too_large() -> Message<'static> {
    Message::plain("crypto.certificate.too_large", "the certificate is larger than a certificate is read from")
}

/// A certificate says whose a key is, and is signed by its issuer. X.509 and DER are the names of its form.
///
/// `crypto.certificate.malformed`
pub(crate) const fn certificate_malformed() -> Message<'static> {
    Message::plain("crypto.certificate.malformed", "the bytes are not one X.509 certificate in DER")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.certificate.unreadable_key`
pub(crate) const fn certificate_unreadable_key() -> Message<'static> {
    Message::plain("crypto.certificate.unreadable_key", "the certificate's key is not one that is read here")
}

/// A certificate says whose a key is, and is signed by its issuer. A strict reading takes only what the standard allows.
///
/// `crypto.certificate.negative_serial`
pub(crate) const fn certificate_negative_serial() -> Message<'static> {
    Message::plain("crypto.certificate.negative_serial", "the certificate's serial number is negative, which a strict reading refuses")
}

/// A certificate says whose a key is, and is signed by its issuer. ECDSA is a way to sign, and NULL a value in the certificate.
///
/// `crypto.certificate.null_parameters`
pub(crate) const fn certificate_null_parameters() -> Message<'static> {
    Message::plain("crypto.certificate.null_parameters", "the certificate names ECDSA with a NULL parameter, which a strict reading refuses")
}

/// A certificate says whose a key is, and is signed by its issuer. The alternative names are the hosts and addresses it is for.
///
/// `crypto.certificate.unreadable_name`
pub(crate) const fn certificate_unreadable_name() -> Message<'static> {
    Message::plain("crypto.certificate.unreadable_name", "one of the certificate's alternative names is not written as its kind is")
}

/// A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for. RFC 5280 is the standard for certificates.
///
/// `crypto.certificate.unreadable_constraints`
pub(crate) const fn certificate_unreadable_constraints() -> Message<'static> {
    Message::plain("crypto.certificate.unreadable_constraints", "the certificate's name constraints are not written as RFC 5280 writes them")
}

/// A revocation list is the certificates an authority has taken back. DER is the name of its form.
///
/// `crypto.certificate.unreadable_list`
pub(crate) const fn certificate_unreadable_list() -> Message<'static> {
    Message::plain("crypto.certificate.unreadable_list", "the bytes are not one certificate revocation list in DER that is read here")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.empty`
pub(crate) const fn chain_empty() -> Message<'static> {
    Message::plain("crypto.chain.empty", "the chain holds no certificate")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.too_long`
pub(crate) const fn chain_too_long() -> Message<'static> {
    Message::plain("crypto.chain.too_long", "the chain holds more certificates than a chain is read with")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. An extension is a part of a certificate beyond the common ones.
///
/// `crypto.chain.critical_extension`
pub(crate) const fn chain_critical_extension() -> Message<'static> {
    Message::plain("crypto.chain.critical_extension", "a certificate of the chain marks critical an extension that is not understood")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.out_of_date`
pub(crate) const fn chain_out_of_date() -> Message<'static> {
    Message::plain("crypto.chain.out_of_date", "a certificate of the chain does not hold at this moment")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.unlinked`
pub(crate) const fn chain_unlinked() -> Message<'static> {
    Message::plain("crypto.chain.unlinked", "a certificate of the chain is not issued by the next one")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.not_an_authority`
pub(crate) const fn chain_not_an_authority() -> Message<'static> {
    Message::plain("crypto.chain.not_an_authority", "a certificate of the chain signed another without being an authority that may")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.path_too_long`
pub(crate) const fn chain_path_too_long() -> Message<'static> {
    Message::plain("crypto.chain.path_too_long", "an authority of the chain signed below more authorities than it allows")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. An algorithm is a way to sign.
///
/// `crypto.chain.unaccepted_algorithm`
pub(crate) const fn chain_unaccepted_algorithm() -> Message<'static> {
    Message::plain("crypto.chain.unaccepted_algorithm", "a certificate of the chain is signed under an algorithm that is not accepted")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.unsigned`
pub(crate) const fn chain_unsigned() -> Message<'static> {
    Message::plain("crypto.chain.unsigned", "a certificate of the chain is not signed by its issuer")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.no_root`
pub(crate) const fn chain_no_root() -> Message<'static> {
    Message::plain("crypto.chain.no_root", "the chain does not end in a certificate one of the roots signed")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
///
/// `crypto.chain.unreadable_constraints`
pub(crate) const fn chain_unreadable_constraints() -> Message<'static> {
    Message::plain("crypto.chain.unreadable_constraints", "the name constraints of an authority of the chain are not ones that are read here")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
///
/// `crypto.chain.uncompared_name`
pub(crate) const fn chain_uncompared_name() -> Message<'static> {
    Message::plain("crypto.chain.uncompared_name", "a certificate of the chain bears a name that cannot be held to its authority's name constraints")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
///
/// `crypto.chain.outside_constraints`
pub(crate) const fn chain_outside_constraints() -> Message<'static> {
    Message::plain("crypto.chain.outside_constraints", "a certificate of the chain bears a name its authority may not vouch for")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.chain.revoked`
pub(crate) const fn chain_revoked() -> Message<'static> {
    Message::plain("crypto.chain.revoked", "a certificate of the chain is one its issuer has taken back")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. A revocation list is the certificates an authority has taken back.
///
/// `crypto.chain.revocation_unknown`
pub(crate) const fn chain_revocation_unknown() -> Message<'static> {
    Message::plain("crypto.chain.revocation_unknown", "no revocation list answers for a certificate of the chain at this moment")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.made.no_name`
pub(crate) const fn made_no_name() -> Message<'static> {
    Message::plain("crypto.made.no_name", "a certificate is made out to at least one name or address")
}

/// A certificate says whose a key is, and is signed by its issuer. DNS is where the names of hosts are looked up.
///
/// `crypto.made.name`
pub(crate) const fn made_name() -> Message<'static> {
    Message::plain("crypto.made.name", "a name a certificate is made out to is a host's name in DNS, of labels of letters, digits and hyphens")
}

/// A certificate says whose a key is, and is signed by its issuer. The common name is a name within it.
///
/// `crypto.made.common_name`
pub(crate) fn made_common_name(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a common name is of one to {most} characters, none of them a control character");
    Message::new("crypto.made.common_name", english)
        .public("most", most)
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.made.dates`
pub(crate) const fn made_dates() -> Message<'static> {
    Message::plain("crypto.made.dates", "a certificate holds from a date to a later one, each from the year 0 to the year 9999")
}

/// A certificate says whose a key is, and is signed by its issuer. An algorithm is a way to sign.
///
/// `crypto.made.algorithm`
pub(crate) const fn made_algorithm() -> Message<'static> {
    Message::plain("crypto.made.algorithm", "the algorithm is not one a certificate is signed under here with a key of this kind")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.made.not_an_authority`
pub(crate) const fn made_not_an_authority() -> Message<'static> {
    Message::plain("crypto.made.not_an_authority", "a certificate is issued by one that is an authority, may sign certificates and has a name")
}

/// A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for.
///
/// `crypto.made.unreadable_constraints`
pub(crate) const fn made_unreadable_constraints() -> Message<'static> {
    Message::plain("crypto.made.unreadable_constraints", "the name constraints of the authority are not ones that are read here")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.made.unpaired`
pub(crate) const fn made_unpaired() -> Message<'static> {
    Message::plain("crypto.made.unpaired", "the authority's key is not the one its certificate is for")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.made.outside_constraints`
pub(crate) const fn made_outside_constraints() -> Message<'static> {
    Message::plain("crypto.made.outside_constraints", "the certificate would bear a name its authority may not vouch for")
}

/// A certificate says whose a key is, and is signed by its issuer. The reason is one of the messages under `certificate`.
///
/// `crypto.made.unread`
pub(crate) fn made_unread(reason: &dyn Says) -> Message<'_> {
    let english = format!("the certificate would not be read: {reason}");
    Message::new("crypto.made.unread", english)
        .public("reason", reason.said())
}

/// A certificate says whose a key is, and is signed by its issuer. The reason is one of the messages under `failure`, or `unread`.
///
/// `crypto.made.signing`
pub(crate) fn made_signing(reason: &dyn Says) -> Message<'_> {
    let english = format!("the certificate could not be signed: {reason}");
    Message::new("crypto.made.signing", english)
        .public("reason", reason.said())
}
