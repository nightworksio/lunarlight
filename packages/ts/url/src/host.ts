// A URL's host as the URL Standard reads one (section 3): a domain, an IPv4 or an IPv6 address, an
// opaque host or the empty host, as the Rust crate's `Host` reads it.

import { hexDigit, percentDecode } from '@nightworksio/lunarlight-encoding';
import { IdnaError, toAscii } from '@nightworksio/lunarlight-idna';
import { lossy, thrownAs } from '@nightworksio/lunarlight-shared';

import { UrlError } from './error.ts';
import { encoded } from './percent.ts';

/** What a URL's host is, as the crate's `Host` tells them apart. */
export type HostKind = 'domain' | 'ipv4' | 'ipv6' | 'opaque' | 'empty';

/**
 * A host, as a URL holds one: what it is, and its text as the URL writes it.
 *
 * Where a URL's scheme is special, its host is a domain or an address: its percent-escapes read,
 * mapped and checked as UTS #46 reads a name, written in ASCII and in lower case, and a name that
 * ends in a number read as an IPv4 address in any of the forms a browser takes, `0x7f.1` and
 * `2130706433` among them. Where it is not, its host is opaque: kept as written, a character
 * outside ASCII percent-encoded. A `file` URL's host may be empty, and so may that of a URL whose
 * scheme is not special. An IPv6 address is written in brackets, its longest run of zeros as `::`.
 */
export interface Host {
    readonly kind: HostKind;
    readonly text: string;
}

/** The empty host, as `file:///` and `sc://` have. */
export const EMPTY_HOST: Host = { kind: 'empty', text: '' };

/** What no host may hold (section 3.5). */
const FORBIDDEN_IN_HOST = /[\0\t\n\r #/:<>?@[\\\]^|]/u;

/** What no domain may hold: what no host may, a C0 control, `%` and DELETE. */
const FORBIDDEN_IN_DOMAIN = /[\x00-\x1f #%/:<>?@[\\\]^|\x7f]/u;

/** Text of ASCII alone. */
const ASCII = /^[\x00-\x7f]*$/u;

/**
 * The host of a special URL that `input` writes: a domain or an address, as the URL Standard's
 * host parser reads one where the scheme is special.
 *
 * @throws {UrlError} When `input` is empty, holds a character no domain holds, is no name UTS #46
 *   takes, or ends in a number and is no IPv4 address, or is in brackets and is no IPv6 address.
 */
export function parseHost(input: string): Host {
    return hostOf(input, false);
}

/**
 * The opaque host of a URL whose scheme is not special that `input` writes, or the IPv6 address
 * it writes in brackets.
 *
 * @throws {UrlError} When `input` holds a character no host holds, or is in brackets and is no
 *   IPv6 address.
 */
export function parseOpaqueHost(input: string): Host {
    return hostOf(input, true);
}

/** The URL Standard's host parser (section 3.5), with `opaque` where the scheme is not special. */
export function hostOf(input: string, opaque: boolean): Host {
    if (input.startsWith('[')) {
        const address = input.endsWith(']') ? ipv6(Array.from(input.slice(1, -1))) : undefined;
        if (address === undefined) {
            throw new UrlError('ipv6');
        }
        return { kind: 'ipv6', text: `[${ipv6Text(address)}]` };
    }
    if (opaque) {
        return opaqueHost(input);
    }
    if (input === '') {
        throw new UrlError('empty_host');
    }
    const ascii = domainToAscii(lossy(percentDecode(input)));
    if (endsInANumber(ascii)) {
        return { kind: 'ipv4', text: ipv4(ascii) };
    }
    return { kind: 'domain', text: ascii };
}

/**
 * The URL Standard's *domain to ASCII* where it is not strict (section 3.5): a name of ASCII alone
 * in lower case, and any other through UTS #46 as a browser reads it; then refused where it is
 * empty or holds a character no domain holds.
 */
function domainToAscii(domain: string): string {
    let ascii: string;
    if (ASCII.test(domain)) {
        ascii = domain.toLowerCase();
    } else {
        try {
            ascii = toAscii(domain);
        } catch (error) {
            // `toAscii` refuses a name by an `IdnaError` alone.
            throw new UrlError('domain', thrownAs(error, IdnaError));
        }
    }
    if (ascii === '') {
        throw new UrlError('empty_host');
    }
    if (FORBIDDEN_IN_DOMAIN.test(ascii)) {
        throw new UrlError('forbidden_code_point');
    }
    return ascii;
}

/** The URL Standard's opaque-host parser (section 3.5). */
function opaqueHost(input: string): Host {
    if (FORBIDDEN_IN_HOST.test(input)) {
        throw new UrlError('forbidden_code_point');
    }
    if (input === '') {
        return EMPTY_HOST;
    }
    let written = '';
    for (const character of input) {
        written += encoded(character, 'control');
    }
    return { kind: 'opaque', text: written };
}

/**
 * The URL Standard's *ends in a number* checker (section 3.5): whether the last label, the root's
 * empty one aside, is all digits or a number IPv4's parser reads. A name that is nothing but the
 * root's label ends in an empty one, which is no number.
 */
export function endsInANumber(domain: string): boolean {
    const bare = domain.endsWith('.') ? domain.slice(0, -1) : domain;
    const last = bare.slice(bare.lastIndexOf('.') + 1);
    return /^\d+$/u.test(last) || number(last) !== undefined;
}

/** The digits of the radixes an IPv4 number is written in, the case of a letter aside. */
const DIGITS = '0123456789abcdef';

/**
 * The URL Standard's IPv4 number parser (section 3.5): decimal, octal after a `0`, or hexadecimal
 * after `0x`. A number past 2^53 loses its last digits, but one so long could never be an
 * address's, and stays past every bound it is held to. A lone `0` is read as the octal number with
 * no digits after its `0`, which is the zero its decimal reading is.
 */
export function number(part: string): number | undefined {
    if (part === '') {
        return undefined;
    }
    let digits = part;
    let radix = 10;
    if (/^0x/iu.test(part)) {
        digits = part.slice(2);
        radix = 16;
    } else if (part.startsWith('0')) {
        digits = part.slice(1);
        radix = 8;
    }
    let value = 0;
    for (const character of digits) {
        const digit = DIGITS.indexOf(character.toLowerCase());
        if (digit < 0 || digit >= radix) {
            return undefined;
        }
        value = value * radix + digit;
    }
    return value;
}

/**
 * The URL Standard's IPv4 parser (section 3.5), the address written in dotted decimal: up to four
 * numbers parted by dots, the root's empty one aside, each but the last at most 255 and the last
 * filling the bytes the others leave. Where the root's label is all there is, no part is left,
 * which is no address.
 *
 * @throws {UrlError} `ipv4`, where `domain` is no address.
 */
function ipv4(domain: string): string {
    const parts = domain.split('.');
    if (parts.at(-1) === '') {
        parts.pop();
    }
    const numbers = parts.map(number);
    const last = numbers.pop();
    if (
        parts.length > 4 ||
        last === undefined ||
        numbers.some((each) => each === undefined || each > 255) ||
        last >= 256 ** (4 - numbers.length)
    ) {
        throw new UrlError('ipv4');
    }
    // The last number fills the bytes the others leave: of the four, the others take one each.
    const address = numbers.reduce<number>(
        (sum, each, at) => sum + Number(each) * 256 ** (3 - at),
        last,
    );
    return [24, 16, 8, 0].map((shift) => (address >>> shift) & 255).join('.');
}

/**
 * The URL Standard's IPv6 parser (section 3.5), over the characters `text` holds: eight groups of
 * up to four hex digits, a run of them written as `::` once, and the last two written as an IPv4
 * address in dotted decimal where it is.
 */
function ipv6(text: readonly string[]): number[] | undefined {
    const address = [0, 0, 0, 0, 0, 0, 0, 0];
    let piece = 0;
    let compress: number | undefined;
    let at = 0;
    if (text[0] === ':') {
        if (text[1] !== ':') {
            return undefined;
        }
        at = 2;
        piece = 1;
        compress = 1;
    }
    while (text[at] !== undefined) {
        if (piece === 8) {
            return undefined;
        }
        if (text[at] === ':') {
            if (compress !== undefined) {
                return undefined;
            }
            at += 1;
            piece += 1;
            compress = piece;
            continue;
        }
        let value = 0;
        let length = 0;
        for (
            let digit = hexDigit(text[at]?.codePointAt(0));
            length < 4 && digit !== undefined;
            digit = hexDigit(text[at]?.codePointAt(0))
        ) {
            value = value * 16 + digit;
            at += 1;
            length += 1;
        }
        const next = text[at];
        if (next === '.') {
            // The dotted part is read again from its first digit. Where there is none, or it would
            // fill past the eighth group, the dotted reader refuses it: it starts at a digit and
            // writes two groups.
            return dotted(text, at - length, address, piece, compress);
        }
        if (next === ':') {
            at += 1;
            if (text[at] === undefined) {
                return undefined;
            }
        } else if (next !== undefined) {
            return undefined;
        }
        address[piece] = value;
        piece += 1;
    }
    return finish(address, piece, compress);
}

/** Whether `character` is an ASCII digit. */
function digit(character: string | undefined): boolean {
    return character !== undefined && character >= '0' && character <= '9';
}

/**
 * The number from 0 to 255 that `text` writes in decimal at `start`, with no zero before it, and
 * where it ends, or nothing where there is none.
 */
function octetAt(
    text: readonly string[],
    start: number,
): { readonly value: number; readonly end: number } | undefined {
    let end = start;
    let value: number | undefined;
    while (digit(text[end])) {
        if (value === 0) {
            return undefined;
        }
        value = (value ?? 0) * 10 + Number(text[end]);
        if (value > 255) {
            return undefined;
        }
        end += 1;
    }
    return value === undefined ? undefined : { value, end };
}

/**
 * The last two groups of an IPv6 address written as an IPv4 address in dotted decimal, from `from`
 * of `text`, the groups before it `address` up to `first`, and the run written as `::` at
 * `compress` placed.
 */
function dotted(
    text: readonly string[],
    from: number,
    address: number[],
    first: number,
    compress: number | undefined,
): number[] | undefined {
    let at = from;
    let piece = first;
    let seen = 0;
    while (text[at] !== undefined) {
        // A fifth number is read and refused below, as four are all there may be.
        if (seen > 0) {
            if (text[at] !== '.') {
                return undefined;
            }
            at += 1;
        }
        const octet = octetAt(text, at);
        const slot = address[piece];
        if (octet === undefined || slot === undefined) {
            return undefined;
        }
        at = octet.end;
        address[piece] = slot * 0x100 + octet.value;
        seen += 1;
        if (seen === 2 || seen === 4) {
            piece += 1;
        }
    }
    return seen === 4 ? finish(address, piece, compress) : undefined;
}

/**
 * The groups `address` holds up to `piece`, the run written as `::` at `compress` moved to the
 * end, or none where there is no run and fewer than eight groups were written.
 */
function finish(
    address: number[],
    piece: number,
    compress: number | undefined,
): number[] | undefined {
    if (compress === undefined) {
        return piece === 8 ? address : undefined;
    }
    let swaps = piece - compress;
    for (let at = 7; at !== 0 && swaps > 0; at -= 1, swaps -= 1) {
        const other = compress + swaps - 1;
        const kept = Number(address[at]);
        address[at] = Number(address[other]);
        address[other] = kept;
    }
    return address;
}

/** Where the first longest run of two or more zeros of `groups` starts, where there is one. */
function longestZeros(groups: readonly number[]): number | undefined {
    let found: number | undefined;
    let longest = 1;
    for (let at = 0; at < groups.length;) {
        let run = 0;
        while (groups[at + run] === 0) {
            run += 1;
        }
        if (run > longest) {
            found = at;
            longest = run;
        }
        at += Math.max(run, 1);
    }
    return found;
}

/**
 * An IPv6 address as the URL Standard's serializer writes it (section 3.6): each group in
 * lower-case hex without leading zeros, the first longest run of two or more zero groups written
 * as `::`, and never an IPv4 address in dotted decimal.
 */
function ipv6Text(groups: readonly number[]): string {
    const compress = longestZeros(groups);
    let written = '';
    let ignoring = false;
    for (const [at, group] of groups.entries()) {
        if (ignoring && group === 0) {
            continue;
        }
        ignoring = false;
        if (compress === at) {
            written += at === 0 ? '::' : ':';
            ignoring = true;
            continue;
        }
        written += group.toString(16);
        if (at !== 7) {
            written += ':';
        }
    }
    return written;
}
