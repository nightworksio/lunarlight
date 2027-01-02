// `email` and `idn-email`: a mailbox as SMTP writes one (RFC 5321, section 4.1.2), and as
// SMTPUTF8 widens it to any script (RFC 6531), as the Rust crate reads each.
//
// The dot-atom of a local part and the characters past ASCII it may hold are the ident package's,
// which `mail` sends to and `prose` finds an address by, so that an address a form takes is one the
// mailer takes too: no character that hides or reorders text is one. The quoted form and the address
// literal are this format's own, as JSON Schema asks for them.

import { MOST_LABEL_BYTES } from '@nightworksio/lunarlight-http';
import { byteLength, lower } from '@nightworksio/lunarlight-shared';
import { ascii } from '@nightworksio/lunarlight-idna';
import { beyondAscii, dotAtom } from '@nightworksio/lunarlight-ident';

import { idnDomain } from './idna.ts';
import { ipv6 } from './ip.ts';

/** The most bytes of a local part and of a domain (RFC 5321, section 4.5.3.1). */
const MOST_LOCAL_BYTES = 64;
const MOST_DOMAIN_BYTES = 255;

/**
 * `Mailbox`: a local part, `@` and a domain or an address in brackets. With `international`, a
 * character past ASCII that hides nothing is taken in the local part, and a label of the domain
 * may be a U-label.
 */
export function email(text: string, international: boolean): boolean {
    if (!text.includes('@')) {
        return false;
    }
    const at = text.lastIndexOf('@');
    const local = text.slice(0, at);
    const domain = text.slice(at + 1);
    return (
        byteLength(local) <= MOST_LOCAL_BYTES &&
        byteLength(domain) <= MOST_DOMAIN_BYTES &&
        localPart(local, international) &&
        (literal(domain) || named(domain, international))
    );
}

/** `Local-part`: a `Dot-string` of atoms parted by dots, or a `Quoted-string`. */
function localPart(local: string, international: boolean): boolean {
    if (local.length >= 2 && local.startsWith('"') && local.endsWith('"')) {
        return quotedContent(local.slice(1, -1), international);
    }
    return dotAtom(local, international ? 'utf8' : 'ascii');
}

/**
 * What a `Quoted-string` holds: printable ASCII but `"` and `\`, a space, and a `\` before any of
 * them, and with SMTPUTF8 past ASCII what a dot-atom takes there.
 */
function quotedContent(quoted: string, international: boolean): boolean {
    // Whether the character before was a `\` that quotes this one.
    let quoting = false;
    for (const character of quoted) {
        const printable = /[ -~]/u.test(character);
        if (quoting) {
            quoting = false;
            if (!printable) {
                return false;
            }
        } else if (character === '\\') {
            quoting = true;
        } else if (character === '"' || !(printable || (international && beyondAscii(character)))) {
            return false;
        }
    }
    return !quoting;
}

/**
 * `address-literal`: an IPv4 address, or `IPv6:` and an IPv6 address, in brackets. An address
 * literal of another tag needs the tag registered with IANA, and none is.
 */
function literal(domain: string): boolean {
    if (!domain.startsWith('[') || !domain.endsWith(']')) {
        return false;
    }
    const inner = domain.slice(1, -1);
    if (lower(inner.slice(0, 5)) === 'ipv6:') {
        return ipv6(inner.slice(5));
    }
    return ipv4Literal(inner);
}

/**
 * `IPv4-address-literal`: four numbers of up to three digits each, from 0 to 255, parted by dots.
 * SMTP's grammar takes a zero before a digit.
 */
function ipv4Literal(text: string): boolean {
    const parts = text.split('.');
    return (
        parts.length === 4 && parts.every((part) => /^\d{1,3}$/u.test(part) && Number(part) <= 255)
    );
}

/**
 * `Domain`: labels parted by dots, each a letter or digit, then letters, digits and hyphens, ending
 * with a letter or digit, of at most 63 bytes; with SMTPUTF8, a U-label too, held to the Bidi rule
 * with the rest as `idn-hostname` holds a name.
 */
function named(domain: string, international: boolean): boolean {
    const labels = domain.split('.');
    const taken = labels.every(
        (label) =>
            !ascii(label) ||
            (label.length <= MOST_LABEL_BYTES &&
                /^[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?$/u.test(label)),
    );
    if (!taken) {
        return false;
    }
    return ascii(domain) || (international && idnDomain(domain));
}
