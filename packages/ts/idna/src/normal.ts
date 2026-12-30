// Normalization Form C, as the Rust crate writes it: every composite taken apart, the marks in
// canonical order, and put together again. A Hangul syllable is composed and taken apart by
// arithmetic, as Unicode writes it (section 3.12), rather than by the tables.

import type { Tables } from './table.ts';

/** The first Hangul syllable, and the first leading consonant, vowel and trailing consonant. */
const S_BASE = 0xac00;
const L_BASE = 0x1100;
const V_BASE = 0x1161;
const T_BASE = 0x11a7;
/** How many of each there are, and how many syllables one leading consonant starts. */
const L_COUNT = 19;
const V_COUNT = 21;
const T_COUNT = 28;
const N_COUNT = 588;
const S_COUNT = 11_172;

/** `text`, as code points, in Normalization Form C. */
export function nfc(tables: Tables, text: readonly number[]): number[] {
    return composedOf(tables, ordered(tables, decomposedOf(tables, text)));
}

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
    const written = nfc(tables, label);
    return written.length === label.length && written.every((code, at) => code === label[at]);
}

/** `text` with every composite taken apart, to the last part. */
function decomposedOf(tables: Tables, text: readonly number[]): number[] {
    const decomposed: number[] = [];
    for (const code of text) {
        const jamo = syllable(code);
        if (jamo !== undefined) {
            decomposed.push(...jamo);
            continue;
        }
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
 * The jamo a Hangul syllable is written with: a leading consonant, a vowel and, where it has one, a
 * trailing consonant; nothing where `code` is no syllable.
 */
function syllable(code: number): number[] | undefined {
    const index = code - S_BASE;
    if (index < 0 || index >= S_COUNT) {
        return undefined;
    }
    const trailing = index % T_COUNT;
    const leading = L_BASE + Math.floor(index / N_COUNT);
    const vowel = V_BASE + Math.floor((index % N_COUNT) / T_COUNT);
    return trailing > 0 ? [leading, vowel, T_BASE + trailing] : [leading, vowel];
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
        // One at a time, as a run of marks may be longer than a call takes arguments.
        for (const mark of marks.toSorted(
            (one, other) => tables.class(one) - tables.class(other),
        )) {
            output.push(mark);
        }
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
        if (starter !== undefined) {
            const starting = Number(output[starter]);
            // Two jamo, or a syllable and a jamo, compose only side by side.
            const beside = starter + 1 === output.length ? hangul(starting, code) : undefined;
            const composite =
                beside ??
                (last < class_ || last === 0 ? tables.composite(starting, code) : undefined);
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

/**
 * The Hangul syllable `first` and `second` make: a leading consonant and a vowel, or a syllable
 * without a trailing consonant and one.
 */
function hangul(first: number, second: number): number | undefined {
    const leading = first - L_BASE;
    const vowel = second - V_BASE;
    if (leading >= 0 && leading < L_COUNT && vowel >= 0 && vowel < V_COUNT) {
        return S_BASE + leading * N_COUNT + vowel * T_COUNT;
    }
    const index = first - S_BASE;
    const trailing = second - T_BASE;
    const open = index >= 0 && index < S_COUNT && index % T_COUNT === 0;
    return open && trailing > 0 && trailing < T_COUNT ? first + trailing : undefined;
}
