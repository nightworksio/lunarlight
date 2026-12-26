//! `lunarlight_idna` reads any text as a domain name without stopping the
//! process, and what it writes reads again as itself.
//!
//! The first byte sets the options of UTS #46 and the second the rules a
//! host name is held to; the rest is the name. A name written in ASCII is
//! ASCII, reads again as the same ASCII and as the same Unicode where no
//! label of it is longer than is read, and is within the lengths DNS takes
//! where the options hold it to them. A name written in Unicode reads again
//! as itself where the processing is nontransitional, which maps nothing a
//! name it wrote holds. A text taken as a host name is within the grammar's
//! bounds, and one refused is refused at a byte of it. An A-label writes a
//! U-label past ASCII that is written back as the same Punycode, what
//! Punycode reads it writes again and reads as the same characters, and
//! what is put in Normalization Form C is in it.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_idna::host::{self, MOST_BYTES, MOST_LABEL_BYTES, Rules};
use lunarlight_idna::{
    ACE, MOST_LABEL_CHARACTERS, Options, a_label, is_nfc, nfc, punycode, to_ascii, to_unicode,
    u_label,
};

/// The most characters put in Normalization Form C or read as Punycode at
/// once: Punycode takes time that grows with the square of a label's
/// length, and a caller holds a stranger's label to a length first.
const MOST: usize = 256;

fuzz_target!(|data: &[u8]| {
    let Some((&[chosen, ruled], rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let options = Options::new()
        .with_check_hyphens(chosen & 1 != 0)
        .with_check_bidi(chosen & 2 == 0)
        .with_check_joiners(chosen & 4 == 0)
        .with_use_std3_ascii_rules(chosen & 8 != 0)
        .with_transitional_processing(chosen & 16 != 0)
        .with_verify_dns_length(chosen & 32 != 0);
    names(text, options);
    host_name(text, ruled);
    labels(text);
});

/// The name written in ASCII and in Unicode, and each read again.
fn names(text: &str, options: Options) {
    let unicode = to_unicode(text, options);
    match to_ascii(text, options) {
        Ok(ascii) => {
            assert!(ascii.is_ascii(), "{ascii:?}");
            // Punycode writes a label longer than it reads it, and a label
            // of more characters than are read is refused before it is.
            let read_again = ascii
                .split('.')
                .all(|label| label.len() <= MOST_LABEL_CHARACTERS);
            if read_again {
                assert_eq!(to_ascii(&ascii, options).as_ref(), Ok(&ascii));
                assert_eq!(to_unicode(&ascii, options), unicode);
            }
            if options.verify_dns_length() {
                let name = ascii.strip_suffix('.').unwrap_or(&ascii);
                assert!((1..=MOST_BYTES).contains(&name.len()), "{name:?}");
                for label in name.split('.') {
                    assert!((1..=MOST_LABEL_BYTES).contains(&label.len()), "{label:?}");
                }
            }
        }
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
        }
    }
    // A name that is not written in Unicode is not written in ASCII, which
    // is the same labels checked further.
    let Ok(unicode) = unicode else {
        assert!(to_ascii(text, options).is_err());
        return;
    };
    if !options.transitional_processing() {
        assert_eq!(to_unicode(&unicode, options).as_ref(), Ok(&unicode));
        assert_eq!(to_ascii(&unicode, options), to_ascii(text, options));
    }
}

/// The text held to the grammar of a host name, by the rules `ruled` sets.
fn host_name(text: &str, ruled: u8) {
    let mut rules = Rules::new();
    if ruled & 1 != 0 {
        rules = rules.rooted();
    }
    if ruled & 2 != 0 {
        rules = rules.wildcard();
    }
    assert_eq!(
        host::is_host_name(text),
        host::check(text, Rules::new()).is_ok()
    );
    match host::check(text, rules) {
        Ok(()) => {
            let name = if ruled & 1 != 0 {
                text.strip_suffix('.').unwrap_or(text)
            } else {
                text
            };
            assert!((1..=MOST_BYTES).contains(&name.len()));
            let last = name.rsplit('.').next().unwrap_or_default();
            assert!(!host::is_number(last), "{last:?}");
            for (place, label) in name.split('.').enumerate() {
                if ruled & 2 != 0 && place == 0 && label == "*" {
                    // A wildcard stands before at least one label.
                    assert!(name.len() > label.len());
                    continue;
                }
                assert!((1..=MOST_LABEL_BYTES).contains(&label.len()), "{label:?}");
                assert!(
                    label
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                );
                assert!(!label.starts_with('-') && !label.ends_with('-'));
            }
        }
        Err((fault, at)) => {
            let _ = fault.to_string();
            assert!(!fault.kind().is_empty());
            assert!(at <= text.len(), "{at}");
        }
    }
}

/// Each label of the text as an A-label and as Punycode, and the text put
/// in Normalization Form C.
fn labels(text: &str) {
    for label in text
        .split('.')
        .filter(|label| label.len() <= MOST_LABEL_BYTES)
    {
        let Some(written) = a_label(label) else {
            continue;
        };
        assert!(u_label(&written));
        assert!(written.iter().any(|character| !character.is_ascii()));
        let encoded = punycode::encode(&written).expect("a U-label is written in Punycode");
        assert_eq!(format!("{ACE}{encoded}"), label.to_ascii_lowercase());
    }

    if text.len() > MOST {
        return;
    }
    if let Some(read) = punycode::decode(text) {
        let written = punycode::encode(&read).expect("what Punycode read is written in it");
        assert!(written.is_ascii());
        assert_eq!(punycode::decode(&written), Some(read));
    }
    let characters: Vec<char> = text.chars().collect();
    let normal = nfc(&characters);
    assert!(is_nfc(&normal));
    assert_eq!(nfc(&normal), normal);
    assert_eq!(is_nfc(&characters), normal == characters);
}
