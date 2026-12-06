// What this package shows of a secret, here and inside workerd: every showing a Worker has, and the
// value only where it was exposed.

import { type Fields, list, optional, text } from '../../tools/vectors.ts';
import { Secret, SecretText } from '../src/index.ts';

/**
 * What a secret made of the `value` and the `name` of an input shows, alone and between the plain
 * pieces `around` it, and what it exposes.
 */
export function answer({ value, name, around }: Fields): unknown {
    const given = text(value);
    const named = optional(name);
    const secret = named === undefined ? Secret.of(given) : Secret.named(named, given);
    const [before = '', after = ''] = list(around).map(text);
    const held = SecretText.of(before).thenSecret(secret).then(after);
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
