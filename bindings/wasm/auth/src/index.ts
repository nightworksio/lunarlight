// What `@nightworksio/lunarlight-auth` holds wherever it is loaded: the packages of sign-in, each
// under its own name, the packages their values are made of, and the requirement that every one of
// them hands its work to the module.

import * as session from '@nightworksio/lunarlight-session';
import * as token from '@nightworksio/lunarlight-token';
import * as webauthn from '@nightworksio/lunarlight-webauthn';
import * as webhook from '@nightworksio/lunarlight-webhook';

export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
export { session, token, webauthn, webhook };
// What a key, a secret, a clock and random bytes are made of, which the packages of sign-in take.
export * as shared from '@nightworksio/lunarlight-shared';
export * as clock from '@nightworksio/lunarlight-clock';
export * as crypto from '@nightworksio/lunarlight-crypto';
export * as encoding from '@nightworksio/lunarlight-encoding';
export * as secret from '@nightworksio/lunarlight-secret';
// The ports `crypto`'s `sign` and `verify` take, and a private key's public half (signing.ts).
export * as signing from './signing.ts';

/** The engines of sign-in, each of which the module carries in a build with `auth`. */
export const ENGINES: readonly string[] = ['session', 'token', 'webauthn', 'webhook'];

/**
 * Requires the module of every package of sign-in, `started` its exports once started: from then on
 * no package answers with its own code, for as long as it is loaded. Rejects with a
 * {@link ModuleRequired} where one of them refuses the module.
 */
export async function requireExports(started: unknown): Promise<void> {
    await Promise.all([
        session.requireWasm(started),
        token.requireWasm(started),
        webauthn.requireWasm(started),
        webhook.requireWasm(started),
    ]);
}

/** Why each package answers with its own code and no module, or nothing where every one has one. */
export function whyNot(): Readonly<Record<string, string>> | undefined {
    const why = Object.entries({
        session: session.whyNot(),
        token: token.whyNot(),
        webauthn: webauthn.whyNot(),
        webhook: webhook.whyNot(),
        'webhook-id-token': webhook.whyNotCheckingIdTokens(),
        'webhook-sign': webhook.whyNotSigning(),
    }).filter((entry): entry is [string, string] => entry[1] !== undefined);
    return why.length === 0 ? undefined : Object.fromEntries(why);
}
