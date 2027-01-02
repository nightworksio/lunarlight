// What this package makes of a vector of `vectors/secret/redaction/`, of
// `vectors/secret/expired/` and of `vectors/secret/same/`: in Node and inside workerd.

import { type Fields, text } from '../../tools/vectors.ts';
import { Secret, redaction } from '../src/index.ts';

/** The redaction of the input's `redaction`, a name or `null` for none. */
export function redactionOf({ redaction: name }: Fields): string {
    return redaction(name === null ? undefined : text(name));
}

/**
 * Whether a secret issued until the input's `expires`, or for no time where that is `null`, has
 * expired at its `at`.
 */
export function expired({ expires, at }: Fields): { expired: boolean } {
    const secret = Secret.named('TOKEN', 'hunter2');
    const held = expires === null ? secret : secret.withExpires(new Date(text(expires)));
    return { expired: held.expiredAt(new Date(text(at))) };
}

/** Whether the input's `presented`, as UTF-8, is the value `held` of a secret. */
export function matched({ held, presented }: Fields): { matches: boolean } {
    return { matches: new Secret(text(held)).matches(new TextEncoder().encode(text(presented))) };
}
