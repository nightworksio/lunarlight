//! How Deno KV refuses a versionstamp it could not have given.
//!
//! A versionstamp is asked about as the host gave it, whatever it looks like:
//! a host that stands in for Deno may give stamps of another form, and is
//! answered as Deno is. Deno itself gives ten bytes in hexadecimal, and a
//! check that names anything else is refused as the commit is made, with a
//! `TypeError` that says so. No key has such a versionstamp, so that refusal
//! is the answer that it is not held.

/// What Deno's `TypeError` says of a check it cannot read: `Invalid check`
/// in Deno 2, around what Deno 1 said alone, `invalid versionstamp`. The
/// key of a check is text in every part, which Deno always reads, so it is
/// the versionstamp that was refused.
const UNREAD_CHECK: [&str; 2] = ["Invalid check", "invalid versionstamp"];

/// Whether a `TypeError` that says `message` is Deno's refusal of a
/// versionstamp it could not have given.
pub(crate) fn never_given(message: &str) -> bool {
    UNREAD_CHECK.contains(&message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_check_deno_cannot_read_is_a_versionstamp_it_never_gave() {
        for (message, is) in [
            ("Invalid check", true),
            ("invalid versionstamp", true),
            ("Key too large for write (max 2048 bytes)", false),
            ("Value too large (max 65536 bytes)", false),
            ("invalid check", false),
            ("Invalid check: more", false),
            ("", false),
        ] {
            assert_eq!(never_given(message), is, "{message}");
        }
    }
}
