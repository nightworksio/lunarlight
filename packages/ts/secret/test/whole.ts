// What this package makes of a vector of `vectors/secret/whole/`: in Node and inside workerd.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { Secret, SecretText } from '../src/index.ts';
import { bindingOf } from './bound.ts';
import { templated } from './templated.ts';

/**
 * The secret the text of an input's `pieces` is as a whole, or, with `derived`, the one of that
 * value made from it: its value, its name, the hosts it is bound to, and whether any showing of it
 * holds its value.
 */
export function wholeOf({ pieces, derived }: Fields): unknown {
    const held = new SecretText(list(pieces).map(pieceOf));
    const again = optional(derived);
    const whole = again === undefined ? held.whole() : held.derived(again);
    const shown = [String(whole), templated(whole), JSON.stringify(whole)];
    const { bound } = whole;
    return {
        value: whole.expose(),
        name: whole.name ?? null,
        bound:
            bound === undefined
                ? null
                : { hosts: bound.hosts().map(String), plain: bound.takesPlain() },
        printed: shown.some((one) => one.includes(whole.expose())),
    };
}

/** One piece of a text: the text of `plain`, or the secret of a `value`. */
function pieceOf(piece: unknown): string | Secret {
    const read = fields(piece, ['plain', 'value', 'name', 'bound']);
    if ('plain' in read) {
        return text(fields(piece, ['plain'])['plain']);
    }
    const secret = new Secret(text(read['value']), optional(read['name']));
    return list(read['bound']).reduce((held: Secret, one) => held.boundTo(bindingOf(one)), secret);
}
