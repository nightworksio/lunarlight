// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * It stands within a message, for a key that has no name.
 *
 * `crypto.key.unnamed`
 */
export function keyUnnamed(): said.Message {
    return new said.Message('crypto.key.unnamed', 'the key');
}

/**
 * It stands within a message. The name is that of the secret the key was read from, such as `SIGNING_KEY`.
 *
 * `crypto.key.named`
 */
export function keyNamed(name: string): said.Message {
    return new said.Message('crypto.key.named', `the key ${name}`, [
        said.publicly('name', said.text(name)),
    ]);
}

/**
 * It stands within a message, for a key both sides hold.
 *
 * `crypto.kind.shared`
 */
export function kindShared(): said.Message {
    return new said.Message('crypto.kind.shared', 'a shared secret');
}

/**
 * It stands within a message. The name is that of a kind of key, such as RSA, Ed25519 or ML-DSA-44.
 *
 * `crypto.kind.named`
 */
export function kindNamed(name: string): said.Message {
    return new said.Message('crypto.kind.named', `an ${name} key`, [
        said.publicly('name', said.text(name)),
    ]);
}

/**
 * It stands within a message. EC is a kind of key, and the curve the name of one, such as P-256.
 *
 * `crypto.kind.ec`
 */
export function kindEc(curve: string): said.Message {
    return new said.Message('crypto.kind.ec', `an EC key on ${curve}`, [
        said.publicly('curve', said.text(curve)),
    ]);
}

/**
 * It stands within a message. The name is that of an algorithm, a way to sign, such as RS256.
 *
 * `crypto.algorithm.named`
 */
export function algorithmNamed(name: string): said.Message {
    return new said.Message('crypto.algorithm.named', name, [
        said.publicly('name', said.text(name)),
    ]);
}

/**
 * It stands within a message. The name is that of an algorithm, a way to sign, such as ES384, and the curve the name of one, such as P-256.
 *
 * `crypto.algorithm.on_curve`
 */
export function algorithmOnCurve(name: string, curve: string): said.Message {
    return new said.Message('crypto.algorithm.on_curve', `${name} on ${curve}`, [
        said.publicly('name', said.text(name)),
        said.publicly('curve', said.text(curve)),
    ]);
}

/**
 * A key is what a program signs, checks or seals with. The key is one of the messages under `key`, and the reason one of those under `reason`.
 *
 * `crypto.unread`
 */
export function unread(key: said.Message, reason: said.Message): said.Message {
    return new said.Message('crypto.unread', `${key.english} cannot be read: ${reason.english}`, [
        said.publicly('key', said.nested(key.said)),
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/**
 * It ends the message `unread`. PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
 *
 * `crypto.reason.armour`
 */
export function reasonArmour(): said.Message {
    return new said.Message('crypto.reason.armour', 'it is not one PEM block of a key, with nothing around it but whitespace');
}

/**
 * It ends the message `unread`. A key is what a program signs, checks or seals with.
 *
 * `crypto.reason.encoding`
 */
export function reasonEncoding(): said.Message {
    return new said.Message('crypto.reason.encoding', 'its bytes are not written as the structure of a key is');
}

/**
 * It ends the message `unread`. A JWK is a key written as JSON.
 *
 * `crypto.reason.json`
 */
export function reasonJson(): said.Message {
    return new said.Message('crypto.reason.json', 'it is not a JWK of a key type with every member that type needs');
}

/**
 * It ends the message `unread`. A key is what a program signs, checks or seals with.
 *
 * `crypto.reason.unsupported`
 */
export function reasonUnsupported(): said.Message {
    return new said.Message('crypto.reason.unsupported', 'it is of an algorithm, a curve or a type that is not read here');
}

/**
 * It ends the message `unread`. A key is what a program signs, checks or seals with.
 *
 * `crypto.reason.invalid`
 */
export function reasonInvalid(): said.Message {
    return new said.Message('crypto.reason.invalid', 'a value in it has a length or a size that no key of its type has');
}

/**
 * It ends the message `unread`. A key is what a program signs, checks or seals with.
 *
 * `crypto.reason.too_large`
 */
export function reasonTooLarge(): said.Message {
    return new said.Message('crypto.reason.too_large', 'it is larger than a key is read');
}

/**
 * A key is what a program signs, checks or seals with. The algorithm and the kind of key to give are messages of their own.
 *
 * `crypto.failure.wrong_key`
 */
export function failureWrongKey(key: said.Message, algorithm: said.Message, kind: said.Message): said.Message {
    return new said.Message('crypto.failure.wrong_key', `${key.english} is not a key ${algorithm.english} signs or verifies with; give ${kind.english}`, [
        said.publicly('key', said.nested(key.said)),
        said.publicly('algorithm', said.nested(algorithm.said)),
        said.publicly('kind', said.nested(kind.said)),
    ]);
}

/**
 * A key is what a program signs, checks or seals with.
 *
 * `crypto.failure.refused`
 */
export function failureRefused(key: said.Message): said.Message {
    return new said.Message('crypto.failure.refused', `${key.english} is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with`, [
        said.publicly('key', said.nested(key.said)),
    ]);
}

/**
 * A key is what a program signs, checks or seals with. The algorithm is a message of its own.
 *
 * `crypto.failure.unsupported`
 */
export function failureUnsupported(algorithm: said.Message): said.Message {
    return new said.Message('crypto.failure.unsupported', `no signature of ${algorithm.english} is made or checked here`, [
        said.publicly('algorithm', said.nested(algorithm.said)),
    ]);
}

/**
 * A key is what a program signs, checks or seals with. The kind is one of the messages under `kind`.
 *
 * `crypto.failure.unsupported_key`
 */
export function failureUnsupportedKey(kind: said.Message): said.Message {
    return new said.Message('crypto.failure.unsupported_key', `no public key of ${kind.english} is given here`, [
        said.publicly('kind', said.nested(kind.said)),
    ]);
}

/**
 * A key is what a program signs, checks or seals with. The kind is one of the messages under `kind`.
 *
 * `crypto.failure.unsupported_key_named`
 */
export function failureUnsupportedKeyNamed(key: said.Message, kind: said.Message): said.Message {
    return new said.Message('crypto.failure.unsupported_key_named', `no public key of ${key.english}, ${kind.english}, is given here`, [
        said.publicly('key', said.nested(key.said)),
        said.publicly('kind', said.nested(kind.said)),
    ]);
}

/**
 * To seal a value is to encrypt it so that a change is seen.
 *
 * `crypto.failure.unsealable`
 */
export function failureUnsealable(key: said.Message): said.Message {
    return new said.Message('crypto.failure.unsealable', `nothing can be sealed under ${key.english} here`, [
        said.publicly('key', said.nested(key.said)),
    ]);
}

/**
 * To seal a value is to encrypt it so that a change is seen.
 *
 * `crypto.failure.unsealed`
 */
export function failureUnsealed(key: said.Message): said.Message {
    return new said.Message('crypto.failure.unsealed', `what was sealed under ${key.english} cannot be opened: it was sealed under another key, for another purpose or bound to other data, or changed since`, [
        said.publicly('key', said.nested(key.said)),
    ]);
}

/**
 * To seal a value is to encrypt it so that a change is seen.
 *
 * `crypto.failure.too_long`
 */
export function failureTooLong(limit: number | bigint): said.Message {
    return new said.Message('crypto.failure.too_long', `the value is longer than the ${limit} bytes it may have to be sealed`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/**
 * A body is encrypted in pieces of one size, its records. The key id is a name of the key sent with it.
 *
 * `crypto.failure.uncodable`
 */
export function failureUncodable(fewest: number | bigint): said.Message {
    return new said.Message('crypto.failure.uncodable', `a body is coded in records of at least ${fewest} bytes, under a key id of at most 255 bytes`, [
        said.publicly('fewest', said.whole(fewest)),
    ]);
}

/**
 * PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label.
 *
 * `crypto.pem.armour`
 */
export function pemArmour(): said.Message {
    return new said.Message('crypto.pem.armour', 'the text is not one PEM block with nothing around it');
}

/**
 * PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label. ASCII is the plain characters.
 *
 * `crypto.pem.label`
 */
export function pemLabel(): said.Message {
    return new said.Message('crypto.pem.label', 'the label is not printable ASCII with single spaces or hyphens between words');
}

/**
 * PEM is a way to write a key or a certificate as text, in a block between two lines that name it, its label. `PrivateKey` is a name in the code and stays as it is.
 *
 * `crypto.pem.private`
 */
export function pemPrivate(): said.Message {
    return new said.Message('crypto.pem.private', 'the block holds a private key, which is read and written as a PrivateKey');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS.
 *
 * `crypto.jws.malformed`
 */
export function jwsMalformed(): said.Message {
    return new said.Message('crypto.jws.malformed', 'the token is not a JWS in its compact form');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS. An algorithm is a way to sign.
 *
 * `crypto.jws.algorithm`
 */
export function jwsAlgorithm(): said.Message {
    return new said.Message('crypto.jws.algorithm', 'the token is signed with an algorithm that is not accepted');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS. Its header says how it is signed.
 *
 * `crypto.jws.critical`
 */
export function jwsCritical(): said.Message {
    return new said.Message('crypto.jws.critical', 'the token marks a member of its header as critical, an extension that is not understood');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS.
 *
 * `crypto.jws.unknown_key`
 */
export function jwsUnknownKey(): said.Message {
    return new said.Message('crypto.jws.unknown_key', 'the token names a key that is not among the keys given');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS.
 *
 * `crypto.jws.unfit_key`
 */
export function jwsUnfitKey(): said.Message {
    return new said.Message('crypto.jws.unfit_key', 'the key the token names is not one for the algorithm it is signed with');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS.
 *
 * `crypto.jws.unusable_key`
 */
export function jwsUnusableKey(): said.Message {
    return new said.Message('crypto.jws.unusable_key', 'the key the token names cannot be read or is refused; check the keys that were given');
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS.
 *
 * `crypto.jws.wrong_signature`
 */
export function jwsWrongSignature(): said.Message {
    return new said.Message('crypto.jws.wrong_signature', "the token's signature is not its key's");
}

/**
 * A token is a signed text that says who somebody is, in the form called JWS. The reason is one of the messages under `chain`.
 *
 * `crypto.jws.chain`
 */
export function jwsChain(reason: said.Message): said.Message {
    return new said.Message('crypto.jws.chain', `the token's certificates do not vouch for its key: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/**
 * A password is kept as its hash, a value the password cannot be read from.
 *
 * `crypto.password.malformed`
 */
export function passwordMalformed(): said.Message {
    return new said.Message('crypto.password.malformed', 'the text is not a password hash in a form that is read here');
}

/**
 * A password is kept as its hash, a value the password cannot be read from. Argon2id is a way to make one.
 *
 * `crypto.password.unsupported`
 */
export function passwordUnsupported(): said.Message {
    return new said.Message('crypto.password.unsupported', 'the hash is of a variant or a version not read here: Argon2id is read at version 19');
}

/**
 * A password is kept as its hash, a value the password cannot be read from. Its cost is the work it takes to make it.
 *
 * `crypto.password.too_costly`
 */
export function passwordTooCostly(): said.Message {
    return new said.Message('crypto.password.too_costly', 'the hash costs more to check than is allowed here');
}

/**
 * A password is kept as its hash, a value the password cannot be read from. The parameters say how much work it takes, and the salt is random bytes in it.
 *
 * `crypto.password.invalid`
 */
export function passwordInvalid(): said.Message {
    return new said.Message('crypto.password.invalid', 'no hash is made with these parameters or this salt');
}

/**
 * A password is kept as its hash, a value the password cannot be read from. Argon2id, bcrypt and Qt's form are ways to make one, and the floor is the least work it may take.
 *
 * `crypto.password.below_floor`
 */
export function passwordBelowFloor(): said.Message {
    return new said.Message('crypto.password.below_floor', "the hash would cost less than the floor: Argon2id of 35840 KiB times its passes, such as 7 MiB and five passes, bcrypt at cost 10, or Qt's form at 10000 iterations");
}

/**
 * A password is kept as its hash, a value the password cannot be read from. The name bcrypt is that of a way to make one.
 *
 * `crypto.password.too_long`
 */
export function passwordTooLong(): said.Message {
    return new said.Message('crypto.password.too_long', 'the password is longer than the 72 bytes bcrypt reads');
}

/**
 * A password is kept as its hash, a value the password cannot be read from. The name bcrypt is that of a way to make one, and NUL that of a character.
 *
 * `crypto.password.nul_byte`
 */
export function passwordNulByte(): said.Message {
    return new said.Message('crypto.password.nul_byte', 'the password holds a NUL, where bcrypt stops reading');
}

/**
 * A password is kept as its hash, a value the password cannot be read from. The salt is random bytes in it.
 *
 * `crypto.password.unsalted`
 */
export function passwordUnsalted(): said.Message {
    return new said.Message('crypto.password.unsalted', 'no random bytes could be drawn for the salt');
}

/**
 * A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. EC, P-256 and ES256 are names.
 *
 * `crypto.vapid.curve`
 */
export function vapidCurve(): said.Message {
    return new said.Message('crypto.vapid.curve', 'the key is not an EC key on P-256, which ES256 signs with');
}

/**
 * A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. JWK, base64url and PEM are ways to write a key.
 *
 * `crypto.vapid.unpaired`
 */
export function vapidUnpaired(): said.Message {
    return new said.Message('crypto.vapid.unpaired', 'the key carries no public half beside it; give it as a JWK, as the base64url pair, or as PEM written with its public point');
}

/**
 * A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. The contact says who runs the server.
 *
 * `crypto.vapid.subject`
 */
export function vapidSubject(most: number | bigint): said.Message {
    return new said.Message('crypto.vapid.subject', `the contact is not a mailto: address or an https: address of at most ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/**
 * A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs. An origin is the scheme and the host of an address.
 *
 * `crypto.vapid.audience`
 */
export function vapidAudience(most: number | bigint): said.Message {
    return new said.Message('crypto.vapid.audience', `the push service is not named by an https origin of at most ${most} bytes`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/**
 * A push service hands a message to a browser. VAPID is how a server names itself to it, by a token it signs.
 *
 * `crypto.vapid.lifetime`
 */
export function vapidLifetime(most: number | bigint): said.Message {
    return new said.Message('crypto.vapid.lifetime', `a token is good for at least a second and at most ${most} hours`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.certificate.too_large`
 */
export function certificateTooLarge(): said.Message {
    return new said.Message('crypto.certificate.too_large', 'the certificate is larger than a certificate is read from');
}

/**
 * A certificate says whose a key is, and is signed by its issuer. X.509 and DER are the names of its form.
 *
 * `crypto.certificate.malformed`
 */
export function certificateMalformed(): said.Message {
    return new said.Message('crypto.certificate.malformed', 'the bytes are not one X.509 certificate in DER');
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.certificate.unreadable_key`
 */
export function certificateUnreadableKey(): said.Message {
    return new said.Message('crypto.certificate.unreadable_key', "the certificate's key is not one that is read here");
}

/**
 * A certificate says whose a key is, and is signed by its issuer. A strict reading takes only what the standard allows.
 *
 * `crypto.certificate.negative_serial`
 */
export function certificateNegativeSerial(): said.Message {
    return new said.Message('crypto.certificate.negative_serial', "the certificate's serial number is negative, which a strict reading refuses");
}

/**
 * A certificate says whose a key is, and is signed by its issuer. ECDSA is a way to sign, and NULL a value in the certificate.
 *
 * `crypto.certificate.null_parameters`
 */
export function certificateNullParameters(): said.Message {
    return new said.Message('crypto.certificate.null_parameters', 'the certificate names ECDSA with a NULL parameter, which a strict reading refuses');
}

/**
 * A certificate says whose a key is, and is signed by its issuer. The alternative names are the hosts and addresses it is for.
 *
 * `crypto.certificate.unreadable_name`
 */
export function certificateUnreadableName(): said.Message {
    return new said.Message('crypto.certificate.unreadable_name', "one of the certificate's alternative names is not written as its kind is");
}

/**
 * A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for. RFC 5280 is the standard for certificates.
 *
 * `crypto.certificate.unreadable_constraints`
 */
export function certificateUnreadableConstraints(): said.Message {
    return new said.Message('crypto.certificate.unreadable_constraints', "the certificate's name constraints are not written as RFC 5280 writes them");
}

/**
 * A revocation list is the certificates an authority has taken back. DER is the name of its form.
 *
 * `crypto.certificate.unreadable_list`
 */
export function certificateUnreadableList(): said.Message {
    return new said.Message('crypto.certificate.unreadable_list', 'the bytes are not one certificate revocation list in DER that is read here');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.empty`
 */
export function chainEmpty(): said.Message {
    return new said.Message('crypto.chain.empty', 'the chain holds no certificate');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.too_long`
 */
export function chainTooLong(): said.Message {
    return new said.Message('crypto.chain.too_long', 'the chain holds more certificates than a chain is read with');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. An extension is a part of a certificate beyond the common ones.
 *
 * `crypto.chain.critical_extension`
 */
export function chainCriticalExtension(): said.Message {
    return new said.Message('crypto.chain.critical_extension', 'a certificate of the chain marks critical an extension that is not understood');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.out_of_date`
 */
export function chainOutOfDate(): said.Message {
    return new said.Message('crypto.chain.out_of_date', 'a certificate of the chain does not hold at this moment');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.unlinked`
 */
export function chainUnlinked(): said.Message {
    return new said.Message('crypto.chain.unlinked', 'a certificate of the chain is not issued by the next one');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.not_an_authority`
 */
export function chainNotAnAuthority(): said.Message {
    return new said.Message('crypto.chain.not_an_authority', 'a certificate of the chain signed another without being an authority that may');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.path_too_long`
 */
export function chainPathTooLong(): said.Message {
    return new said.Message('crypto.chain.path_too_long', 'an authority of the chain signed below more authorities than it allows');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. An algorithm is a way to sign.
 *
 * `crypto.chain.unaccepted_algorithm`
 */
export function chainUnacceptedAlgorithm(): said.Message {
    return new said.Message('crypto.chain.unaccepted_algorithm', 'a certificate of the chain is signed under an algorithm that is not accepted');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.unsigned`
 */
export function chainUnsigned(): said.Message {
    return new said.Message('crypto.chain.unsigned', 'a certificate of the chain is not signed by its issuer');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.no_root`
 */
export function chainNoRoot(): said.Message {
    return new said.Message('crypto.chain.no_root', 'the chain does not end in a certificate one of the roots signed');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
 *
 * `crypto.chain.unreadable_constraints`
 */
export function chainUnreadableConstraints(): said.Message {
    return new said.Message('crypto.chain.unreadable_constraints', 'the name constraints of an authority of the chain are not ones that are read here');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
 *
 * `crypto.chain.uncompared_name`
 */
export function chainUncomparedName(): said.Message {
    return new said.Message('crypto.chain.uncompared_name', "a certificate of the chain bears a name that cannot be held to its authority's name constraints");
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
 *
 * `crypto.chain.outside_constraints`
 */
export function chainOutsideConstraints(): said.Message {
    return new said.Message('crypto.chain.outside_constraints', 'a certificate of the chain bears a name its authority may not vouch for');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
 *
 * `crypto.chain.revoked`
 */
export function chainRevoked(): said.Message {
    return new said.Message('crypto.chain.revoked', 'a certificate of the chain is one its issuer has taken back');
}

/**
 * A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. A revocation list is the certificates an authority has taken back.
 *
 * `crypto.chain.revocation_unknown`
 */
export function chainRevocationUnknown(): said.Message {
    return new said.Message('crypto.chain.revocation_unknown', 'no revocation list answers for a certificate of the chain at this moment');
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.made.no_name`
 */
export function madeNoName(): said.Message {
    return new said.Message('crypto.made.no_name', 'a certificate is made out to at least one name or address');
}

/**
 * A certificate says whose a key is, and is signed by its issuer. DNS is where the names of hosts are looked up.
 *
 * `crypto.made.name`
 */
export function madeName(): said.Message {
    return new said.Message('crypto.made.name', "a name a certificate is made out to is a host's name in DNS, of labels of letters, digits and hyphens");
}

/**
 * A certificate says whose a key is, and is signed by its issuer. The common name is a name within it.
 *
 * `crypto.made.common_name`
 */
export function madeCommonName(most: number | bigint): said.Message {
    return new said.Message('crypto.made.common_name', `a common name is of one to ${most} characters, none of them a control character`, [
        said.publicly('most', said.whole(most)),
    ]);
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.made.dates`
 */
export function madeDates(): said.Message {
    return new said.Message('crypto.made.dates', 'a certificate holds from a date to a later one, each from the year 0 to the year 9999');
}

/**
 * A certificate says whose a key is, and is signed by its issuer. An algorithm is a way to sign.
 *
 * `crypto.made.algorithm`
 */
export function madeAlgorithm(): said.Message {
    return new said.Message('crypto.made.algorithm', 'the algorithm is not one a certificate is signed under here with a key of this kind');
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.made.not_an_authority`
 */
export function madeNotAnAuthority(): said.Message {
    return new said.Message('crypto.made.not_an_authority', 'a certificate is issued by one that is an authority, may sign certificates and has a name');
}

/**
 * A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for.
 *
 * `crypto.made.unreadable_constraints`
 */
export function madeUnreadableConstraints(): said.Message {
    return new said.Message('crypto.made.unreadable_constraints', 'the name constraints of the authority are not ones that are read here');
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.made.unpaired`
 */
export function madeUnpaired(): said.Message {
    return new said.Message('crypto.made.unpaired', "the authority's key is not the one its certificate is for");
}

/**
 * A certificate says whose a key is, and is signed by its issuer.
 *
 * `crypto.made.outside_constraints`
 */
export function madeOutsideConstraints(): said.Message {
    return new said.Message('crypto.made.outside_constraints', 'the certificate would bear a name its authority may not vouch for');
}

/**
 * A certificate says whose a key is, and is signed by its issuer. The reason is one of the messages under `certificate`.
 *
 * `crypto.made.unread`
 */
export function madeUnread(reason: said.Message): said.Message {
    return new said.Message('crypto.made.unread', `the certificate would not be read: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}

/**
 * A certificate says whose a key is, and is signed by its issuer. The reason is one of the messages under `failure`, or `unread`.
 *
 * `crypto.made.signing`
 */
export function madeSigning(reason: said.Message): said.Message {
    return new said.Message('crypto.made.signing', `the certificate could not be signed: ${reason.english}`, [
        said.publicly('reason', said.nested(reason.said)),
    ]);
}
