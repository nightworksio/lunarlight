//! What a versionstamp of Deno KV looks like.

use lunarlight_store::Versionstamp;

/// Whether `versionstamp` may be one of Deno's, which are ten bytes in hexadecimal.
///
/// Deno throws where another is checked, and no key has another, so the check that
/// holds one is answered without asking.
pub(crate) fn possible(versionstamp: &Versionstamp) -> bool {
    let hexadecimal = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    versionstamp.0.len() == 20 && versionstamp.0.bytes().all(hexadecimal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_versionstamp_is_ten_bytes_in_hexadecimal() {
        for (stamp, is) in [
            ("00000000000000010000", true),
            ("0123456789abcdef0000", true),
            ("0000000000000001000", false),
            ("000000000000000100000", false),
            ("0000000000000001000g", false),
            ("no versionstamp", false),
            ("", false),
        ] {
            assert_eq!(possible(&Versionstamp(stamp.to_owned())), is, "{stamp}");
        }
    }
}
