// What this package shows of a secret, here and inside workerd: every showing a Worker has, and the
// value only where it was exposed.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { Secret, SecretText, excerpt, isSecret, pathWithoutCredentials } from '../src/index.ts';
import { boundRead, boundSent } from './bound.ts';
import { expired, matched, redactionOf } from './expired.ts';
import { answered, strictly } from './lines.ts';
import { takenOut } from './taken.ts';
import { templated } from './templated.ts';
import { drawn, repeated, shownOf, wholeOf } from './whole.ts';

export { places } from './bound.ts';
export { templated } from './templated.ts';

/**
 * What this package answers for `input`: what a secret shows, an excerpt of
 * `vectors/secret/excerpt/`, every answer to each line of a vector of `vectors/secret/withheld/`, what
 * a strict reading makes of each of `vectors/secret/strict/`, a
 * text with the secrets of a vector of `vectors/secret/without-secrets/` taken out, a text as one
 * secret, what is shown of a URL, of a path alone and of a text as each, how much is of a long one,
 * the redaction of a name, whether a secret has expired, whether what was presented is the value, the hosts a secret is bound to, whether a
 * bound secret may be sent to a host, or whether a setting's name holds a credential.
 */
export function answer(input: Fields): unknown {
    if ('hosts' in input) {
        return boundRead(fields(input, ['hosts']));
    }
    if ('pieces' in input) {
        return wholeOf(fields(input, ['pieces', 'derived']));
    }
    if ('address' in input) {
        return shownOf(fields(input, ['address']));
    }
    if ('path' in input) {
        return pathWithoutCredentials(text(fields(input, ['path'])['path']));
    }
    if ('texts' in input) {
        return drawn(fields(input, ['texts']));
    }
    if ('repeated' in input) {
        return repeated(fields(input, ['repeated', 'front', 'bytes']));
    }
    if ('bound' in input) {
        return boundSent(fields(input, ['bound', 'name', 'value', 'derived', 'host', 'secure']));
    }
    if ('redaction' in input) {
        return redactionOf(fields(input, ['redaction']));
    }
    if ('expires' in input) {
        return expired(fields(input, ['expires', 'at']));
    }
    if ('presented' in input) {
        return matched(fields(input, ['held', 'presented']));
    }
    if ('secrets' in input) {
        return takenOut(fields(input, ['text', 'secrets', 'named']));
    }
    if ('value' in input) {
        return shown(fields(input, ['value', 'name', 'around']));
    }
    if ('most' in input) {
        const { said, most } = fields(input, ['said', 'most']);
        return excerpt(text(said), Number(most));
    }
    if ('strict' in input) {
        return list(fields(input, ['strict'])['strict']).map((line) => strictly(text(line)));
    }
    if ('lines' in input) {
        return list(fields(input, ['lines'])['lines']).map((line) => answered(text(line)));
    }
    return { secret: isSecret(text(fields(input, ['name'])['name'])) };
}

/**
 * What a secret made of the `value` and the `name` of an input shows, alone and between the plain
 * pieces `around` it, and what it exposes.
 */
function shown({ value, name, around }: Fields): unknown {
    const given = text(value);
    const named = optional(name);
    const secret = new Secret(given, named);
    const [before = '', after = ''] = list(around).map(text);
    const held = SecretText.of(before).andSecret(secret).and(after);
    const shown = [
        ...[secret, held].flatMap((one) => [String(one), templated(one)]),
        ...[secret, held, { secret, held }].flatMap((one) => [
            JSON.stringify(one),
            JSON.stringify(Object.entries(one)),
            JSON.stringify(structuredClone(one)),
        ]),
    ];
    return {
        shown,
        leaks: shown.some((one) => one.includes(given)),
        exposed: [secret.expose(), held.expose()],
    };
}
