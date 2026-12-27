// What this package makes of a vector of `vectors/secret/whole/` or `vectors/secret/address/`: in
// Node and inside workerd.

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import { Secret, SecretText, pathWithoutCredentials, withheldText } from '../src/index.ts';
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

/** What is shown of the URL whose text is the pieces of an input's `address`. */
export function shownOf({ address }: Fields): string {
    return new SecretText(list(address).map(pieceOf)).withoutCredentials();
}

/**
 * What is shown of each of the texts of a vector of `vectors/secret/drawn/`, as the plain text of a
 * URL and as a path.
 */
export function drawn({ texts }: Fields): { address: string; path: string }[] {
    return list(texts).map((one) => ({
        address: SecretText.of(text(one)).withoutCredentials(),
        path: pathWithoutCredentials(text(one)),
    }));
}

/**
 * How much is shown of a long text of each piece of a vector of `vectors/secret/repeated/`, alone
 * and behind a long word: as the path of a URL, as a path and as lines of prose.
 */
export function repeated({ repeated: pieces, front, bytes }: Fields): unknown {
    const size = number(bytes);
    const shown = (long: string) => ({
        address: SecretText.of(`https://a/${long}`).withoutCredentials().length,
        path: pathWithoutCredentials(long).length,
        withheld: withheldText(long).length,
    });
    return list(pieces).map((one) => {
        const alone = text(one).repeat(Math.floor(size / text(one).length));
        return { alone: shown(alone), behind: shown(text(front).repeat(size) + alone) };
    });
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
