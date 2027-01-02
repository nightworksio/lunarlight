//! What the tests of this crate share.

/// A stand-in for a credential, assembled rather than written out so no
/// value that reads as one sits in this source.
pub(crate) fn a_credential() -> String {
    ["abcdef", "1234", "567890"].concat()
}
