// What `@nightworksio/lunarlight-web` holds wherever it is loaded: webhook, webpush, ip and url, each
// under its own name, the packages their values are made of, and the requirement that webhook, the
// one of them with an engine in the module, hands its work to it.

import * as webhook from '@nightworksio/lunarlight-webhook';

export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
export { webhook };
// Pure TypeScript, each the same engine as its crate's by the shared vectors: the module carries
// none of them, so they answer before it is started and whether or not it is.
export * as ip from '@nightworksio/lunarlight-ip';
export * as url from '@nightworksio/lunarlight-url';
export * as webpush from '@nightworksio/lunarlight-webpush';
// What a key, a secret, a clock, a request and its answer are made of, which the four take and give.
export * as bytes from '@nightworksio/lunarlight-bytes';
export * as clock from '@nightworksio/lunarlight-clock';
export * as crypto from '@nightworksio/lunarlight-crypto';
export * as http from '@nightworksio/lunarlight-http';
export * as secret from '@nightworksio/lunarlight-secret';
// The ports webpush signs and seals through, and a private key's public half (signing.ts).
export * as signing from './signing.ts';

/** The engines the module carries in the build for this package: webhook, whole. */
export const ENGINES: readonly string[] = ['webhook'];

/**
 * Requires the module of webhook, `started` its exports once started: from then on it answers with
 * none of its own code, for as long as it is loaded. Rejects with a {@link ModuleRequired} where it
 * refuses the module.
 */
export async function requireExports(started: unknown): Promise<void> {
    await webhook.requireWasm(started);
}

/**
 * Why webhook, or a part of it, answers with its own code and no module, or nothing where all of it
 * has one. ip, url and webpush are never named: they have no engine in the module to be without.
 */
export function whyNot(): Readonly<Record<string, string>> | undefined {
    const why = Object.entries({
        webhook: webhook.whyNot(),
        'webhook-id-token': webhook.whyNotCheckingIdTokens(),
        'webhook-sign': webhook.whyNotSigning(),
    }).filter((entry): entry is [string, string] => entry[1] !== undefined);
    return why.length === 0 ? undefined : Object.fromEntries(why);
}
