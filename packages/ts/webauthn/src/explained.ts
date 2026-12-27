// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The relying party is the site or the application people sign in at. A ceremony is one registration of a passkey, or one sign-in with it. */
export function explainedUnbuilt(): said.Sentence {
    return new said.Sentence('webauthn.explained.unbuilt', 'The relying party was not built, so no ceremony can begin.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. */
export function explainedUnbegun(): said.Sentence {
    return new said.Sentence('webauthn.explained.unbegun', 'No ceremony was begun, and nothing was handed to the browser.');
}

/** It follows that something the application keeps cannot be read. */
export function explainedUnread(): said.Sentence {
    return new said.Sentence('webauthn.explained.unread', 'Nothing was checked.');
}

/** It is said to whoever runs the application. */
export function explainedRefused(): said.Sentence {
    return new said.Sentence('webauthn.explained.refused', 'The passkey was not taken: nothing was registered and nobody signed in. Show the person one refusal whatever the reason, and ask them to try again.');
}

/** It is said of every refusal an attacker may have caused. */
export function explainedProbedWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.probed.what', "The passkey's answer did not hold.");
}

/** To probe is to send wrong answers to learn from the refusals. */
export function explainedProbedTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.probed.todo', 'Log the reason; tell the person only that it did not work, since a refusal that names its reason answers whoever probes it.');
}

/** The relying party is the site or the application people sign in at. */
export function explainedConfigurationWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.configuration.what', 'The configuration is not one a relying party is read from.');
}

/** The three names are those of its members and stay as they are. */
export function explainedConfigurationTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.configuration.todo', 'Write it as a JSON object with id, name and origins, and only the other names a configuration has.');
}

/** The relying party is the site or the application people sign in at. */
export function explainedRpIdWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.rp_id.what', "The relying party's id is not a domain.");
}

/** The example is a domain and stays as it is. */
export function explainedRpIdTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.rp_id.todo', 'Give the domain the passkeys are for, in lower case, with no scheme, port or path: example.org.');
}

/** The App Attest of Apple shows that a key belongs to an app. */
export function explainedAppIdWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.app_id.what', 'An App ID is not one App Attest names an app by.');
}

/** The example is an App ID and stays as it is. */
export function explainedAppIdTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.app_id.todo', "List each App ID once, as the app's Team ID, a dot and its bundle ID: ABCDE12345.com.example.app.");
}

/** The key was made on an Android phone, which describes how it keeps it. */
export function explainedAndroidAppsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.android_apps.what', 'An Android app is not one a key attestation names an app by.');
}

/** SHA-256 is the name of a hash, and base64url the way it is written. */
export function explainedAndroidAppsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.android_apps.todo', 'List each app once, by its package name and the SHA-256 of each certificate it is signed with, in base64url.');
}

/** An origin is the address of a site: its scheme, host and port. */
export function explainedOriginsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.origins.what', 'An origin is one no browser writes.');
}

/** An origin is the address of a site: its scheme, host and port. The names with a colon are how an origin begins and stay as they are. */
export function explainedOriginsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.origins.todo', "List each origin once, as https://host with a port only where it is not 443, http://localhost while developing, or an Android app's android:apk-key-hash: origin.");
}

/** An origin is the address of a site: its scheme, host and port. The top origin is that of the page a frame is in. */
export function explainedTopOriginsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.top_origins.what', 'A top origin is one no browser writes.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. A frame is a page within another page. */
export function explainedTopOriginsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.top_origins.todo', 'List each page a ceremony may be framed in once, as https://host.');
}

/** An algorithm is a way to sign. */
export function explainedAlgorithmsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.algorithms.what', 'The algorithms are not ones a passkey signs with here.');
}

/** COSE numbers name ways to sign; ES512 and Ed448 are the names of two. */
export function explainedAlgorithmsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.algorithms.todo', 'List COSE numbers once each, such as -8, -7 and -257; ES512 and Ed448 are not checked here.');
}

/** An attestation is what the maker of an authenticator signs to say which model made a passkey. */
export function explainedFormatsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.formats.what', 'The attestation formats are not ones read here.');
}

/** A format is the way an attestation is written, such as packed; none and compound are the names of two. */
export function explainedFormatsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.formats.todo', 'List each format once, such as none and packed, and compound only beside the formats its statements are in.');
}

/** A root is a certificate that is trusted for itself, and a chain leads to it from another. */
export function explainedRootsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.roots.what', "The roots are not ones an attestation's chain is checked to.");
}

/** DER and base64 are the ways a certificate is written. A format is the way an attestation is written, such as packed; none and compound are the names of two. */
export function explainedRootsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.roots.todo', "Give each format's roots once each, as certificates in DER in base64, only for the formats that are allowed and never for none or compound; and give roots for every format that vouches by a chain alone, or allow chains that reach none.");
}

/** The key was made on an Android phone, which describes how it keeps it. Google lists the certificates that are no longer trusted. */
export function explainedStatusListWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.status_list.what', "Google's status list is not one an Android key is checked against.");
}

/** The address is Google's; android-key is the name of a format. */
export function explainedStatusListTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.status_list.todo', 'Hand over the JSON Google serves at https://android.googleapis.com/attestation/status, whole, and only where android-key is allowed.');
}

/** An authenticator is what makes and keeps a passkey, such as a phone or a security key. */
export function explainedModelsWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.models.what', 'The authenticator models are not ones an attestation is held to.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. A format is the way an attestation is written, such as packed; none and compound are the names of two. A chain leads from one certificate to a trusted one, its root. */
export function explainedModelsTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.models.todo', 'Hand over the list as it was read from the metadata or kept, with a model in it; list only formats that vouch by a chain, not none, and give no roots beside it and no leave for chains that reach none, since each model has its own roots.');
}

/** A challenge is a random text a passkey has to sign, and is good for a while. */
export function explainedLifetimeWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.lifetime.what', "The challenge's lifetime is out of bounds.");
}

/** A challenge is a random text a passkey has to sign, and is good for a while. */
export function explainedLifetimeTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.lifetime.todo', 'Have a challenge stand between 30 seconds and 10 minutes; 5 minutes is usual.');
}

/** The handle is the number the application knows the user by. */
export function explainedUserWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.user.what', "The user's handle or a name is out of bounds.");
}

/** The address is one of mail. A handle must not tell who the user is. */
export function explainedUserTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.user.todo', 'Give a handle of 1 to 64 random bytes, never a name or an address, and names of at most 1024 bytes.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. It can be for the passkeys that are named alone. */
export function explainedListedWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.listed.what', 'Too many passkeys are named.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. It can be for the passkeys that are named alone. */
export function explainedListedTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.listed.todo', "Name at most 64 of the user's passkeys.");
}

/** A challenge is a random text a passkey has to sign. */
export function explainedRandomWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.random.what', 'No challenge could be drawn.');
}

/** The host is the machine or the platform the application runs on. */
export function explainedRandomTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.random.todo', 'Run where the host has a source of random bytes, and try again.');
}

/** The record is what the application keeps of a passkey. */
export function explainedRecordWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.record.what', "A stored passkey's record cannot be read.");
}

/** The relying party is the site or the application people sign in at. */
export function explainedRecordTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.record.todo', 'Keep the record as the relying party wrote it, whole.');
}

/** The App Attest of Apple shows that a key belongs to an app. */
export function explainedAppKeyWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.app_key.what', "An app's stored key cannot be read.");
}

/** The App Attest of Apple shows that a key belongs to an app. The assertion is a later text the key signs, and the counter goes up at each. */
export function explainedAppKeyTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.app_key.todo', 'Keep the key as its attestation answered it, written whole, and its counter as the last assertion left it.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. */
export function explainedCeremonyWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.ceremony.what', 'The pending ceremony cannot be read, or is of the other ceremony.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. To seal is to encrypt, so that nobody can change it. */
export function explainedCeremonyTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.ceremony.todo', 'Keep the ceremony as it was begun, sealed where the person could change it, and hand it back with the answer to it.');
}

/** The response is what the browser handed back. */
export function explainedResponseWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.response.what', "The browser's answer is not a passkey's response.");
}

/** The name is that of a function in the browser and stays as it is. */
export function explainedResponseTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.response.todo', 'Send what PublicKeyCredential.toJSON() wrote, whole.');
}

/** A challenge is a random text a passkey has to sign, and is good for a while. */
export function explainedExpiredWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.expired.what', 'The challenge is not good at this time.');
}

/** A ceremony is one registration of a passkey, or one sign-in with it. */
export function explainedExpiredTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.expired.todo', 'Begin the ceremony again.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedModelsExpiredWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.models_expired.what', 'The metadata of the authenticator models is overdue.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. The relying party is the site or the application people sign in at. */
export function explainedModelsExpiredTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.models_expired.todo', 'Fetch the metadata again, and build the relying party with what it lists.');
}

/** A key checks the signature a passkey made. */
export function explainedUnverifiableWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.unverifiable.what', 'The signature could not be checked.');
}

/** The verifier is the part of the program that checks signatures. The relying party is the site or the application people sign in at. */
export function explainedUnverifiableTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.unverifiable.todo', 'Hand over a verifier that checks every algorithm the relying party takes.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataUntaken(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.untaken', 'No list of models was read from it, and the one held stands as it did.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataUnansweredWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.unanswered.what', 'The metadata service did not answer.');
}

/** Here is the machine or the platform the application runs on. */
export function explainedMetadataUnansweredTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.unanswered.todo', 'Check that it can be reached from here, then try again.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataAnsweredWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.answered.what', 'The metadata service answered with no metadata.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataAnsweredTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.answered.todo', 'Check the address metadata is fetched from, and try again later.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataTooLongWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.too_long.what', 'The metadata is longer than is read.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataTooLongTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.too_long.todo', "Check that the address is the metadata service's, which answers with some ten megabytes.");
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataChainWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.chain.what', 'The certificates of the metadata are not taken.');
}

/** A root is a certificate that is trusted for itself; a revocation list names the certificates that no longer are. */
export function explainedMetadataChainTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.chain.todo', 'Give the roots of the service that signs it, and see that the revocation lists of its authorities can be fetched.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataSignerWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.signer.what', 'The metadata is signed by another than the metadata service.');
}

/** A certificate is made out to the name of whoever holds it. */
export function explainedMetadataSignerTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.signer.todo', "Give the name the service's certificate is made out to, and fetch the metadata from that service.");
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataStaleWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.stale.what', 'The metadata is not the newest there is.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataStaleTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.stale.todo', "Fetch it from the service itself rather than from a copy, and see that this machine's clock is right.");
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataUnreadWhat(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.unread.what', 'The metadata cannot be read, or its signature does not hold.');
}

/** The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. */
export function explainedMetadataUnreadTodo(): said.Sentence {
    return new said.Sentence('webauthn.explained.metadata.unread.todo', 'Fetch it again, whole, as the service serves it.');
}
