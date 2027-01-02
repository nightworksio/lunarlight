// What this package answers for a vector of `vectors/lines/`, whose shapes are written at the head
// of `crates/lunarlight-lines/tests/vectors.rs`. The kind of a case is its first directory, which
// `cases.ts` hands over as `kind`. Each answer is checked against what the package answers another
// way too, as the crate's runner checks it.

import { utf8 } from '@nightworksio/lunarlight-shared';

import {
    type Fields,
    fields,
    hexBytes,
    list,
    number,
    optional,
    text,
} from '../../tools/vectors.ts';
import {
    DecodeError,
    Decoding,
    type Ends,
    Lines,
    LinesError,
    MEASURES,
    Position,
    Refusal,
    type Unit,
    firstEnd,
    fits,
    lineOf,
    measured,
    shortened,
    split,
    without,
} from '../src/index.ts';

/** Every field any kind of case reads. */
const KNOWN = [
    'kind',
    'text',
    'ends',
    'offset',
    'line',
    'column',
    'unit',
    'hex',
    'most',
    'utf16',
    'first',
    'windows_1252',
    'at',
    'ellipsis',
    'ranges',
];

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const read = fields(input, KNOWN);
    const ends: string = optional(read['ends']) ?? 'all';
    if (ends !== 'all' && ends !== 'newline') {
        throw new TypeError(`${ends} is no line end`);
    }
    const source = optional(read['text']) ?? '';
    const lines = () => new Lines(source, ends);
    const unit = () => text(read['unit']) as Unit;
    switch (text(read['kind'])) {
        case 'map':
            return mapped(source, ends);
        case 'position': {
            const { line, column } = lines().position(number(read['offset']), unit());
            return { line, column };
        }
        case 'offset': {
            const position = new Position(number(read['line']), number(read['column']));
            return lines().offset(position, unit());
        }
        case 'line': {
            const offset = number(read['offset']);
            const indexed = lines().lineOf(offset);
            agree(indexed, lineOf(source, ends, offset), 'the index and the walk');
            return indexed;
        }
        case 'end':
            return firstEnd(source, ends) ?? null;
        case 'measure':
            return Object.fromEntries(
                MEASURES.map((measure) => {
                    const length = measured(source, measure);
                    agree(fits(source, measure, length), true, `${measure} at its length`);
                    if (length > 0) {
                        agree(fits(source, measure, length - 1), false, `${measure} one short`);
                    }
                    return [measure, length];
                }),
            );
        case 'shorten':
            return short(source, number(read['most']), text(read['ellipsis']));
        case 'decode':
            return decoded(read, ends);
        case 'refusal':
            return refused(read, ends);
        case 'without':
            return without(source, list(read['ranges']).map(range), ends);
        default:
            throw new TypeError(`no kind of case ${String(read['kind'])}`);
    }
}

/** `source` held to `most` in each measure, each answer fitting it, or `null` where none can be. */
function short(source: string, most: number, ellipsis: string): unknown {
    return Object.fromEntries(
        MEASURES.map((measure) => {
            const cut = shortened(source, measure, most, ellipsis);
            if (cut !== undefined) {
                agree(fits(cut, measure, most), true, `${measure} within ${most}`);
            }
            return [measure, cut ?? null];
        }),
    );
}

/** What a refusal names beside its kind: where bytes are not text, the byte and its line. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof DecodeError && error.place !== undefined
        ? { at: error.place.offset, line: error.place.line }
        : {};
}

/** The bytes a vector names as `[start, end]`. */
function range(written: unknown): readonly [number, number] {
    const [start, end] = list(written);
    return [number(start), number(end)];
}

/** Nothing where `found` is `wanted`; an error that names `what` where it is not. */
function agree(found: unknown, wanted: unknown, what: string): void {
    if (found !== wanted) {
        throw new Error(`${what}: ${String(found)} where ${String(wanted)} was wanted`);
    }
}

/**
 * The line a refusal of the vector's bytes at its byte `at` is on, which keeps `at` as it is and,
 * where the bytes are UTF-8, is the line of that byte of the text.
 */
function refused(read: Fields, ends: Ends): number {
    const bytes = hexBytes(read['hex']);
    const at = number(read['at']);
    const refusal = new Refusal('refused', 'the bytes are refused', bytes, at, ends);
    agree(refusal.at, at, 'the byte refused');
    const source = textOf(bytes);
    if (source !== undefined) {
        agree(lineOf(source, ends, at), refusal.line, 'the line in the text');
    }
    return refusal.line;
}

/** `bytes` read as UTF-8, or nothing where they are not. */
function textOf(bytes: Uint8Array): string | undefined {
    try {
        return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
    } catch {
        return undefined;
    }
}

/** The text the vector's bytes are read as, and the bytes each of its lines was read from. */
function decoded(read: Fields, ends: Ends): unknown {
    const bytes = hexBytes(read['hex']);
    let decoding = new Decoding(number(read['most'])).ends(ends);
    if (read['utf16'] === true) {
        decoding = decoding.utf16();
    }
    const first = optional(read['first']);
    if (first !== undefined) {
        decoding = decoding.startingWith(first);
    }
    if (read['windows_1252'] === true) {
        decoding = decoding.windows1252();
    }
    const found = decoding.decode(bytes);
    const length = utf8(found.text()).length;
    agree(found.sourceOffset(length), bytes.length, 'the end of the text');
    return {
        text: found.text(),
        encoding: found.encoding(),
        marked: found.marked(),
        lines: Array.from(split(found.text(), ends), ({ whole }) => {
            const start = found.sourceOffset(whole[0]);
            return [start, start + found.sourceLength(...whole)];
        }),
    };
}

/** Every line and every offset of `source`, which the index and the walk agree on. */
function mapped(source: string, ends: Ends): unknown {
    const lines = new Lines(source, ends);
    const walked = [...split(source, ends)];
    agree(lines.count(), walked.length, 'the count of lines');
    for (const line of walked) {
        agree(JSON.stringify(lines.line(line.number)), JSON.stringify(line), 'a line');
    }
    const column = (offset: number, unit: Unit): number | null => {
        try {
            const at = lines.position(offset, unit);
            agree(at.line, lines.lineOf(offset), `the line of ${offset}`);
            agree(lines.offset(at, unit), offset, `the offset of ${at.toString()} in ${unit}`);
            return at.column;
        } catch (error) {
            if (error instanceof LinesError && error.kind === 'inside_character') {
                return null;
            }
            throw error;
        }
    };
    const offsets = Array.from({ length: utf8(source).length + 1 }, (_, offset) => ({
        offset,
        line: lines.lineOf(offset),
        byte: column(offset, 'byte'),
        char: column(offset, 'char'),
        utf16: column(offset, 'utf16'),
    }));
    return {
        lines: walked.map(({ content, whole }) => ({ content, whole })),
        offsets,
    };
}
