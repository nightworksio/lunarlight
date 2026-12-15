// `hostname` and `idn-hostname`: a host name as RFC 1123 writes it, its A-labels among them, and
// one in any script as IDNA2008 (RFC 5890 to 5893) writes it, as the Rust crate reads each.

import { points } from '@nightworksio/lunarlight-bytes';
import { HostName, MOST_BYTES, MOST_LABEL_BYTES } from '@nightworksio/lunarlight-http';

import { decode, encode } from './punycode.ts';
import { type Bidi, type Joining, Tables } from './table.ts';

/** What an A-label starts with, in either case (RFC 5890, section 2.3.2.1). */
const ACE = 'xn--';

/** ZERO WIDTH NON-JOINER and ZERO WIDTH JOINER, which RFC 5892 takes only by their rules. */
const ZWNJ = 0x200c;
const ZWJ = 0x200d;

/** What RFC 3490 reads as a dot between labels: `.`, the ideographic full stop and its forms. */
const DOTS = /[.。．｡]/u;

/** The canonical combining class of a virama. */
const VIRAMA = 9;

/** Whether every character of `text` is ASCII. */
export function ascii(text: string): boolean {
    return /^[\u0000-\u007f]*$/u.test(text);
}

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
        if (label.slice(0, ACE.length).toLowerCase() === ACE) {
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
    // than a name holds, or a label of more than a label holds, is refused before any label is
    // read, and reading one never takes more than the few characters DNS takes. A character is at
    // most two units of UTF-16.
    if (text.length > 2 * MOST_BYTES || points(text).length > MOST_BYTES) {
        return false;
    }
    const written: string[] = [];
    for (const label of text.split(DOTS)) {
        if (ascii(label)) {
            written.push(label);
            continue;
        }
        const characters = points(label);
        const encoded =
            characters.length <= MOST_LABEL_BYTES && uLabel(characters)
                ? encode(characters)
                : undefined;
        if (encoded === undefined) {
            return false;
        }
        written.push(ACE + encoded);
    }
    return hostname(written.join('.'));
}

/**
 * The domain of a mailbox with SMTPUTF8 (RFC 6531, section 3.3): each label past ASCII a U-label
 * whose A-label DNS takes, and, where a label is written right to left, every label held to the
 * Bidi rule. Its ASCII labels are SMTP's, which the caller reads.
 */
export function idnDomain(domain: string): boolean {
    const labels: number[][] = [];
    for (const label of domain.split('.')) {
        const characters = points(label);
        if (!ascii(label)) {
            // A label longer than DNS takes is refused before it is read.
            const encoded =
                characters.length <= MOST_LABEL_BYTES && uLabel(characters)
                    ? encode(characters)
                    : undefined;
            if (encoded === undefined || ACE.length + encoded.length > MOST_LABEL_BYTES) {
                return false;
            }
        }
        labels.push(characters);
    }
    return bidiDomain(labels);
}

/**
 * The U-label the A-label `label` writes, where it writes one: its Punycode, read in lower case as
 * DNS reads it, is a U-label that holds a character past ASCII and is written back as the same
 * Punycode.
 */
export function aLabel(label: string): number[] | undefined {
    const encoded = label.toLowerCase().slice(ACE.length);
    const characters = decode(encoded);
    if (characters === undefined || encode(characters) !== encoded) {
        return undefined;
    }
    return characters.some((code) => code >= 0x80) && uLabel(characters) ? characters : undefined;
}

/**
 * Whether `label` is a U-label (RFC 5891, section 5.4): not empty, no hyphen at its start, its end
 * or its third and fourth places, no combining mark first, every character PVALID or taken by its
 * rule, and in Normalization Form C.
 */
export function uLabel(label: readonly number[]): boolean {
    const tables = Tables.get();
    const first = label[0];
    const last = label.at(-1);
    if (first === undefined || first === 0x2d || last === 0x2d) {
        return false;
    }
    if ((label[2] === 0x2d && label[3] === 0x2d) || tables.marks.has(first)) {
        return false;
    }
    const holds = holdsOf(tables, label);
    const taken = label.every(
        (code, at) => tables.pvalid.has(code) || contextual(tables, holds, label, at, code),
    );
    return taken && normalized(tables, label);
}

/**
 * What the rules of a few characters ask of the whole label they are in, read once for the label
 * rather than once for each such character.
 */
interface Holds {
    /** Whether it holds an Arabic-Indic digit, and an extended one. */
    readonly arabicIndic: boolean;
    readonly extended: boolean;
    /** Whether it holds a character of Hiragana, Katakana or Han. */
    readonly kana: boolean;
}

function holdsOf(tables: Tables, label: readonly number[]): Holds {
    return {
        arabicIndic: label.some((code) => code >= 0x660 && code <= 0x669),
        extended: label.some((code) => code >= 0x6f0 && code <= 0x6f9),
        kana: label.some((code) =>
            ['Hiragana', 'Katakana', 'Han'].some((script) => tables.script(code, script)),
        ),
    };
}

/** Whether the character at `at` of `label`, which is not PVALID, is taken by its rule. */
function contextual(
    tables: Tables,
    holds: Holds,
    label: readonly number[],
    at: number,
    code: number,
): boolean {
    const before = label[at - 1];
    const after = label[at + 1];
    const virama = before !== undefined && tables.class(before) === VIRAMA;
    if (code === ZWNJ) {
        return virama || joins(tables, label, at);
    }
    if (code === ZWJ) {
        return virama;
    }
    if (code === 0xb7) {
        return before === 0x6c && after === 0x6c;
    }
    if (code === 0x375) {
        return after !== undefined && tables.script(after, 'Greek');
    }
    if (code === 0x5f3 || code === 0x5f4) {
        return before !== undefined && tables.script(before, 'Hebrew');
    }
    if (code === 0x30fb) {
        return holds.kana;
    }
    if (code >= 0x660 && code <= 0x669) {
        return !holds.extended;
    }
    if (code >= 0x6f0 && code <= 0x6f9) {
        return !holds.arabicIndic;
    }
    return false;
}

/**
 * Whether the ZERO WIDTH NON-JOINER at `at` is between a character that joins on its left and one
 * that joins on its right, with only transparent ones between them.
 */
function joins(tables: Tables, label: readonly number[], at: number): boolean {
    const joined = (characters: readonly number[], sides: readonly Joining[]): boolean => {
        const found = characters
            .map((code) => tables.joining(code))
            .find((joining) => joining !== 'T');
        return found !== undefined && sides.includes(found);
    };
    return (
        joined(label.slice(0, at).reverse(), ['L', 'D']) && joined(label.slice(at + 1), ['R', 'D'])
    );
}

/**
 * Whether `label` is in Normalization Form C: written as NFC writes it, every composite taken
 * apart, its marks in canonical order and put together again. A Hangul syllable, which Unicode
 * composes by arithmetic rather than by its tables, is left whole: the jamo it is written with are
 * none of them PVALID, so a label that holds one is refused first.
 */
export function normalized(tables: Tables, label: readonly number[]): boolean {
    const decomposed: number[] = [];
    for (const code of label) {
        const pending = [code];
        for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
            const parts = tables.parts(next);
            if (parts === undefined) {
                decomposed.push(next);
            } else {
                pending.push(parts[1], parts[0]);
            }
        }
    }
    for (let end = 1; end < decomposed.length; end += 1) {
        for (let at = end; at > 0; at -= 1) {
            const before = Number(decomposed[at - 1]);
            const here = Number(decomposed[at]);
            const class_ = tables.class(here);
            if (class_ === 0 || tables.class(before) <= class_) {
                break;
            }
            decomposed[at - 1] = here;
            decomposed[at] = before;
        }
    }
    const composed = composedOf(tables, decomposed);
    return composed.length === label.length && composed.every((code, at) => code === label[at]);
}

/** `decomposed`, in canonical order, put together as NFC puts it. */
function composedOf(tables: Tables, decomposed: readonly number[]): number[] {
    const output: number[] = [];
    let starter: number | undefined;
    let last = 0;
    for (const code of decomposed) {
        const class_ = tables.class(code);
        if (starter !== undefined && (last < class_ || last === 0)) {
            const composite = tables.composite(Number(output[starter]), code);
            if (composite !== undefined) {
                output[starter] = composite;
                continue;
            }
        }
        if (class_ === 0) {
            starter = output.length;
        } else if (starter === undefined) {
            // A mark before any starter composes with nothing.
            last = 256;
            output.push(code);
            continue;
        }
        last = class_;
        output.push(code);
    }
    return output;
}

/**
 * Whether the labels of a name meet RFC 5893: where any holds a character written right to left or
 * an Arabic digit, each label meets the Bidi rule.
 */
export function bidiDomain(labels: readonly (readonly number[])[]): boolean {
    const tables = Tables.get();
    const bidi = labels.some((label) =>
        label.some((code) => ['R', 'AL', 'AN'].includes(tables.bidi(code))),
    );
    return !bidi || labels.every((label) => bidiRule(tables, label));
}

/** The classes a label written either way may hold besides its own: the neutral ones. */
const NEUTRAL: ReadonlySet<Bidi> = new Set(['ES', 'CS', 'ET', 'ON', 'BN', 'NSM']);

/**
 * RFC 5893's Bidi rule (section 2): a label begins with a character written left to right or right
 * to left; one written right to left holds no character written left to right, ends with one
 * written right to left or a digit, marks aside, and holds digits of one kind; one written left to
 * right holds none written right to left and ends with one written left to right or a European
 * digit, marks aside.
 */
function bidiRule(tables: Tables, label: readonly number[]): boolean {
    const classes = label.map((code) => tables.bidi(code));
    // A label that begins with a class either way holds one that is no mark, so it has an end.
    const end = classes.findLast((class_) => class_ !== 'NSM') as Bidi;
    const all = (taken: readonly Bidi[]): boolean =>
        classes.every((class_) => NEUTRAL.has(class_) || taken.includes(class_));
    const first = classes[0];
    if (first === 'R' || first === 'AL') {
        return (
            all(['R', 'AL', 'AN', 'EN']) &&
            ['R', 'AL', 'EN', 'AN'].includes(end) &&
            !(classes.includes('EN') && classes.includes('AN'))
        );
    }
    return first === 'L' && all(['L', 'EN']) && ['L', 'EN'].includes(end);
}
