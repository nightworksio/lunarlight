//! The kinds of record this crate keeps, each the part of a key after the
//! application's prefix: named in one place, as what sweeps them has to know
//! each, and leaves alone what it does not know.

/// A session, under the hash of its id.
pub(crate) const SESSION: &str = "session";

/// The number a subject's sessions are begun under.
pub(crate) const EPOCH: &str = "session-epoch";

/// An account's second factor.
pub(crate) const FACTOR: &str = "second-factor";

/// An authenticator app that waits for its first code.
pub(crate) const ENROLMENT: &str = "second-factor-enrolment";

/// A sign-in that waits for its second factor.
pub(crate) const HALF: &str = "half-sign-in";

/// A link that resets a password.
pub(crate) const RESET: &str = "password-reset";

/// A link that verifies an address.
pub(crate) const VERIFY: &str = "address-verify";

/// A link that signs in.
pub(crate) const LINK: &str = "magic-link";

/// A sign-in that waits for a provider.
pub(crate) const PROVIDER: &str = "sign-in";

/// A device's sign-in.
pub(crate) const DEVICE: &str = "device";

/// A passkey's ceremony.
pub(crate) const PASSKEY: &str = "passkey";

/// An access key, under its own hash.
pub(crate) const KEY: &str = "access-key";

/// An access key's place in its holder's list.
pub(crate) const KEY_OF: &str = "access-key-of";

/// What an address, an account or a client is counted by.
pub(crate) const LIMIT: &str = "limit";
