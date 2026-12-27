// What this package makes of a vector of `vectors/secret/bound/read/` and of
// `vectors/secret/bound/sent/`, in Node and inside workerd, and what a refusal says, for the tests
// of each package that is refused one.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import { Bound, BoundError, type Misdirected, Secret } from '../src/index.ts';
import { templated } from './templated.ts';

/** What `refused` says: its kind, the secret's name and the host. */
export function said(refused: Misdirected | undefined): unknown {
    return refused === undefined ? undefined : [refused.kind, refused.secretName, refused.host];
}

/**
 * The places a refusal of an entry names beside its kind, as the vectors write them: where the
 * entry stands, the name of its fault and the byte of the entry the fault is at.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof BoundError
        ? { place: error.place, reason: error.reason, at: error.at }
        : {};
}

/** The hosts `hosts` binds a secret to, each once in the form it is matched in, in order. */
export function boundRead({ hosts }: Fields): string[] {
    return listed(hosts).hosts().map(String);
}

/**
 * Why a secret of the input's `name` and `value`, bound in turn to each of its `bound`, may not be
 * sent to its `host` over `https` where `secure` says so, and whether any showing of the secret,
 * of what it is bound to, of what a request keeps of it or of the refusal holds the value. With
 * `derived`, it is the secret `derived` makes from that one, its value the value followed by
 * `-derived`, that is asked and shown.
 */
export function boundSent({ bound, name, value, derived, host, secure }: Fields): unknown {
    const given = text(value);
    let secret = new Secret(given, name === null ? undefined : text(name));
    for (const binding of list(bound)) {
        secret = secret.boundTo(bindingOf(binding));
    }
    if (derived === true) {
        secret = secret.derived(`${given}-derived`);
    }
    const refused = secret.misdirected(host === null ? undefined : text(host), secure === true);
    const held = [secret, secret.bound, secret.carried(), refused].filter(
        (one) => one !== undefined,
    );
    const shown = [
        String(secret),
        templated(secret),
        refused?.toString() ?? '',
        ...held.flatMap((one) => [
            JSON.stringify(one),
            JSON.stringify(Object.entries(one)),
            JSON.stringify(structuredClone(one)),
        ]),
    ];
    return {
        refused:
            refused === undefined
                ? null
                : {
                      kind: refused.kind,
                      secret: refused.secretName ?? null,
                      host: refused.host ?? null,
                  },
        printed: shown.some((one) => one.includes(given)),
    };
}

/** The binding a vector writes as its `hosts`, over plain `http` too where `plain` says so. */
export function bindingOf(binding: unknown): Bound {
    const { hosts, plain } = fields(binding, ['hosts', 'plain']);
    return plain === true ? listed(hosts).overPlain() : listed(hosts);
}

/** The binding to the hosts `hosts` lists. */
function listed(hosts: unknown): Bound {
    return Bound.of(list(hosts).map(text));
}
