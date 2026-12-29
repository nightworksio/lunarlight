// Normalization Form C, as the Rust crate writes it: every composite taken apart, the marks in
// canonical order, and put together again.

import type { Tables } from './table.ts';

/** The first Hangul syllable, and how many there are. */
const S_BASE = 0xac00;
const S_COUNT = 11_172;
/** The first leading consonant and the first vowel, and how many there are of each. */
const L_BASE = 0x1100;
const L_COUNT = 19;
const V_BASE = 0x1161;
const V_COUNT = 21;
/** The place before the first trailing consonant, and how many places a syllable's last has. */
const T_BASE = 0x11a7;
const T_COUNT = 28;

/**
 * The text of the code points `codes`, each written in turn. A label is a stranger's, and no rule
 * of DNS's lengths bounds one here: spread into one call, a long enough label is more arguments
 * than the engine takes, and throws a `RangeError` where the crate answers.
 */
export function textOf(codes: readonly number[]): string {
    let text = '';
    for (const code of codes) {
        text += String.fromCodePoint(code);
    }
    return text;
}

/** Whether `label` is in Normalization Form C: written as NFC writes it. */
export function normalized(tables: Tables, label: readonly number[]): boolean {
    const composed = composedOf(tables, ordered(tables, decomposedOf(tables, label)));
    return (
        !label.some((code, at) => syllable(code, Number(label[at + 1]))) &&
        textOf(composed) === textOf(label)
    );
}

/**
 * Whether NFC writes `first` and `second`, side by side, as one Hangul syllable: a leading
 * consonant and a vowel, or a syllable with no trailing consonant and a trailing consonant. NFC
 * makes these by arithmetic (Unicode, section 3.12) and the tables leave them out, so a label that
 * holds such a pair is not written as NFC writes it. A syllable taken apart is put together as it
 * was, so none is taken apart here.
 */
function syllable(first: number, second: number): boolean {
    const jamo =
        first >= L_BASE &&
        first < L_BASE + L_COUNT &&
        second >= V_BASE &&
        second < V_BASE + V_COUNT;
    const index = first - S_BASE;
    const open = index >= 0 && index < S_COUNT && index % T_COUNT === 0;
    return jamo || (open && second > T_BASE && second < T_BASE + T_COUNT);
}

/** `label` with every composite taken apart, to the last part. */
function decomposedOf(tables: Tables, label: readonly number[]): number[] {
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
    return decomposed;
}

/**
 * `decomposed` in canonical order: each run of marks, the characters of a class other than 0,
 * sorted by class, those of one class kept in the order they are written, as a stable sort keeps
 * them.
 */
function ordered(tables: Tables, decomposed: readonly number[]): number[] {
    const output: number[] = [];
    let marks: number[] = [];
    const flush = (): void => {
        output.push(...marks.toSorted((one, other) => tables.class(one) - tables.class(other)));
        marks = [];
    };
    for (const code of decomposed) {
        if (tables.class(code) === 0) {
            flush();
            output.push(code);
        } else {
            marks.push(code);
        }
    }
    flush();
    return output;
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
        }
        last = class_;
        output.push(code);
    }
    return output;
}
