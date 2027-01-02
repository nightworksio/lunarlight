// A domain name as UTS #46 (Unicode IDNA Compatibility Processing, revision 35, at Unicode 17.0.0)
// reads it, as the Rust crate's `to_ascii` and `to_unicode` read it: mapped, normalised, each label
// checked, and written in ASCII or in Unicode. The mapping folds case and width and drops what is
// invisible, so that a name a person types reaches the name that was registered.

import { fromPoints, fromPunycode, points, punycode } from '@nightworksio/lunarlight-shared';

import { IdnaError } from './error.ts';
import { ACE, ascii, bidiDomain, joiners } from './label.ts';
import { nfc, normalized } from './normal.ts';
import { Tables } from './table.ts';

/**
 * The most characters a label may hold once it is mapped. Punycode puts each character in its
 * place among those before it, and the rule of a non-joiner reads the label each side of it, so
 * either takes time that grows with the square of the label's length: a label of more is refused
 * before it is read. DNS takes 63 bytes, and a label any reader meets is far below this.
 */
export const MOST_LABEL_CHARACTERS = 4096;

/** The most bytes DNS takes in a label, and in a name. */
const DNS_LABEL_BYTES = 63;
const DNS_NAME_BYTES = 253;

/** The dot that parts labels, and the hyphen, as code points. */
const DOT = 0x2e;
const HYPHEN = 0x2d;

/** The ASCII STD3 does not take in a label: all but letters in lower case, digits and the hyphen. */
const NOT_STD3 = /[^-0-9a-z\u0080-\u{10ffff}]/u;

/** What an A-label starts with, as code points. */
const ACE_POINTS: readonly number[] = points(ACE);

/**
 * The options of UTS #46 (section 4), each named as UTS #46 names it. {@link OPTIONS} are those a
 * browser reads a URL's host with, and {@link STRICT} adds the rules of hyphens, of STD3's
 * characters and of DNS's lengths.
 */
export interface Options {
    /**
     * Whether a label is refused that starts or ends with a hyphen, or holds two in its third and
     * fourth places. Where it is not, a label that starts with `xn--` once it is read is refused
     * instead.
     */
    readonly checkHyphens: boolean;
    /** Whether a name with a label written right to left holds every label to the Bidi rule. */
    readonly checkBidi: boolean;
    /** Whether each ZERO WIDTH JOINER and NON-JOINER is held to its rule (RFC 5892). */
    readonly checkJoiners: boolean;
    /** Whether a label's ASCII is held to STD3's: letters, digits and the hyphen. */
    readonly useStd3AsciiRules: boolean;
    /**
     * Whether the four characters IDNA2003 and IDNA2008 read apart, `ß`, final sigma and the two
     * joiners, are mapped as IDNA2003 mapped them, and the capital `ẞ` as `ß` is.
     */
    readonly transitionalProcessing: boolean;
    /**
     * Whether the name in ASCII is held to DNS's lengths: labels of 1 to 63 bytes, names to 253. The
     * dot of its root ends a name in a label of no byte, which is refused.
     */
    readonly verifyDnsLength: boolean;
}

/**
 * The options a browser reads a URL's host with, as the URL Standard's *domain to ASCII* does
 * where it is not strict, and the crate's `Options::new()`: the Bidi rule and the joiners' rules
 * checked, nontransitional, and no rule of hyphens, of STD3's characters or of DNS's lengths.
 */
export const OPTIONS: Options = {
    checkHyphens: false,
    checkBidi: true,
    checkJoiners: true,
    useStd3AsciiRules: false,
    transitionalProcessing: false,
    verifyDnsLength: false,
};

/** The options of a name held to every rule, the crate's `Options::strict()`. */
export const STRICT: Options = {
    ...OPTIONS,
    checkHyphens: true,
    useStd3AsciiRules: true,
    verifyDnsLength: true,
};

/**
 * `domain` written in ASCII as UTS #46's `ToASCII` writes it: mapped, normalised, each label
 * checked, and each that holds a character past ASCII written in Punycode after `xn--`.
 *
 * @throws {IdnaError} The first rule a label breaks, in the order UTS #46 checks them.
 */
export function toAscii(domain: string, options: Options = OPTIONS): string {
    const written = processed(domain, options).map((label) => {
        const text = fromPoints(label);
        if (ascii(text)) {
            return text;
        }
        // Punycode is at a loss past 2^32 alone, which no label of so few characters, each of them
        // below the last a name may hold, comes near.
        return `${ACE}${String(punycode(label))}`;
    });
    const name = written.join('.');
    if (options.verifyDnsLength && !dnsLength(name)) {
        throw new IdnaError('length');
    }
    return name;
}

/**
 * `domain` written in Unicode as UTS #46's `ToUnicode` writes it: mapped, normalised, each label
 * checked, and each A-label written as the label it writes.
 *
 * @throws {IdnaError} The first rule a label breaks, in the order UTS #46 checks them.
 */
export function toUnicode(domain: string, options: Options = OPTIONS): string {
    return processed(domain, options)
        .map((label) => fromPoints(label))
        .join('.');
}

/** What the mapping of UTS #46 (section 4, step 1) writes of each character of `domain`. */
function mappedOf(tables: Tables, domain: string, options: Options): number[] {
    const mapped: number[] = [];
    for (const character of domain) {
        // The mapping writes the capital `ẞ` as `ß`, which transitional processing writes as `ss`.
        const sharp = options.transitionalProcessing && character === '\u1e9e';
        const code = sharp ? 0xdf : Number(character.codePointAt(0));
        const status = tables.status(code);
        const target =
            status.kind === 'mapped' ||
            (status.kind === 'deviation' && options.transitionalProcessing)
                ? status.target
                : [code];
        if (status.kind !== 'ignored') {
            for (const each of target) {
                mapped.push(each);
            }
        }
    }
    return mapped;
}

/**
 * The labels of `domain` once UTS #46's processing (section 4) has mapped and normalised it, each
 * A-label read as the label it writes, and every label checked.
 */
function processed(domain: string, options: Options): number[][] {
    const tables = Tables.get();
    const mapped = mappedOf(tables, domain, options);
    const labels: number[][] = [];
    for (const label of parted(nfc(tables, mapped))) {
        if (label.length > MOST_LABEL_CHARACTERS) {
            throw new IdnaError('too_long');
        }
        if (!startsWithAce(label)) {
            check(tables, label, options);
            labels.push(label);
            continue;
        }
        const decoded = fromPunycode(fromPoints(label.slice(ACE_POINTS.length)));
        if (decoded === undefined || decoded.every((code) => code < 0x80)) {
            throw new IdnaError('punycode');
        }
        // Each character Punycode adds takes at least one of its digits, so what it writes is no
        // longer than the label, which was held to its most. It is checked as nontransitional,
        // whatever the processing: what it writes was registered as it is, a deviation among it.
        check(tables, decoded, options);
        labels.push(decoded);
    }
    // An empty label, which a name ending in its root's dot has, holds nothing the rule could
    // refuse.
    if (options.checkBidi && !bidiDomain(labels.filter((label) => label.length > 0))) {
        throw new IdnaError('bidi');
    }
    return labels;
}

/** `codes` parted at each dot, into one label more than it holds dots. */
function parted(codes: readonly number[]): number[][] {
    let label: number[] = [];
    const labels = [label];
    for (const code of codes) {
        if (code === DOT) {
            label = [];
            labels.push(label);
        } else {
            label.push(code);
        }
    }
    return labels;
}

/** Whether `label` starts with `xn--`. */
function startsWithAce(label: readonly number[]): boolean {
    return ACE_POINTS.every((code, at) => label[at] === code);
}

/**
 * UTS #46's validity criteria (section 4.1), but the Bidi rule, which reads the whole name. The
 * criterion that a label holds no `.` is met before: the name is parted at each, and Punycode adds
 * no ASCII to what it writes.
 *
 * @throws {IdnaError} The first criterion `label` does not meet.
 */
function check(tables: Tables, label: readonly number[], options: Options): void {
    if (!normalized(tables, label)) {
        throw new IdnaError('normalization');
    }
    const hyphens = options.checkHyphens
        ? (label[2] === HYPHEN && label[3] === HYPHEN) ||
          label[0] === HYPHEN ||
          label.at(-1) === HYPHEN
        : startsWithAce(label);
    if (hyphens) {
        throw new IdnaError('hyphen');
    }
    if (tables.marks.has(Number(label[0]))) {
        throw new IdnaError('mark');
    }
    for (const code of label) {
        // A deviation is valid only where processing is nontransitional, and transitional
        // processing has mapped each away before.
        const { kind } = tables.status(code);
        if (kind !== 'valid' && kind !== 'deviation') {
            throw new IdnaError('disallowed');
        }
        if (options.useStd3AsciiRules && NOT_STD3.test(String.fromCodePoint(code))) {
            throw new IdnaError('std3');
        }
    }
    if (options.checkJoiners && !joiners(tables, label)) {
        throw new IdnaError('joiner');
    }
}

/**
 * Whether a name written in ASCII is of the lengths DNS takes: at most 253 bytes, and each label
 * 1 to 63, the one after the dot of the root, which holds none, with them.
 */
function dnsLength(name: string): boolean {
    return (
        name.length <= DNS_NAME_BYTES &&
        name.split('.').every((label) => label.length >= 1 && label.length <= DNS_LABEL_BYTES)
    );
}

/**
 * Whether UTS #46 gives `name` back as it is written, read as a browser reads a URL's host, which
 * is the Rust crate's `to_ascii` by `Options::new()`: nontransitional, the Bidi rule and the
 * joiners' rules checked, and no rule of hyphens, of STD3's characters or of DNS's lengths.
 *
 * `name` is a host name as DNS writes it, in lower case and without the dot of its root: letters,
 * digits and hyphens in labels parted by dots. The mapping changes nothing of such a name, so what
 * is left of the reading is asked here: each label that starts with `xn--` writes, in Punycode, a
 * label UTS #46 takes and writes back the same, and the labels together meet the Bidi rule. A name
 * that holds anything else is one the mapping may change, which this does not read.
 */
export function keptAsAscii(name: string): boolean {
    const tables = Tables.get();
    const labels: number[][] = [];
    for (const label of name.split('.')) {
        if (!label.startsWith(ACE)) {
            labels.push(points(label));
            continue;
        }
        const encoded = label.slice(ACE.length);
        const written = fromPunycode(encoded);
        if (written === undefined || !valid(tables, written) || punycode(written) !== encoded) {
            return false;
        }
        labels.push(written);
    }
    return bidiDomain(labels);
}

/**
 * Whether `label`, which an A-label wrote, is one UTS #46 takes (section 4.1): it holds a
 * character past ASCII, is in Normalization Form C, does not itself start with `xn--`, begins with
 * no combining mark, holds only characters the mapping keeps, a deviation among them, and each
 * joiner where its rule takes it.
 */
function valid(tables: Tables, label: readonly number[]): boolean {
    const text = fromPoints(label);
    return (
        !ascii(text) &&
        normalized(tables, label) &&
        !text.startsWith(ACE) &&
        !tables.marks.has(Number(label[0])) &&
        label.every((code) => tables.valid.has(code) || tables.deviations.has(code)) &&
        joiners(tables, label)
    );
}
