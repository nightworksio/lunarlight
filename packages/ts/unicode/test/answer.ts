// What this package answers for a vector of `vectors/unicode/`, whose shapes are written at the
// head of `crates/lunarlight-unicode/tests/vectors.rs`.

import { byteLength } from '@nightworksio/lunarlight-shared';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { clusters, columns, count, endOf, ends } from '../src/index.ts';

/** The text of a vector, which holds nothing else. */
function held(input: Fields): string {
    return text(fields(input, ['text'])['text']);
}

/**
 * Where each cluster of a vector's text ends, in bytes of UTF-8, as the crate counts them: the
 * bytes each cluster is written in, added up. What counts and cuts the clusters is asked too, and a
 * reader that answers otherwise than `ends` is refused.
 */
export function graphemes(input: Fields): number[] {
    const written = held(input);
    const pieces = [...clusters(written)];
    const units = [...ends(written)];
    const agreed =
        pieces.join('') === written &&
        count(written) === units.length &&
        endOf(written, 0) === 0 &&
        units.every((end, before) => endOf(written, before + 1) === end) &&
        endOf(written, units.length + 1) === undefined;
    if (!agreed) {
        throw new TypeError(`the readers of clusters disagree on ${JSON.stringify(written)}`);
    }
    let at = 0;
    return pieces.map((piece) => {
        at += byteLength(piece);
        return at;
    });
}

/** How many columns of a terminal a vector's text takes. */
export function width(input: Fields): number {
    return columns(held(input));
}

/** What this package answers for `input`, by the kind its case's first directory names. */
export function answer(input: Fields): number | number[] {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'graphemes':
            return graphemes(rest);
        case 'columns':
            return width(rest);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
