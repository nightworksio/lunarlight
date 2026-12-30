// The names a certificate is made out to beside its subject: its subject alternative names (RFC
// 5280, section 4.2.1.6), each by its kind, as the Rust crate's `x509::AlternativeName` reads them.

import { type Bytes, lossy } from '@nightworksio/lunarlight-shared';

import { OID, Reader, SEQUENCE, explicit, implicit, whole } from '../der.ts';
import { MOST_PARTS, Name } from '../x509.ts';
import { X509Error } from './errors.ts';
import { dotted } from './fields.ts';

/**
 * The most names a certificate is read to be made out to, and the most subtrees its name
 * constraints hold.
 */
export const MOST_NAMES = 1024;

/**
 * A name a certificate is made out to: a `GeneralName` of RFC 5280, of one of the nine kinds it
 * has.
 *
 * - `email`, `dns` and `uri`: a mailbox, a host's name as it is written, and a URI, each of at
 *   least one character, all of them visible in ASCII. A space or a control character in one is
 *   refused: a NUL inside a host's name has made one reader see `example.org` where another saw
 *   what followed it. A wildcard and whatever else is no host's name are the caller's to judge.
 * - `address`: an address's four or sixteen bytes.
 * - `directory`: a name of attributes.
 * - `registered`: an object identifier, as dotted decimal.
 * - `other`: a name of the type `oid`, whose value is one element of DER.
 * - `x400` and `edi_party`: the content of each, as it is written.
 */
export type AlternativeName =
    | { readonly kind: 'email' | 'dns' | 'uri' | 'registered'; readonly text: string }
    | { readonly kind: 'address'; readonly octets: Bytes }
    | { readonly kind: 'directory'; readonly name: Name }
    | { readonly kind: 'other'; readonly oid: string; readonly value: Bytes }
    | { readonly kind: 'x400' | 'edi_party'; readonly content: Bytes };

/**
 * The names `value` lists: the `GeneralNames` a subject alternative name extension holds, in the
 * order they are written. It throws an {@link X509Error} of `malformed` where it is not one
 * `SEQUENCE` of at least one element in DER, of `too_large` past {@link MOST_NAMES}, and of
 * `unreadable_name` where one of them is not a name written as its kind is: a name passed over in
 * silence is a name nobody was told of.
 */
export function alternativeNames(value: Bytes): AlternativeName[] {
    // A value that is no `SEQUENCE` is read as one of no names, which is refused.
    const names = new Reader(whole(value, SEQUENCE));
    const read: AlternativeName[] = [];
    while (!names.empty()) {
        if (read.length === MOST_NAMES) {
            throw new X509Error('too_large');
        }
        const element = names.any();
        if (element === undefined) {
            throw new X509Error('malformed');
        }
        const name = generalName(element.tag, element.content);
        if (name === undefined) {
            throw new X509Error('unreadable_name');
        }
        read.push(name);
    }
    if (read.length === 0) {
        throw new X509Error('malformed');
    }
    return read;
}

/**
 * The name of the tag `tag` around `content`. RFC 5280 tags each kind in place of its type's own
 * tag, but a `directoryName`, whose type is a `CHOICE` and which is tagged around.
 */
export function generalName(tag: number, content: Bytes): AlternativeName | undefined {
    switch (tag) {
        case explicit(0):
            return other(content);
        case implicit(1):
            return named('email', visible(content));
        case implicit(2):
            return named('dns', visible(content));
        case explicit(3):
            return { kind: 'x400', content: content.slice() };
        case explicit(4): {
            const name = directory(content);
            return name === undefined ? undefined : { kind: 'directory', name };
        }
        case explicit(5):
            return { kind: 'edi_party', content: content.slice() };
        case implicit(6):
            return named('uri', visible(content));
        case implicit(7):
            return content.length === 4 || content.length === 16
                ? { kind: 'address', octets: content.slice() }
                : undefined;
        case implicit(8):
            return named('registered', dotted(content));
        default:
            return undefined;
    }
}

/** The name of the kind `kind` whose text is `text`, where it was read. */
function named(
    kind: 'email' | 'dns' | 'uri' | 'registered',
    text: string | undefined,
): AlternativeName | undefined {
    return text === undefined ? undefined : { kind, text };
}

/** The `otherName` of the content `content`: a type, and `[0]` around one element. */
function other(content: Bytes): AlternativeName | undefined {
    const pair = new Reader(content);
    const oid = dotted(pair.element(OID));
    const value = pair.element(explicit(0));
    const held = new Reader(value);
    const one = held.any();
    return oid === undefined ||
        value === undefined ||
        one === undefined ||
        !held.empty() ||
        !pair.empty()
        ? undefined
        : { kind: 'other', oid, value: value.slice() };
}

/**
 * The text `content` writes in `IA5String`, where it is of at least one character and each is
 * visible.
 */
function visible(content: Bytes): string | undefined {
    // A byte past ASCII reads as a character that is not visible in it.
    const text = lossy(content);
    return /^[!-~]+$/.test(text) ? text : undefined;
}

/** The name `der` is whole, of at most {@link MOST_PARTS} attributes. */
export function directory(der: Bytes): Name | undefined {
    const content = whole(der, SEQUENCE);
    const name = content === undefined ? undefined : Name.read(der.slice(), content.slice());
    return name === undefined || name.attributes().length > MOST_PARTS ? undefined : name;
}
