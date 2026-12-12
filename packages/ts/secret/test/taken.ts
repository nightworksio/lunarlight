// What this package makes of a vector of `vectors/secret/without-secrets/`: in Node and inside
// workerd.

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { REDACTED, Secret, withoutSecrets } from '../src/index.ts';

/**
 * The `text` of an input with the value of each of its `secrets` taken out: written as each redacts
 * itself where the input is `named`, and as the bare marker where it is not.
 */
export function takenOut({ text: said, secrets, named }: Fields): string {
    if (typeof named !== 'boolean') {
        throw new TypeError(`${JSON.stringify(named)} is no boolean`);
    }
    const known = list(secrets).map((secret) => {
        const { value, name } = fields(secret, ['value', 'name']);
        const given = optional(name);
        return given === undefined ? Secret.of(text(value)) : Secret.named(given, text(value));
    });
    return withoutSecrets(text(said), known, (secret) => (named ? secret.redacted() : REDACTED));
}
