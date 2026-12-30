// `hostname` and `idn-hostname`: a host name as RFC 1123 writes it, its A-labels among them, and
// one in any script as IDNA2008 (RFC 5890 to 5893) writes it, as the Rust crate reads each. What a
// label holds is `idna`'s.

import { lower, points, punycode } from '@nightworksio/lunarlight-shared';
import { HostName, MOST_BYTES, MOST_LABEL_BYTES } from '@nightworksio/lunarlight-http';
import { ACE, aLabel, ascii, bidiDomain, uLabel } from '@nightworksio/lunarlight-idna';

/** What RFC 3490 reads as a dot between labels: `.`, the ideographic full stop and its forms. */
const DOTS = /[.。．｡]/u;

/**
 * `hostname`: RFC 1123's grammar (section 2.1), as `http`'s `HostName` reads it, without the
 * root's dot, each label that starts with `xn--` an A-label, and, where a label is written right to
 * left, every label held to RFC 5893's Bidi rule.
 */
export function hostname(text: string): boolean {
    if (!HostName.is(text) || text.endsWith('.')) {
        return false;
    }
    const labels: number[][] = [];
    for (const label of text.split('.')) {
        if (lower(label.slice(0, ACE.length)) === ACE) {
            const characters = aLabel(label);
            if (characters === undefined) {
                return false;
            }
            labels.push(characters);
        } else {
            labels.push(points(label));
        }
    }
    return bidiDomain(labels);
}

/**
 * `idn-hostname`: labels parted by a dot or a full stop RFC 3490 reads as one, each a U-label or
 * written in ASCII, and the whole a host name once each U-label is written as its A-label.
 */
export function idnHostname(text: string): boolean {
    // A label's A-label is at least as long as it is in characters, so a text of more characters
    // than a name holds is refused before any label is read, and reading one never takes more than
    // the few characters DNS takes.
    if (points(text).length > MOST_BYTES) {
        return false;
    }
    const written: string[] = [];
    for (const label of text.split(DOTS)) {
        if (ascii(label)) {
            written.push(label);
            continue;
        }
        const characters = points(label);
        if (!uLabel(characters)) {
            return false;
        }
        written.push(ACE + String(punycode(characters)));
    }
    return hostname(written.join('.'));
}

/**
 * The domain of a mailbox with SMTPUTF8 (RFC 6531, section 3.3): each label past ASCII a U-label
 * whose A-label DNS takes, and, where a label is written right to left, every label held to the
 * Bidi rule. Its ASCII labels are SMTP's, which the caller reads, as it holds the whole domain to
 * the 255 bytes SMTP takes before any label is read here.
 */
export function idnDomain(domain: string): boolean {
    const labels: number[][] = [];
    for (const label of domain.split('.')) {
        const characters = points(label);
        if (
            !ascii(label) &&
            (!uLabel(characters) ||
                ACE.length + String(punycode(characters)).length > MOST_LABEL_BYTES)
        ) {
            return false;
        }
        labels.push(characters);
    }
    return bidiDomain(labels);
}
