// A label as IDNA2008 (RFC 5890 to 5893) writes it, as the Rust crate reads one: a U-label, the
// U-label an A-label writes, the rules of the two joiners, and the Bidi rule of a name.

import { fromPoints, fromPunycode, lower, punycode } from '@nightworksio/lunarlight-shared';

import { normalized } from './normal.ts';
import { type Bidi, type Joining, Tables } from './table.ts';

/** What an A-label starts with (RFC 5890, section 2.3.2.1). */
export const ACE = 'xn--';

/** ZERO WIDTH NON-JOINER and ZERO WIDTH JOINER, which RFC 5892 takes only by their rules. */
const ZWNJ = 0x200c;
const ZWJ = 0x200d;

/** The canonical combining class of a virama. */
const VIRAMA = 9;

/** Whether every character of `text` is ASCII. */
export function ascii(text: string): boolean {
    return /^[\u0000-\u007f]*$/u.test(text);
}

/**
 * The U-label the A-label `label` writes, where it writes one: its Punycode, read in lower case as
 * DNS reads it, is a U-label that holds a character past ASCII and is written back as the same
 * Punycode.
 */
export function aLabel(label: string): number[] | undefined {
    const lowered = lower(label);
    if (!lowered.startsWith(ACE)) {
        return undefined;
    }
    const encoded = lowered.slice(ACE.length);
    const characters = fromPunycode(encoded);
    if (characters === undefined || punycode(characters) !== encoded) {
        return undefined;
    }
    return !ascii(fromPoints(characters)) && uLabel(characters) ? characters : undefined;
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
    /** Whether it holds an Arabic-Indic digit and an extended one both, which neither takes. */
    readonly mixedDigits: boolean;
    /** Whether it holds a character of Hiragana, Katakana or Han. */
    readonly kana: boolean;
}

function holdsOf(tables: Tables, label: readonly number[]): Holds {
    return {
        mixedDigits: label.some(arabicIndic) && label.some(extendedArabicIndic),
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
    if (code === ZWNJ || code === ZWJ) {
        return joiner(tables, label, at);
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
    if (arabicIndic(code) || extendedArabicIndic(code)) {
        return !holds.mixedDigits;
    }
    return false;
}

/** Whether `code` is an ARABIC-INDIC DIGIT, from zero to nine. */
function arabicIndic(code: number): boolean {
    return code >= 0x660 && code <= 0x669;
}

/** Whether `code` is an EXTENDED ARABIC-INDIC DIGIT, from zero to nine. */
function extendedArabicIndic(code: number): boolean {
    return code >= 0x6f0 && code <= 0x6f9;
}

/**
 * Whether every ZERO WIDTH NON-JOINER and ZERO WIDTH JOINER of `label` is taken by its rule
 * (RFC 5892, appendices A.1 and A.2), which UTS #46 asks of a label too.
 */
export function joiners(tables: Tables, label: readonly number[]): boolean {
    return label.every((code, at) => (code !== ZWNJ && code !== ZWJ) || joiner(tables, label, at));
}

/** Whether the joiner at `at` of `label` follows a virama, or is a non-joiner between two that join. */
function joiner(tables: Tables, label: readonly number[], at: number): boolean {
    const before = label[at - 1];
    const virama = before !== undefined && tables.class(before) === VIRAMA;
    return virama || (label[at] === ZWNJ && joins(tables, label, at));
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
