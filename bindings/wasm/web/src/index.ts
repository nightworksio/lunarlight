// What `@nightworksio/lunarlight-web` holds wherever it is loaded: webhook, openid, webpush, ip and
// url, each under its own name, the packages their values are made of, and the requirement that
// webhook and openid, the ones of them with an engine in the module, hand their work to it.

import * as openid from '@nightworksio/lunarlight-openid';
import * as webhook from '@nightworksio/lunarlight-webhook';

export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
export { openid, webhook };
// Pure TypeScript, each the same engine as its crate's by the shared vectors: the module carries
// none of them, so they answer before it is started and whether or not it is.
export * as ip from '@nightworksio/lunarlight-ip';
export * as url from '@nightworksio/lunarlight-url';
export * as webpush from '@nightworksio/lunarlight-webpush';
// What a key, a secret, a clock, a request and its answer are made of, which the four take and give.
export * as shared from '@nightworksio/lunarlight-shared';
export * as clock from '@nightworksio/lunarlight-clock';
export * as crypto from '@nightworksio/lunarlight-crypto';
export * as encoding from '@nightworksio/lunarlight-encoding';
export * as http from '@nightworksio/lunarlight-http';
export * as secret from '@nightworksio/lunarlight-secret';
// The ports webpush signs and seals through, and a private key's public half (signing.ts).
export * as signing from './signing.ts';

/** The engines the module carries in the build for this package: webhook, whole, and openid. */
export const ENGINES: readonly string[] = ['openid', 'webhook'];

/**
 * Requires the module of webhook and of openid, `started` its exports once started: from then on
 * they answer with none of their own code, for as long as they are loaded. Rejects with a
 * {@link ModuleRequired} where either refuses the module.
 */
export async function requireExports(started: unknown): Promise<void> {
    await Promise.all([openid.requireWasm(started), webhook.requireWasm(started)]);
}

/**
 * Why webhook or openid, or a part of webhook, answers with its own code and no module, or nothing
 * where all of them have one. ip, url and webpush are never named: they have no engine in the
 * module to be without.
 */
export function whyNot(): Readonly<Record<string, string>> | undefined {
    const why = Object.entries({
        openid: openid.whyNot(),
        webhook: webhook.whyNot(),
        'webhook-id-token': webhook.whyNotCheckingIdTokens(),
        'webhook-sign': webhook.whyNotSigning(),
    }).filter((entry): entry is [string, string] => entry[1] !== undefined);
    return why.length === 0 ? undefined : Object.fromEntries(why);
}
