// What this package shows of a secret, here and inside workerd: every showing a Worker has, and the
// value only where it was exposed.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { Secret, SecretText, excerpt, isSecret } from '../src/index.ts';
import { expired, redactionOf } from './expired.ts';
import { answered } from './lines.ts';
import { takenOut } from './taken.ts';

/**
 * What this package answers for `input`: what a secret shows, an excerpt of `vectors/secret/excerpt/`,
 * every answer to each line of a vector of `vectors/secret/withheld/`, a text with the secrets of a
 * vector of `vectors/secret/without-secrets/` taken out, the redaction of a name, whether a secret
 * has expired, or whether a setting's name holds a credential.
 */
export function answer(input: Fields): unknown {
    if ('redaction' in input) {
        return redactionOf(fields(input, ['redaction']));
    }
    if ('expires' in input) {
        return expired(fields(input, ['expires', 'at']));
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

/**
 * `value` written into a template literal, between brackets. The type says it is a text because the
 * lint refuses an object in a template, which is the very route this shows to be safe.
 */
export function templated(value: Secret | SecretText): string {
    return `(${value as unknown as string})`;
}
