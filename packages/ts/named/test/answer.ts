// What this package answers for a vector of `vectors/named/`, whose shapes are written at the head
// of `crates/lunarlight-named/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`.

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import { Budget, edits, nearest, within } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'edits': {
            const { one, other } = fields(rest, ['one', 'other']);
            return { edits: edits(text(one), text(other)) };
        }
        case 'within': {
            const { one, other, most } = fields(rest, ['one', 'other', 'most']);
            const counted = within(Array.from(text(one)), Array.from(text(other)), number(most));
            return { edits: counted ?? null };
        }
        case 'budget': {
            const { name, budget } = fields(rest, ['name', 'budget']);
            return { edits: budgetOf(budget).allows(text(name)) };
        }
        case 'nearest': {
            const { name, known, budget } = fields(rest, ['name', 'known', 'budget']);
            const found = nearest(text(name), list(known).map(text), budgetOf(budget));
            return { nearest: found ?? null };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** The budget a case gives, or the standard one where it leaves it out. */
function budgetOf(given: unknown): Budget {
    if (given === undefined) {
        return Budget.STANDARD;
    }
    const { fewest, letters_per_edit: lettersPerEdit } = fields(given, [
        'fewest',
        'letters_per_edit',
    ]);
    return Budget.of(number(fewest), number(lettersPerEdit));
}
