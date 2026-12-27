// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The configuration is what the application is set up with.
 *
 * `webauthn.kind.configuration`
 */
export function kindConfiguration(): said.Message {
    return new said.Message('webauthn.kind.configuration', 'the configuration is not a JSON object of the names a configuration has, each of its type');
}

/**
 * The relying party is the site or the application people sign in at.
 *
 * `webauthn.kind.rp_id`
 */
export function kindRpId(): said.Message {
    return new said.Message('webauthn.kind.rp_id', "the relying party's id is not a domain written in lower case");
}

/**
 * An App ID names an app of Apple's: the ID of its team, a dot and the ID of the app.
 *
 * `webauthn.kind.app_id`
 */
export function kindAppId(): said.Message {
    return new said.Message('webauthn.kind.app_id', 'the App IDs are none, or one is not a Team ID, a dot and a bundle ID, or is given twice');
}

/**
 * An app is named by its package name and a hash, SHA-256, of the certificates it is signed with.
 *
 * `webauthn.kind.android_apps`
 */
export function kindAndroidApps(): said.Message {
    return new said.Message('webauthn.kind.android_apps', "the Android apps are none, or one is not a package name with its signing certificates' SHA-256, or is given twice");
}

/**
 * An origin is the address of a site: its scheme, host and port.
 *
 * `webauthn.kind.origins`
 */
export function kindOrigins(): said.Message {
    return new said.Message('webauthn.kind.origins', "the origins are none, or one is not an https origin, http on localhost or an Android app's, or is given twice");
}

/**
 * An origin is the address of a site: its scheme, host and port. The top origin is that of the page a frame is in.
 *
 * `webauthn.kind.top_origins`
 */
export function kindTopOrigins(): said.Message {
    return new said.Message('webauthn.kind.top_origins', 'a top origin is not an https origin or http on localhost, or is given twice');
}

/**
 * An algorithm is a way to sign.
 *
 * `webauthn.kind.algorithms`
 */
export function kindAlgorithms(): said.Message {
    return new said.Message('webauthn.kind.algorithms', 'the algorithms are none, or one is given twice or is not one a passkey signs with here');
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey. A format is the way an attestation is written, such as packed; none and compound are the names of two.
 *
 * `webauthn.kind.formats`
 */
export function kindFormats(): said.Message {
    return new said.Message('webauthn.kind.formats', 'the formats are none but compound, or one is given twice or is not an attestation format read here');
}

/**
 * A root is a certificate that is trusted for itself, and a chain leads to it from another. A format is the way an attestation is written, such as packed; none and compound are the names of two.
 *
 * `webauthn.kind.roots`
 */
export function kindRoots(): said.Message {
    return new said.Message('webauthn.kind.roots', 'a root is not a certificate or is given twice, is given for a format not allowed or with no chain, or a format of chains alone has none');
}

/**
 * The status list is Google's, of the keys of Android phones that are no longer trusted; android-key is the name of a format.
 *
 * `webauthn.kind.status_list`
 */
export function kindStatusList(): said.Message {
    return new said.Message('webauthn.kind.status_list', 'the status list is not an object of entries named by serial numbers, or is given where android-key is not allowed');
}

/**
 * The models are those of authenticators; none is the name of a format, and a chain leads from one certificate to a trusted one, its root.
 *
 * `webauthn.kind.models`
 */
export function kindModels(): said.Message {
    return new said.Message('webauthn.kind.models', 'the models are not a list as one is kept, are none, or are given beside roots, the format none or unrooted chains');
}

/**
 * A challenge is a random text a passkey has to sign, and is good for a while.
 *
 * `webauthn.kind.lifetime`
 */
export function kindLifetime(): said.Message {
    return new said.Message('webauthn.kind.lifetime', 'a challenge stands for 30 seconds at the least and 10 minutes at most');
}

/**
 * The handle is the number the application knows the user by.
 *
 * `webauthn.kind.user`
 */
export function kindUser(): said.Message {
    return new said.Message('webauthn.kind.user', "a name is empty or longer than 1024 bytes, or the user's handle is not 1 to 64 bytes");
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it. It can be for the passkeys that are listed alone.
 *
 * `webauthn.kind.listed`
 */
export function kindListed(): said.Message {
    return new said.Message('webauthn.kind.listed', 'more than 64 passkeys are listed');
}

/**
 * The host is the machine or the platform the application runs on.
 *
 * `webauthn.kind.random`
 */
export function kindRandom(): said.Message {
    return new said.Message('webauthn.kind.random', 'the host gave no random bytes for the challenge');
}

/**
 * The record is what the application keeps of a passkey.
 *
 * `webauthn.kind.record`
 */
export function kindRecord(): said.Message {
    return new said.Message('webauthn.kind.record', "the passkey's stored record cannot be read");
}

/**
 * The App Attest of Apple shows that a key belongs to an app.
 *
 * `webauthn.kind.app_key`
 */
export function kindAppKey(): said.Message {
    return new said.Message('webauthn.kind.app_key', "the app's stored key cannot be read");
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it.
 *
 * `webauthn.kind.response`
 */
export function kindResponse(): said.Message {
    return new said.Message('webauthn.kind.response', "the response is not the JSON of a passkey's response to this ceremony");
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it.
 *
 * `webauthn.kind.ceremony`
 */
export function kindCeremony(): said.Message {
    return new said.Message('webauthn.kind.ceremony', 'the pending ceremony cannot be read, or is of the other ceremony');
}

/**
 * A challenge is a random text a passkey has to sign, and is good for a while.
 *
 * `webauthn.kind.expired`
 */
export function kindExpired(): said.Message {
    return new said.Message('webauthn.kind.expired', 'the challenge was issued longer ago than it stands for, or ahead of the time it is checked at');
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it.
 *
 * `webauthn.kind.not_allowed`
 */
export function kindNotAllowed(): said.Message {
    return new said.Message('webauthn.kind.not_allowed', 'the passkey is not one this ceremony allowed');
}

/**
 * The handle is the number the application knows the user by.
 *
 * `webauthn.kind.user_handle`
 */
export function kindUserHandle(): said.Message {
    return new said.Message('webauthn.kind.user_handle', "the user handle is missing, or is not the passkey's user's");
}

/**
 * The client data is what the browser writes of a ceremony, for the passkey to sign.
 *
 * `webauthn.kind.client_data`
 */
export function kindClientData(): said.Message {
    return new said.Message('webauthn.kind.client_data', 'the client data is not a JSON object with each member of its type');
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it.
 *
 * `webauthn.kind.type`
 */
export function kindType(): said.Message {
    return new said.Message('webauthn.kind.type', 'the client data is of another ceremony');
}

/**
 * A challenge is a random text a passkey has to sign.
 *
 * `webauthn.kind.challenge`
 */
export function kindChallenge(): said.Message {
    return new said.Message('webauthn.kind.challenge', "the client data's challenge is not the ceremony's");
}

/**
 * An origin is the address of a site: its scheme, host and port.
 *
 * `webauthn.kind.origin`
 */
export function kindOrigin(): said.Message {
    return new said.Message('webauthn.kind.origin', 'the page or the app is not one of the configured origins');
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it. A frame is a page within another page.
 *
 * `webauthn.kind.cross_origin`
 */
export function kindCrossOrigin(): said.Message {
    return new said.Message('webauthn.kind.cross_origin', 'the ceremony ran in a frame of another origin');
}

/**
 * A frame is a page within another page.
 *
 * `webauthn.kind.top_origin`
 */
export function kindTopOrigin(): said.Message {
    return new said.Message('webauthn.kind.top_origin', 'the page the frame ran in is not one of the configured top origins');
}

/**
 * CBOR is the name of a binary format; the three names are those of its members and stay as they are.
 *
 * `webauthn.kind.attestation_object`
 */
export function kindAttestationObject(): said.Message {
    return new said.Message('webauthn.kind.attestation_object', 'the attestation object is not a CBOR map of fmt, attStmt and authData alone');
}

/**
 * The App Attest of Apple shows that a key belongs to an app. CBOR is the name of a binary format; the two names are those of its members and stay as they are.
 *
 * `webauthn.kind.assertion`
 */
export function kindAssertion(): said.Message {
    return new said.Message('webauthn.kind.assertion', 'the assertion is not a CBOR map of signature and authenticatorData alone');
}

/**
 * An authenticator is what makes and keeps a passkey, such as a phone or a security key.
 *
 * `webauthn.kind.authenticator_data`
 */
export function kindAuthenticatorData(): said.Message {
    return new said.Message('webauthn.kind.authenticator_data', 'the authenticator data is not written as its flags say');
}

/**
 * The relying party is the site or the application people sign in at.
 *
 * `webauthn.kind.rp_id_hash`
 */
export function kindRpIdHash(): said.Message {
    return new said.Message('webauthn.kind.rp_id_hash', 'the authenticator data is for another relying party');
}

/**
 * An authenticator is what makes and keeps a passkey, such as a phone or a security key. It asks for a touch, say.
 *
 * `webauthn.kind.user_present`
 */
export function kindUserPresent(): said.Message {
    return new said.Message('webauthn.kind.user_present', 'the authenticator did not see the user present');
}

/**
 * An authenticator is what makes and keeps a passkey, such as a phone or a security key. It asks for a PIN or a fingerprint, say.
 *
 * `webauthn.kind.user_verified`
 */
export function kindUserVerified(): said.Message {
    return new said.Message('webauthn.kind.user_verified', 'the authenticator did not verify the user');
}

/**
 * A passkey can be kept on one device alone, or be backed up to an account.
 *
 * `webauthn.kind.backup_state`
 */
export function kindBackupState(): said.Message {
    return new said.Message('webauthn.kind.backup_state', 'the passkey says it is backed up and cannot be');
}

/**
 * A passkey can be kept on one device alone, or be backed up to an account.
 *
 * `webauthn.kind.backup_eligible`
 */
export function kindBackupEligible(): said.Message {
    return new said.Message('webauthn.kind.backup_eligible', 'the passkey can be backed up where that is refused, or says otherwise of it than it did');
}

/**
 * The response is what the browser handed back.
 *
 * `webauthn.kind.id`
 */
export function kindId(): said.Message {
    return new said.Message('webauthn.kind.id', "the passkey's id is longer than 1023 bytes or not the one the response names");
}

/**
 * The relying party is the site or the application people sign in at. An algorithm is a way to sign.
 *
 * `webauthn.kind.algorithm`
 */
export function kindAlgorithm(): said.Message {
    return new said.Message('webauthn.kind.algorithm', "the passkey's algorithm is not one the relying party takes");
}

/**
 * A short key can be guessed.
 *
 * `webauthn.kind.public_key`
 */
export function kindPublicKey(): said.Message {
    return new said.Message('webauthn.kind.public_key', "the passkey's public key cannot be read or is too short to trust");
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.unsupported_format`
 */
export function kindUnsupportedFormat(): said.Message {
    return new said.Message('webauthn.kind.unsupported_format', "the attestation's format is not one read here");
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey. The relying party is the site or the application people sign in at.
 *
 * `webauthn.kind.format_not_allowed`
 */
export function kindFormatNotAllowed(): said.Message {
    return new said.Message('webauthn.kind.format_not_allowed', "the attestation's format is not one the relying party allows");
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.attestation_statement`
 */
export function kindAttestationStatement(): said.Message {
    return new said.Message('webauthn.kind.attestation_statement', 'the attestation statement is not written as its format writes one');
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.certificate`
 */
export function kindCertificate(): said.Message {
    return new said.Message('webauthn.kind.certificate', 'a certificate of the attestation cannot be read');
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.attestation_certificate`
 */
export function kindAttestationCertificate(): said.Message {
    return new said.Message('webauthn.kind.attestation_certificate', "the attestation's certificate is not what its format requires");
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.aaguid`
 */
export function kindAaguid(): said.Message {
    return new said.Message('webauthn.kind.aaguid', "the attestation's certificate names another model than the authenticator data");
}

/**
 * The App Attest of Apple shows that a key belongs to an app. An environment is one for development or for production.
 *
 * `webauthn.kind.environment`
 */
export function kindEnvironment(): said.Message {
    return new said.Message('webauthn.kind.environment', "the app's key is of an App Attest environment not taken");
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey. An algorithm is a way to sign.
 *
 * `webauthn.kind.attestation_algorithm`
 */
export function kindAttestationAlgorithm(): said.Message {
    return new said.Message('webauthn.kind.attestation_algorithm', "the attestation statement's algorithm is not the passkey's, its key's or its format's");
}

/**
 * A TPM is a chip that keeps keys.
 *
 * `webauthn.kind.pub_area`
 */
export function kindPubArea(): said.Message {
    return new said.Message('webauthn.kind.pub_area', "the TPM's description of the key cannot be read");
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.attested_key`
 */
export function kindAttestedKey(): said.Message {
    return new said.Message('webauthn.kind.attested_key', "the key the attestation vouches for is not the passkey's");
}

/**
 * The App Attest of Apple shows that a key belongs to an app.
 *
 * `webauthn.kind.key_id`
 */
export function kindKeyId(): said.Message {
    return new said.Message('webauthn.kind.key_id', 'the key Apple certified is not the one the app named');
}

/**
 * A TPM is a chip that keeps keys. A ceremony is one registration of a passkey, or one sign-in with it.
 *
 * `webauthn.kind.cert_info`
 */
export function kindCertInfo(): said.Message {
    return new said.Message('webauthn.kind.cert_info', 'what the TPM signed is not of this key and this ceremony');
}

/**
 * A ceremony is one registration of a passkey, or one sign-in with it.
 *
 * `webauthn.kind.nonce`
 */
export function kindNonce(): said.Message {
    return new said.Message('webauthn.kind.nonce', 'the certificate Apple made for the passkey is of another ceremony');
}

/**
 * The key was made on an Android phone, which describes how it keeps it. A challenge is a random text the key has to be made for.
 *
 * `webauthn.kind.key_description`
 */
export function kindKeyDescription(): said.Message {
    return new said.Message('webauthn.kind.key_description', "the Android key's description is unreadable, of another challenge, or of a key not made as it must be");
}

/**
 * The key was made on an Android phone, which describes how it keeps it. A key in software can be copied.
 *
 * `webauthn.kind.software`
 */
export function kindSoftware(): said.Message {
    return new said.Message('webauthn.kind.software', 'the Android key is kept in software');
}

/**
 * The key was made on an Android phone, which describes how it keeps it.
 *
 * `webauthn.kind.security_level`
 */
export function kindSecurityLevel(): said.Message {
    return new said.Message('webauthn.kind.security_level', 'the Android key is kept below the security level taken');
}

/**
 * The key was made on an Android phone, which describes how it keeps it. A phone that is unlocked can run any system.
 *
 * `webauthn.kind.root_of_trust`
 */
export function kindRootOfTrust(): said.Message {
    return new said.Message('webauthn.kind.root_of_trust', "the Android key's phone is unlocked or did not boot verified");
}

/**
 * The key was made on an Android phone, which describes how it keeps it.
 *
 * `webauthn.kind.android_app`
 */
export function kindAndroidApp(): said.Message {
    return new said.Message('webauthn.kind.android_app', 'the Android key was made for no app taken');
}

/**
 * An attestation is what the maker of an authenticator signs to say which model made a passkey.
 *
 * `webauthn.kind.attestation_signature`
 */
export function kindAttestationSignature(): said.Message {
    return new said.Message('webauthn.kind.attestation_signature', "the attestation's signature does not hold");
}

/**
 * The key was made on an Android phone, which describes how it keeps it. Google lists the certificates that are no longer trusted.
 *
 * `webauthn.kind.revoked`
 */
export function kindRevoked(): said.Message {
    return new said.Message('webauthn.kind.revoked', "a certificate of the Android key's chain is one Google's status list names");
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It names the day its next issue is due.
 *
 * `webauthn.kind.models_expired`
 */
export function kindModelsExpired(): said.Message {
    return new said.Message('webauthn.kind.models_expired', 'the metadata the models were read from is overdue');
}

/**
 * An authenticator is what makes and keeps a passkey, such as a phone or a security key. The relying party is the site or the application people sign in at.
 *
 * `webauthn.kind.model`
 */
export function kindModel(): said.Message {
    return new said.Message('webauthn.kind.model', "the authenticator's model is not one the relying party takes");
}

/**
 * An authenticator is what makes and keeps a passkey, such as a phone or a security key. A model can be reported as revoked or as compromised.
 *
 * `webauthn.kind.model_status`
 */
export function kindModelStatus(): said.Message {
    return new said.Message('webauthn.kind.model_status', "the authenticator's model was reported as one refused");
}

/**
 * A chain leads from one certificate to the one that signed it, and so on.
 *
 * `webauthn.kind.chain`
 */
export function kindChain(): said.Message {
    return new said.Message('webauthn.kind.chain', "the attestation's certificates are not a chain");
}

/**
 * A chain leads from one certificate to the one that signed it, up to a root, which is trusted for itself.
 *
 * `webauthn.kind.no_root`
 */
export function kindNoRoot(): said.Message {
    return new said.Message('webauthn.kind.no_root', "the attestation's chain reaches none of the relying party's roots");
}

/**
 * A key checks the signature a passkey made.
 *
 * `webauthn.kind.signature`
 */
export function kindSignature(): said.Message {
    return new said.Message('webauthn.kind.signature', 'the signature does not hold');
}

/**
 * The counter goes up at each signature, so a copy of a passkey is seen.
 *
 * `webauthn.kind.counter`
 */
export function kindCounter(): said.Message {
    return new said.Message('webauthn.kind.counter', 'the signature counter did not go up, or an attested key has signed before');
}

/**
 * The verifier is the part of the program that checks signatures.
 *
 * `webauthn.kind.unverifiable`
 */
export function kindUnverifiable(): said.Message {
    return new said.Message('webauthn.kind.unverifiable', 'the verifier would not check the signature');
}

/**
 * What is one of the messages under `kind` or `metadata`. The reason is a message of its own, which says why a key or a certificate is refused.
 *
 * `webauthn.because`
 */
export function because(what: said.Message, reason: said.Message): said.Message {
    return new said.Message('webauthn.because', `${what.english}: ${reason.english}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('reason', said.nested(reason.said)),
    ]);
}

/**
 * What is one of the messages under `metadata`. The reason is the words of the HTTP client that asked, in English.
 *
 * `webauthn.because_unanswered`
 */
export function becauseUnanswered(what: said.Message, reason: string): said.Message {
    return new said.Message('webauthn.because_unanswered', `${what.english}: ${reason}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('reason', said.text(reason)),
    ]);
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.unanswered`
 */
export function metadataUnanswered(): said.Message {
    return new said.Message('webauthn.metadata.unanswered', 'the metadata service did not answer');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. A status is the number of an HTTP answer.
 *
 * `webauthn.metadata.answered`
 */
export function metadataAnswered(): said.Message {
    return new said.Message('webauthn.metadata.answered', 'the metadata service answered with a status that is no metadata');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.too_long`
 */
export function metadataTooLong(): said.Message {
    return new said.Message('webauthn.metadata.too_long', 'the metadata is longer than is read');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. JWS is the name of a form of signed text.
 *
 * `webauthn.metadata.unreadable`
 */
export function metadataUnreadable(): said.Message {
    return new said.Message('webauthn.metadata.unreadable', 'the metadata is not a JWS with the certificates of its key');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. An algorithm is a way to sign.
 *
 * `webauthn.metadata.algorithm`
 */
export function metadataAlgorithm(): said.Message {
    return new said.Message('webauthn.metadata.algorithm', 'the metadata is signed under an algorithm that is not taken');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.chain`
 */
export function metadataChain(): said.Message {
    return new said.Message('webauthn.metadata.chain', "the metadata's certificates are not taken");
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.signature`
 */
export function metadataSignature(): said.Message {
    return new said.Message('webauthn.metadata.signature', "the metadata's signature does not hold");
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.signer`
 */
export function metadataSigner(): said.Message {
    return new said.Message('webauthn.metadata.signer', 'the metadata is signed by another than the metadata service');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.contents`
 */
export function metadataContents(): said.Message {
    return new said.Message('webauthn.metadata.contents', 'what the metadata says is not written as FIDO writes it');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
 *
 * `webauthn.metadata.older`
 */
export function metadataOlder(): said.Message {
    return new said.Message('webauthn.metadata.older', 'the metadata is older than the metadata held');
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It names the day its next issue is due.
 *
 * `webauthn.metadata.expired`
 */
export function metadataExpired(): said.Message {
    return new said.Message('webauthn.metadata.expired', "the metadata's next issue is overdue");
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It follows one of the messages under `metadata`. The answer was longer than this many bytes.
 *
 * `webauthn.part.limit`
 */
export function partLimit(what: said.Message, most: number | bigint): said.Message {
    const given = [
        said.publicly('what', said.nested(what.said)),
        said.publicly('most', said.whole(most)),
    ];
    if (String(most) === '1') {
        return new said.Message('webauthn.part.limit', `${what.english}, which is ${most} byte`, given);
    }
    return new said.Message('webauthn.part.limit', `${what.english}, which is ${most} bytes`, given);
}

/**
 * The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. It follows one of the messages under `metadata`. The status is the number of an HTTP answer, such as 404.
 *
 * `webauthn.part.status`
 */
export function partStatus(what: said.Message, status: number | bigint): said.Message {
    return new said.Message('webauthn.part.status', `${what.english} (${status})`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('status', said.whole(status)),
    ]);
}
