//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The relying party is the site or the application people sign in at. A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.explained.unbuilt`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unbuilt() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.unbuilt", "The relying party was not built, so no ceremony can begin.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.explained.unbegun`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unbegun() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.unbegun", "No ceremony was begun, and nothing was handed to the browser.")
}

/// It follows that something the application keeps cannot be read.
///
/// `webauthn.explained.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.unread", "Nothing was checked.")
}

/// It is said to whoever runs the application.
///
/// `webauthn.explained.refused`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.refused", "The passkey was not taken: nothing was registered and nobody signed in. Show the person one refusal whatever the reason, and ask them to try again.")
}

/// It is said of every refusal an attacker may have caused.
///
/// `webauthn.explained.probed.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_probed_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.probed.what", "The passkey's answer did not hold.")
}

/// To probe is to send wrong answers to learn from the refusals.
///
/// `webauthn.explained.probed.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_probed_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.probed.todo", "Log the reason; tell the person only that it did not work, since a refusal that names its reason answers whoever probes it.")
}

/// The relying party is the site or the application people sign in at.
///
/// `webauthn.explained.configuration.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_configuration_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.configuration.what", "The configuration is not one a relying party is read from.")
}

/// The three names are those of its members and stay as they are.
///
/// `webauthn.explained.configuration.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_configuration_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.configuration.todo", "Write it as a JSON object with id, name and origins, and only the other names a configuration has.")
}

/// The relying party is the site or the application people sign in at.
///
/// `webauthn.explained.rp_id.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_rp_id_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.rp_id.what", "The relying party's id is not a domain.")
}

/// The example is a domain and stays as it is.
///
/// `webauthn.explained.rp_id.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_rp_id_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.rp_id.todo", "Give the domain the passkeys are for, in lower case, with no scheme, port or path: example.org.")
}

/// The App Attest of Apple shows that a key belongs to an app.
///
/// `webauthn.explained.app_id.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_app_id_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.app_id.what", "An App ID is not one App Attest names an app by.")
}

/// The example is an App ID and stays as it is.
///
/// `webauthn.explained.app_id.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_app_id_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.app_id.todo", "List each App ID once, as the app's Team ID, a dot and its bundle ID: ABCDE12345.com.example.app.")
}

/// The key was made on an Android phone, which describes how it keeps it.
///
/// `webauthn.explained.android_apps.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_android_apps_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.android_apps.what", "An Android app is not one a key attestation names an app by.")
}

/// SHA-256 is the name of a hash, and base64url the way it is written.
///
/// `webauthn.explained.android_apps.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_android_apps_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.android_apps.todo", "List each app once, by its package name and the SHA-256 of each certificate it is signed with, in base64url.")
}

/// An origin is the address of a site: its scheme, host and port.
///
/// `webauthn.explained.origins.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_origins_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.origins.what", "An origin is one no browser writes.")
}

/// An origin is the address of a site: its scheme, host and port. The names with a colon are how an origin begins and stay as they are.
///
/// `webauthn.explained.origins.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_origins_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.origins.todo", "List each origin once, as https://host with a port only where it is not 443, http://localhost while developing, or an Android app's android:apk-key-hash: origin.")
}

/// An origin is the address of a site: its scheme, host and port. The top origin is that of the page a frame is in.
///
/// `webauthn.explained.top_origins.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_top_origins_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.top_origins.what", "A top origin is one no browser writes.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it. A frame is a page within another page.
///
/// `webauthn.explained.top_origins.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_top_origins_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.top_origins.todo", "List each page a ceremony may be framed in once, as https://host.")
}

/// An algorithm is a way to sign.
///
/// `webauthn.explained.algorithms.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_algorithms_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.algorithms.what", "The algorithms are not ones a passkey signs with here.")
}

/// COSE numbers name ways to sign; ES512 and Ed448 are the names of two.
///
/// `webauthn.explained.algorithms.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_algorithms_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.algorithms.todo", "List COSE numbers once each, such as -8, -7 and -257; ES512 and Ed448 are not checked here.")
}

/// An attestation is what the maker of an authenticator signs to say which model made a passkey.
///
/// `webauthn.explained.formats.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_formats_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.formats.what", "The attestation formats are not ones read here.")
}

/// A format is the way an attestation is written, such as packed; none and compound are the names of two.
///
/// `webauthn.explained.formats.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_formats_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.formats.todo", "List each format once, such as none and packed, and compound only beside the formats its statements are in.")
}

/// A root is a certificate that is trusted for itself, and a chain leads to it from another.
///
/// `webauthn.explained.roots.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_roots_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.roots.what", "The roots are not ones an attestation's chain is checked to.")
}

/// DER and base64 are the ways a certificate is written. A format is the way an attestation is written, such as packed; none and compound are the names of two.
///
/// `webauthn.explained.roots.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_roots_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.roots.todo", "Give each format's roots once each, as certificates in DER in base64, only for the formats that are allowed and never for none or compound; and give roots for every format that vouches by a chain alone, or allow chains that reach none.")
}

/// The key was made on an Android phone, which describes how it keeps it. Google lists the certificates that are no longer trusted.
///
/// `webauthn.explained.status_list.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_status_list_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.status_list.what", "Google's status list is not one an Android key is checked against.")
}

/// The address is Google's; android-key is the name of a format.
///
/// `webauthn.explained.status_list.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_status_list_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.status_list.todo", "Hand over the JSON Google serves at https://android.googleapis.com/attestation/status, whole, and only where android-key is allowed.")
}

/// An authenticator is what makes and keeps a passkey, such as a phone or a security key.
///
/// `webauthn.explained.models.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_models_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.models.what", "The authenticator models are not ones an attestation is held to.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. A format is the way an attestation is written, such as packed; none and compound are the names of two. A chain leads from one certificate to a trusted one, its root.
///
/// `webauthn.explained.models.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_models_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.models.todo", "Hand over the list as it was read from the metadata or kept, with a model in it; list only formats that vouch by a chain, not none, and give no roots beside it and no leave for chains that reach none, since each model has its own roots.")
}

/// A challenge is a random text a passkey has to sign, and is good for a while.
///
/// `webauthn.explained.lifetime.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_lifetime_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.lifetime.what", "The challenge's lifetime is out of bounds.")
}

/// A challenge is a random text a passkey has to sign, and is good for a while.
///
/// `webauthn.explained.lifetime.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_lifetime_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.lifetime.todo", "Have a challenge stand between 30 seconds and 10 minutes; 5 minutes is usual.")
}

/// The handle is the number the application knows the user by.
///
/// `webauthn.explained.user.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_user_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.user.what", "The user's handle or a name is out of bounds.")
}

/// The address is one of mail. A handle must not tell who the user is.
///
/// `webauthn.explained.user.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_user_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.user.todo", "Give a handle of 1 to 64 random bytes, never a name or an address, and names of at most 1024 bytes.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it. It can be for the passkeys that are named alone.
///
/// `webauthn.explained.listed.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_listed_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.listed.what", "Too many passkeys are named.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it. It can be for the passkeys that are named alone.
///
/// `webauthn.explained.listed.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_listed_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.listed.todo", "Name at most 64 of the user's passkeys.")
}

/// A challenge is a random text a passkey has to sign.
///
/// `webauthn.explained.random.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_random_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.random.what", "No challenge could be drawn.")
}

/// The host is the machine or the platform the application runs on.
///
/// `webauthn.explained.random.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_random_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.random.todo", "Run where the host has a source of random bytes, and try again.")
}

/// The record is what the application keeps of a passkey.
///
/// `webauthn.explained.record.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_record_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.record.what", "A stored passkey's record cannot be read.")
}

/// The relying party is the site or the application people sign in at.
///
/// `webauthn.explained.record.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_record_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.record.todo", "Keep the record as the relying party wrote it, whole.")
}

/// The App Attest of Apple shows that a key belongs to an app.
///
/// `webauthn.explained.app_key.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_app_key_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.app_key.what", "An app's stored key cannot be read.")
}

/// The App Attest of Apple shows that a key belongs to an app. The assertion is a later text the key signs, and the counter goes up at each.
///
/// `webauthn.explained.app_key.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_app_key_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.app_key.todo", "Keep the key as its attestation answered it, written whole, and its counter as the last assertion left it.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.explained.ceremony.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_ceremony_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.ceremony.what", "The pending ceremony cannot be read, or is of the other ceremony.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it. To seal is to encrypt, so that nobody can change it.
///
/// `webauthn.explained.ceremony.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_ceremony_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.ceremony.todo", "Keep the ceremony as it was begun, sealed where the person could change it, and hand it back with the answer to it.")
}

/// The response is what the browser handed back.
///
/// `webauthn.explained.response.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_response_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.response.what", "The browser's answer is not a passkey's response.")
}

/// The name is that of a function in the browser and stays as it is.
///
/// `webauthn.explained.response.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_response_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.response.todo", "Send what PublicKeyCredential.toJSON() wrote, whole.")
}

/// A challenge is a random text a passkey has to sign, and is good for a while.
///
/// `webauthn.explained.expired.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_expired_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.expired.what", "The challenge is not good at this time.")
}

/// A ceremony is one registration of a passkey, or one sign-in with it.
///
/// `webauthn.explained.expired.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_expired_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.expired.todo", "Begin the ceremony again.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.models_expired.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_models_expired_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.models_expired.what", "The metadata of the authenticator models is overdue.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes. The relying party is the site or the application people sign in at.
///
/// `webauthn.explained.models_expired.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_models_expired_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.models_expired.todo", "Fetch the metadata again, and build the relying party with what it lists.")
}

/// A key checks the signature a passkey made.
///
/// `webauthn.explained.unverifiable.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unverifiable_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.unverifiable.what", "The signature could not be checked.")
}

/// The verifier is the part of the program that checks signatures. The relying party is the site or the application people sign in at.
///
/// `webauthn.explained.unverifiable.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unverifiable_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.unverifiable.todo", "Hand over a verifier that checks every algorithm the relying party takes.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.untaken`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_untaken() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.untaken", "No list of models was read from it, and the one held stands as it did.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.unanswered.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_unanswered_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.unanswered.what", "The metadata service did not answer.")
}

/// Here is the machine or the platform the application runs on.
///
/// `webauthn.explained.metadata.unanswered.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.unanswered.todo", "Check that it can be reached from here, then try again.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.answered.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_answered_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.answered.what", "The metadata service answered with no metadata.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.answered.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_answered_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.answered.todo", "Check the address metadata is fetched from, and try again later.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.too_long.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_too_long_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.too_long.what", "The metadata is longer than is read.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.too_long.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_too_long_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.too_long.todo", "Check that the address is the metadata service's, which answers with some ten megabytes.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.chain.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_chain_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.chain.what", "The certificates of the metadata are not taken.")
}

/// A root is a certificate that is trusted for itself; a revocation list names the certificates that no longer are.
///
/// `webauthn.explained.metadata.chain.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_chain_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.chain.todo", "Give the roots of the service that signs it, and see that the revocation lists of its authorities can be fetched.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.signer.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_signer_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.signer.what", "The metadata is signed by another than the metadata service.")
}

/// A certificate is made out to the name of whoever holds it.
///
/// `webauthn.explained.metadata.signer.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_signer_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.signer.todo", "Give the name the service's certificate is made out to, and fetch the metadata from that service.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.stale.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_stale_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.stale.what", "The metadata is not the newest there is.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.stale.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_stale_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.stale.todo", "Fetch it from the service itself rather than from a copy, and see that this machine's clock is right.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.unread.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_unread_what() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.unread.what", "The metadata cannot be read, or its signature does not hold.")
}

/// The metadata is a list of the models of authenticators, which the FIDO Alliance signs and publishes.
///
/// `webauthn.explained.metadata.unread.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_metadata_unread_todo() -> Sentence<'static> {
    Sentence::plain("webauthn.explained.metadata.unread.todo", "Fetch it again, whole, as the service serves it.")
}
