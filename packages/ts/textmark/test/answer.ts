// What this package answers for a vector of `vectors/textmark/`, whose shapes are written at the
// head of `crates/lunarlight-textmark/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`.

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import { mark, markEach, read } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'mark': {
            const { text: said, name, parts } = fields(rest, ['text', 'name', 'parts']);
            if (parts === undefined) {
                return { marked: mark(text(said), text(name)) };
            }
            const places = list(parts).map((part): [number, number] => {
                const [start, end] = list(part);
                return [number(start), number(end)];
            });
            return { marked: markEach(text(said), text(name), places) };
        }
        case 'read': {
            const { text: held } = fields(rest, ['text']);
            const { plain, marks, faults } = read(text(held));
            return {
                plain,
                marks: marks.map(({ name, range, plain: within, whole }) => ({
                    name,
                    range,
                    plain: within,
                    whole,
                })),
                faults: faults.map(({ kind: wrong, range }) => [wrong, ...range]),
            };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
