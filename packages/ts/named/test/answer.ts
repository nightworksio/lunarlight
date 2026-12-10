// What this package answers for a vector of `vectors/named/`, whose shapes are written at the head
// of `crates/lunarlight-named/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { Budget, edits, nearest } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'edits': {
            const { one, other } = fields(rest, ['one', 'other']);
            return { edits: edits(text(one), text(other)) };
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
    for (const count of [fewest, lettersPerEdit]) {
        if (typeof count !== 'number') {
            throw new TypeError(`${JSON.stringify(count)} is no number`);
        }
    }
    return Budget.of(fewest as number, lettersPerEdit as number);
}
