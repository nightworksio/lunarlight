//! `hostname` and `idn-hostname`: a host name as RFC 1123 writes it, its
//! A-labels among them, and one in any script as IDNA2008 (RFC 5890 to
//! 5893) writes it, each label read by `lunarlight-idna`.

use lunarlight_http::HostName;
use lunarlight_http::host::{MOST_BYTES, MOST_LABEL_BYTES};
use lunarlight_idna::{ACE, a_label, bidi_domain, punycode, u_label};

/// What RFC 3490 reads as a dot between labels besides `.` itself: the
/// ideographic full stop and its fullwidth and halfwidth forms.
const DOTS: [char; 4] = ['.', '\u{3002}', '\u{ff0e}', '\u{ff61}'];

/// `hostname`: RFC 1123's grammar (section 2.1), as `http`'s [`HostName`]
/// reads it, without the root's dot, each label that starts with `xn--` an
/// A-label, and, where a label is written right to left, every label held
/// to RFC 5893's Bidi rule.
pub(crate) fn hostname(text: &str) -> bool {
    let Ok(name) = HostName::new(text) else {
        return false;
    };
    if name.is_rooted() {
        return false;
    }
    let mut labels = Vec::new();
    for label in name.labels() {
        if label
            .get(..ACE.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(ACE))
        {
            match a_label(label) {
                Some(characters) => labels.push(characters),
                None => return false,
            }
        } else {
            labels.push(label.chars().collect());
        }
    }
    bidi_domain(&labels)
}

/// `idn-hostname`: labels parted by a dot or a full stop RFC 3490 reads as
/// one, each a U-label or written in ASCII, and the whole a host name once
/// each U-label is written as its A-label, within the lengths DNS takes.
///
/// A label's A-label is at least as long as it is in characters, so a text
/// of more characters than a name holds, or a label of more than a label
/// holds, is refused before any label is read, and reading one never takes
/// more than the few characters DNS takes.
pub(crate) fn idn_hostname(text: &str) -> bool {
    if text.chars().nth(MOST_BYTES).is_some() {
        return false;
    }
    let mut written = Vec::new();
    for label in text.split(DOTS) {
        if label.is_ascii() {
            written.push(label.to_owned());
            continue;
        }
        let characters: Vec<char> = label.chars().collect();
        if characters.get(MOST_LABEL_BYTES).is_some() || !u_label(&characters) {
            return false;
        }
        // A label no longer than DNS takes is written with no count past
        // `u32`, so Punycode writes it; were it not, `xn--` alone is no
        // A-label, and the name is refused.
        let encoded = punycode::encode(&characters).unwrap_or_default();
        written.push(format!("{ACE}{encoded}"));
    }
    hostname(&written.join("."))
}

/// The domain of a mailbox with SMTPUTF8 (RFC 6531, section 3.3): each
/// label past ASCII a U-label whose A-label DNS takes, and, where a label
/// is written right to left, every label held to the Bidi rule. Its ASCII
/// labels are SMTP's, which the caller reads.
pub(crate) fn idn_domain(domain: &str) -> bool {
    let mut labels = Vec::new();
    for label in domain.split('.') {
        let characters: Vec<char> = label.chars().collect();
        if !label.is_ascii() {
            // A label longer than DNS takes is refused before it is read.
            let encoded = (characters.len() <= MOST_LABEL_BYTES && u_label(&characters))
                .then(|| punycode::encode(&characters))
                .flatten();
            if encoded
                .is_none_or(|encoded| ACE.len().saturating_add(encoded.len()) > MOST_LABEL_BYTES)
            {
                return false;
            }
        }
        labels.push(characters);
    }
    bidi_domain(&labels)
}

#[cfg(test)]
mod tests;
