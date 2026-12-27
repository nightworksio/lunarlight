//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};

/// The configuration is what the application is set up with.
///
/// `webauthn.kind.configuration`
pub(crate) const fn kind_configuration() -> Message<'static> {
    Message::plain("webauthn.kind.configuration", "the configuration is not a JSON object of the names a configuration has, each of its type")
}

/// The relying party is the site or the application people sign in at.
///
/// `webauthn.kind.rp_id`
pub(crate) const fn kind_rp_id() -> Message<'static> {
    Message::plain("webauthn.kind.rp_id", "the relying party's id is not a domain written in lower case")
}

/// An App ID names an app of Apple's: the ID of its team, a dot and the ID of the app.
///
/// `webauthn.kind.app_id`
pub(crate) const fn kind_app_id() -> Message<'static> {
    Message::plain("webauthn.kind.app_id", "the App IDs are none, or one is not a Team ID, a dot and a bundle ID, or is given twice")
}

/// An app is named by its package name and a hash, SHA-256, of the certificates it is signed with.
///
/// `webauthn.kind.android_apps`
pub(crate) const fn kind_android_apps() -> Message<'static> {
    Message::plain("webauthn.kind.android_apps", "the Android apps are none, or one is not a package name with its signing certificates' SHA-256, or is given twice")
}

/// An origin is the address of a site: its scheme, host and port.
///
/// `webauthn.kind.origins`
pub(crate) const fn kind_origins() -> Message<'static> {
    Message::plain("webauthn.kind.origins", "the origins are none, or one is not an https origin, http on localhost or an Android app's, or is given twice")
}

/// An origin is the address of a site: its scheme, host and port. The top origin is that of the page a frame is in.
///
/// `webauthn.kind.top_origins`
pub(crate) const fn kind_top_origins() -> Message<'static> {
    Message::plain("webauthn.kind.top_origins", "a top origin is not an https origin or http on localhost, or is given twice")
}

/// An algorithm is a way to sign.
///
/// `webauthn.kind.algorithms`
pub(crate) const fn kind_algorithms() -> Message<'static> {
    Message::plain("webauthn.kind.algorithms", "the algorithms are none, or one is given twice or is not one a passkey signs with here")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey. A format is the way an attestation is written, such as packed; none and compound are the names of two.
///
/// `webauthn.kind.formats`
pub(crate) const fn kind_formats() -> Message<'static> {
    Message::plain("webauthn.kind.formats", "the formats are none but compound, or one is given twice or is not an attestation format read here")
}

/// A root is a certificate that is trusted for itself, and a chain leads to it from another. A format is the way an attestation is written, such as packed; none and compound are the names of two.
///
/// `webauthn.kind.roots`
pub(crate) const fn kind_roots() -> Message<'static> {
    Message::plain("webauthn.kind.roots", "a root is not a certificate or is given twice, is given for a format not allowed or with no chain, or a format of chains alone has none")
}

/// The status list is Google's, of the keys of Android phones that are no longer trusted; android-key is the name of a format.
///
/// `webauthn.kind.status_list`
pub(crate) const fn kind_status_list() -> Message<'static> {
    Message::plain("webauthn.kind.status_list", "the status list is not an object of entries named by serial numbers, or is given where android-key is not allowed")
}

/// The models are those of authenticators; none is the name of a format, and a chain leads from one certificate to a trusted one, its root.
///
/// `webauthn.kind.models`
pub(crate) const fn kind_models() -> Message<'static> {
    Message::plain("webauthn.kind.models", "the models are not a list as one is kept, are none, or are given beside roots, the format none or unrooted chains")
}

/// A challenge is a random text a passkey has to sign, and is good for a while.
///
/// `webauthn.kind.lifetime`
pub(crate) const fn kind_lifetime() -> Message<'static> {
    Message::plain("webauthn.kind.lifetime", "a challenge stands for 30 seconds at the least and 10 minutes at most")
}

/// The handle is the number the application knows the user by.
///
/// `webauthn.kind.user`
pub(crate) const fn kind_user() -> Message<'static> {
    Message::plain("webauthn.kind.user", "a name is empty or longer than 1024 bytes, or the user's handle is not 1 to 64 bytes")
}

/// A ceremony is one registration of a passkey, or one sign-in with it. It can be for the passkeys that are listed alone.
///
/// `webauthn.kind.listed`
pub(crate) const fn kind_listed() -> Message<'static> {
    Message::plain("webauthn.kind.listed", "more than 64 passkeys are listed")
}

/// The host is the machine or the platform the application runs on.
///
/// `webauthn.kind.random`
pub(crate) const fn kind_random() -> Message<'static> {
    Message::plain("webauthn.kind.random", "the host gave no random bytes for the challenge")
}

/// The record is what the application keeps of a passkey.
///
/// `webauthn.kind.record`
pub(crate) const fn kind_record() -> Message<'static> {
    Message::plain("webauthn.kind.record", "the passkey's stored record cannot be read")
}

/// The App Attest of Apple shows that a key belongs to an app.
///
/// `webauthn.kind.app_key`
pub(crate) const fn kind_app_key() -> Message<'static> {
    Message::plain("webauthn.kind.app_key", "the app's stored key cannot be read")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.kind.response`
pub(crate) const fn kind_response() -> Message<'static> {
    Message::plain("webauthn.kind.response", "the response is not the JSON of a passkey's response to this ceremony")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.kind.ceremony`
pub(crate) const fn kind_ceremony() -> Message<'static> {
    Message::plain("webauthn.kind.ceremony", "the pending ceremony cannot be read, or is of the other ceremony")
}

/// A challenge is a random text a passkey has to sign, and is good for a while.
///
/// `webauthn.kind.expired`
pub(crate) const fn kind_expired() -> Message<'static> {
    Message::plain("webauthn.kind.expired", "the challenge was issued longer ago than it stands for, or ahead of the time it is checked at")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.kind.not_allowed`
pub(crate) const fn kind_not_allowed() -> Message<'static> {
    Message::plain("webauthn.kind.not_allowed", "the passkey is not one this ceremony allowed")
}

/// The handle is the number the application knows the user by.
///
/// `webauthn.kind.user_handle`
pub(crate) const fn kind_user_handle() -> Message<'static> {
    Message::plain("webauthn.kind.user_handle", "the user handle is missing, or is not the passkey's user's")
}

/// The client data is what the browser writes of a ceremony, for the passkey to sign.
///
/// `webauthn.kind.client_data`
pub(crate) const fn kind_client_data() -> Message<'static> {
    Message::plain("webauthn.kind.client_data", "the client data is not a JSON object with each member of its type")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.kind.type`
pub(crate) const fn kind_type() -> Message<'static> {
    Message::plain("webauthn.kind.type", "the client data is of another ceremony")
}

/// A challenge is a random text a passkey has to sign.
///
/// `webauthn.kind.challenge`
pub(crate) const fn kind_challenge() -> Message<'static> {
    Message::plain("webauthn.kind.challenge", "the client data's challenge is not the ceremony's")
}

/// An origin is the address of a site: its scheme, host and port.
///
/// `webauthn.kind.origin`
pub(crate) const fn kind_origin() -> Message<'static> {
    Message::plain("webauthn.kind.origin", "the page or the app is not one of the configured origins")
}

/// A ceremony is one registration of a passkey, or one sign-in with it. A frame is a page within another page.
///
/// `webauthn.kind.cross_origin`
pub(crate) const fn kind_cross_origin() -> Message<'static> {
    Message::plain("webauthn.kind.cross_origin", "the ceremony ran in a frame of another origin")
}

/// A frame is a page within another page.
///
/// `webauthn.kind.top_origin`
pub(crate) const fn kind_top_origin() -> Message<'static> {
    Message::plain("webauthn.kind.top_origin", "the page the frame ran in is not one of the configured top origins")
}

/// CBOR is the name of a binary format; the three names are those of its members and stay as they are.
///
/// `webauthn.kind.attestation_object`
pub(crate) const fn kind_attestation_object() -> Message<'static> {
    Message::plain("webauthn.kind.attestation_object", "the attestation object is not a CBOR map of fmt, attStmt and authData alone")
}

/// The App Attest of Apple shows that a key belongs to an app. CBOR is the name of a binary format; the two names are those of its members and stay as they are.
///
/// `webauthn.kind.assertion`
pub(crate) const fn kind_assertion() -> Message<'static> {
    Message::plain("webauthn.kind.assertion", "the assertion is not a CBOR map of signature and authenticatorData alone")
}

/// An authenticator is what makes and keeps a passkey, such as a phone or a security key.
///
/// `webauthn.kind.authenticator_data`
pub(crate) const fn kind_authenticator_data() -> Message<'static> {
    Message::plain("webauthn.kind.authenticator_data", "the authenticator data is not written as its flags say")
}

/// The relying party is the site or the application people sign in at.
///
/// `webauthn.kind.rp_id_hash`
pub(crate) const fn kind_rp_id_hash() -> Message<'static> {
    Message::plain("webauthn.kind.rp_id_hash", "the authenticator data is for another relying party")
}

/// An authenticator is what makes and keeps a passkey, such as a phone or a security key. It asks for a touch, say.
///
/// `webauthn.kind.user_present`
pub(crate) const fn kind_user_present() -> Message<'static> {
    Message::plain("webauthn.kind.user_present", "the authenticator did not see the user present")
}

/// An authenticator is what makes and keeps a passkey, such as a phone or a security key. It asks for a PIN or a fingerprint, say.
///
/// `webauthn.kind.user_verified`
pub(crate) const fn kind_user_verified() -> Message<'static> {
    Message::plain("webauthn.kind.user_verified", "the authenticator did not verify the user")
}

/// A passkey can be kept on one device alone, or be backed up to an account.
///
/// `webauthn.kind.backup_state`
pub(crate) const fn kind_backup_state() -> Message<'static> {
    Message::plain("webauthn.kind.backup_state", "the passkey says it is backed up and cannot be")
}

/// A passkey can be kept on one device alone, or be backed up to an account.
///
/// `webauthn.kind.backup_eligible`
pub(crate) const fn kind_backup_eligible() -> Message<'static> {
    Message::plain("webauthn.kind.backup_eligible", "the passkey can be backed up where that is refused, or says otherwise of it than it did")
}

/// The response is what the browser handed back.
///
/// `webauthn.kind.id`
pub(crate) const fn kind_id() -> Message<'static> {
    Message::plain("webauthn.kind.id", "the passkey's id is longer than 1023 bytes or not the one the response names")
}

/// The relying party is the site or the application people sign in at. An algorithm is a way to sign.
///
/// `webauthn.kind.algorithm`
pub(crate) const fn kind_algorithm() -> Message<'static> {
    Message::plain("webauthn.kind.algorithm", "the passkey's algorithm is not one the relying party takes")
}

/// A short key can be guessed.
///
/// `webauthn.kind.public_key`
pub(crate) const fn kind_public_key() -> Message<'static> {
    Message::plain("webauthn.kind.public_key", "the passkey's public key cannot be read or is too short to trust")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.unsupported_format`
pub(crate) const fn kind_unsupported_format() -> Message<'static> {
    Message::plain("webauthn.kind.unsupported_format", "the attestation's format is not one read here")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey. The relying party is the site or the application people sign in at.
///
/// `webauthn.kind.format_not_allowed`
pub(crate) const fn kind_format_not_allowed() -> Message<'static> {
    Message::plain("webauthn.kind.format_not_allowed", "the attestation's format is not one the relying party allows")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.attestation_statement`
pub(crate) const fn kind_attestation_statement() -> Message<'static> {
    Message::plain("webauthn.kind.attestation_statement", "the attestation statement is not written as its format writes one")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.certificate`
pub(crate) const fn kind_certificate() -> Message<'static> {
    Message::plain("webauthn.kind.certificate", "a certificate of the attestation cannot be read")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.attestation_certificate`
pub(crate) const fn kind_attestation_certificate() -> Message<'static> {
    Message::plain("webauthn.kind.attestation_certificate", "the attestation's certificate is not what its format requires")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.aaguid`
pub(crate) const fn kind_aaguid() -> Message<'static> {
    Message::plain("webauthn.kind.aaguid", "the attestation's certificate names another model than the authenticator data")
}

/// The App Attest of Apple shows that a key belongs to an app. An environment is one for development or for production.
///
/// `webauthn.kind.environment`
pub(crate) const fn kind_environment() -> Message<'static> {
    Message::plain("webauthn.kind.environment", "the app's key is of an App Attest environment not taken")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey. An algorithm is a way to sign.
///
/// `webauthn.kind.attestation_algorithm`
pub(crate) const fn kind_attestation_algorithm() -> Message<'static> {
    Message::plain("webauthn.kind.attestation_algorithm", "the attestation statement's algorithm is not the passkey's, its key's or its format's")
}

/// A TPM is a chip that keeps keys.
///
/// `webauthn.kind.pub_area`
pub(crate) const fn kind_pub_area() -> Message<'static> {
    Message::plain("webauthn.kind.pub_area", "the TPM's description of the key cannot be read")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.attested_key`
pub(crate) const fn kind_attested_key() -> Message<'static> {
    Message::plain("webauthn.kind.attested_key", "the key the attestation vouches for is not the passkey's")
}

/// The App Attest of Apple shows that a key belongs to an app.
///
/// `webauthn.kind.key_id`
pub(crate) const fn kind_key_id() -> Message<'static> {
    Message::plain("webauthn.kind.key_id", "the key Apple certified is not the one the app named")
}

/// A TPM is a chip that keeps keys. A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.kind.cert_info`
pub(crate) const fn kind_cert_info() -> Message<'static> {
    Message::plain("webauthn.kind.cert_info", "what the TPM signed is not of this key and this ceremony")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.kind.nonce`
pub(crate) const fn kind_nonce() -> Message<'static> {
    Message::plain("webauthn.kind.nonce", "the certificate Apple made for the passkey is of another ceremony")
}

/// The key was made on an Android phone, which describes how it keeps it. A challenge is a random text the key has to be made for.
///
/// `webauthn.kind.key_description`
pub(crate) const fn kind_key_description() -> Message<'static> {
    Message::plain("webauthn.kind.key_description", "the Android key's description is unreadable, of another challenge, or of a key not made as it must be")
}

/// The key was made on an Android phone, which describes how it keeps it. A key in software can be copied.
///
/// `webauthn.kind.software`
pub(crate) const fn kind_software() -> Message<'static> {
    Message::plain("webauthn.kind.software", "the Android key is kept in software")
}

/// The key was made on an Android phone, which describes how it keeps it.
///
/// `webauthn.kind.security_level`
pub(crate) const fn kind_security_level() -> Message<'static> {
    Message::plain("webauthn.kind.security_level", "the Android key is kept below the security level taken")
}

/// The key was made on an Android phone, which describes how it keeps it. A phone that is unlocked can run any system.
///
/// `webauthn.kind.root_of_trust`
pub(crate) const fn kind_root_of_trust() -> Message<'static> {
    Message::plain("webauthn.kind.root_of_trust", "the Android key's phone is unlocked or did not boot verified")
}

/// The key was made on an Android phone, which describes how it keeps it.
///
/// `webauthn.kind.android_app`
pub(crate) const fn kind_android_app() -> Message<'static> {
    Message::plain("webauthn.kind.android_app", "the Android key was made for no app taken")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.kind.attestation_signature`
pub(crate) const fn kind_attestation_signature() -> Message<'static> {
    Message::plain("webauthn.kind.attestation_signature", "the attestation's signature does not hold")
}

/// The key was made on an Android phone, which describes how it keeps it. Google lists the certificates that are no longer trusted.
///
/// `webauthn.kind.revoked`
pub(crate) const fn kind_revoked() -> Message<'static> {
    Message::plain("webauthn.kind.revoked", "a certificate of the Android key's chain is one Google's status list names")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It names the day its next issue is due.
///
/// `webauthn.kind.models_expired`
pub(crate) const fn kind_models_expired() -> Message<'static> {
    Message::plain("webauthn.kind.models_expired", "the metadata the models were read from is overdue")
}

/// An authenticator is what makes and keeps a passkey, such as a phone or a security key. The relying party is the site or the application people sign in at.
///
/// `webauthn.kind.model`
pub(crate) const fn kind_model() -> Message<'static> {
    Message::plain("webauthn.kind.model", "the authenticator's model is not one the relying party takes")
}

/// An authenticator is what makes and keeps a passkey, such as a phone or a security key. A model can be reported as revoked or as compromised.
///
/// `webauthn.kind.model_status`
pub(crate) const fn kind_model_status() -> Message<'static> {
    Message::plain("webauthn.kind.model_status", "the authenticator's model was reported as one refused")
}

/// A chain leads from one certificate to the one that signed it, and so on.
///
/// `webauthn.kind.chain`
pub(crate) const fn kind_chain() -> Message<'static> {
    Message::plain("webauthn.kind.chain", "the attestation's certificates are not a chain")
}

/// A chain leads from one certificate to the one that signed it, up to a root, which is trusted for itself.
///
/// `webauthn.kind.no_root`
pub(crate) const fn kind_no_root() -> Message<'static> {
    Message::plain("webauthn.kind.no_root", "the attestation's chain reaches none of the relying party's roots")
}

/// A key checks the signature a passkey made.
///
/// `webauthn.kind.signature`
pub(crate) const fn kind_signature() -> Message<'static> {
    Message::plain("webauthn.kind.signature", "the signature does not hold")
}

/// The counter goes up at each signature, so a copy of a passkey is seen.
///
/// `webauthn.kind.counter`
pub(crate) const fn kind_counter() -> Message<'static> {
    Message::plain("webauthn.kind.counter", "the signature counter did not go up, or an attested key has signed before")
}

/// The verifier is the part of the program that checks signatures.
///
/// `webauthn.kind.unverifiable`
pub(crate) const fn kind_unverifiable() -> Message<'static> {
    Message::plain("webauthn.kind.unverifiable", "the verifier would not check the signature")
}

/// What is one of the messages under `kind` or `metadata`. The reason is a message of its own, which says why a key or a certificate is refused.
///
/// `webauthn.because`
pub(crate) fn because<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("webauthn.because", english)
        .public("what", what.said())
        .private("reason", reason.said())
}

/// What is one of the messages under `metadata`. The reason is the words of the HTTP client that asked, in English.
///
/// `webauthn.because_unanswered`
pub(crate) fn because_unanswered<'m>(what: &'m dyn Says, reason: &'m str) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("webauthn.because_unanswered", english)
        .public("what", what.said())
        .private("reason", reason)
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.unanswered`
pub(crate) const fn metadata_unanswered() -> Message<'static> {
    Message::plain("webauthn.metadata.unanswered", "the metadata service did not answer")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. A status is the number of an HTTP answer.
///
/// `webauthn.metadata.answered`
pub(crate) const fn metadata_answered() -> Message<'static> {
    Message::plain("webauthn.metadata.answered", "the metadata service answered with a status that is no metadata")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.too_long`
pub(crate) const fn metadata_too_long() -> Message<'static> {
    Message::plain("webauthn.metadata.too_long", "the metadata is longer than is read")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. JWS is the name of a form of signed text.
///
/// `webauthn.metadata.unreadable`
pub(crate) const fn metadata_unreadable() -> Message<'static> {
    Message::plain("webauthn.metadata.unreadable", "the metadata is not a JWS with the certificates of its key")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. An algorithm is a way to sign.
///
/// `webauthn.metadata.algorithm`
pub(crate) const fn metadata_algorithm() -> Message<'static> {
    Message::plain("webauthn.metadata.algorithm", "the metadata is signed under an algorithm that is not taken")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.chain`
pub(crate) const fn metadata_chain() -> Message<'static> {
    Message::plain("webauthn.metadata.chain", "the metadata's certificates are not taken")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.signature`
pub(crate) const fn metadata_signature() -> Message<'static> {
    Message::plain("webauthn.metadata.signature", "the metadata's signature does not hold")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.signer`
pub(crate) const fn metadata_signer() -> Message<'static> {
    Message::plain("webauthn.metadata.signer", "the metadata is signed by another than the metadata service")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.contents`
pub(crate) const fn metadata_contents() -> Message<'static> {
    Message::plain("webauthn.metadata.contents", "what the metadata says is not written as FIDO writes it")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.metadata.older`
pub(crate) const fn metadata_older() -> Message<'static> {
    Message::plain("webauthn.metadata.older", "the metadata is older than the metadata held")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It names the day its next issue is due.
///
/// `webauthn.metadata.expired`
pub(crate) const fn metadata_expired() -> Message<'static> {
    Message::plain("webauthn.metadata.expired", "the metadata's next issue is overdue")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It follows one of the messages under `metadata`. The answer was longer than this many bytes.
///
/// `webauthn.part.limit`
pub(crate) fn part_limit(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("webauthn.part.limit", english)
        .public("what", what.said())
        .public("most", most)
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It follows one of the messages under `metadata`. The status is the number of an HTTP answer, such as 404.
///
/// `webauthn.part.status`
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what} ({status})");
    Message::new("webauthn.part.status", english)
        .public("what", what.said())
        .public("status", status)
}
