//! How Deno KV refuses a versionstamp it could not have given, and which it
//! would hold though it never gave it.
//!
//! A versionstamp is asked about as the host gave it, whatever it looks like:
//! a host that stands in for Deno may give stamps of another form, and is
//! answered as Deno is. Deno itself gives ten bytes in hexadecimal, and a
//! check that names anything else is refused as the commit is made, with a
//! `TypeError` that says so. No key has such a versionstamp, so that refusal
//! is the answer that it is not held.
//!
//! Deno writes those digits in lower case and reads a check's in either, so
//! it would hold `000000000000000A0000` where a key's versionstamp is
//! `000000000000000a0000`. Two versionstamps are the same only where their
//! text is, so a check in Deno's form with an upper-case digit is not held,
//! and is not asked about. A host that stands in for Deno with stamps of
//! twenty such digits does not have them held either.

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

/// Whether `stamp` is in Deno's form, twenty hexadecimal digits, with one in
/// upper case: Deno would hold it where a key's versionstamp is the same in
/// lower case, which is another text.
pub(crate) fn respelled(stamp: &str) -> bool {
    stamp.len() == 20
        && stamp.bytes().all(|byte| byte.is_ascii_hexdigit())
        && stamp.bytes().any(|byte| byte.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_deno_s_form_in_upper_case_is_respelled() {
        for (stamp, is) in [
            ("000000000000000A0000", true),
            ("ABCDEF0123456789ABCD", true),
            ("0000000000000000000F", true),
            ("000000000000000a0000", false),
            ("00000000000000000000", false),
            ("000000000000000A000", false),
            ("000000000000000A00000", false),
            ("000000000000000G0000", false),
            ("A", false),
            ("", false),
        ] {
            assert_eq!(respelled(stamp), is, "{stamp}");
        }
    }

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
