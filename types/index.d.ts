import * as webhook from './packages/ts/webhook/src/index.ts';
export { ModuleRequired } from './packages/ts/handoff/src/index.ts';
export { webhook };
export * as ip from './packages/ts/ip/src/index.ts';
export * as url from './packages/ts/url/src/index.ts';
export * as webpush from './packages/ts/webpush/src/index.ts';
export * as bytes from './packages/ts/bytes/src/index.ts';
export * as clock from './packages/ts/clock/src/index.ts';
export * as crypto from './packages/ts/crypto/src/index.ts';
export * as http from './packages/ts/http/src/index.ts';
export * as secret from './packages/ts/secret/src/index.ts';
export * as signing from './signing.ts';
/** The engines the module carries in the build for this package: webhook, whole. */
export declare const ENGINES: readonly string[];
/**
 * Requires the module of webhook, `started` its exports once started: from then on it answers with
 * none of its own code, for as long as it is loaded. Rejects with a {@link ModuleRequired} where it
 * refuses the module.
 */
export declare function requireExports(started: unknown): Promise<void>;
/**
 * Why webhook, or a part of it, answers with its own code and no module, or nothing where all of it
 * has one. ip, url and webpush are never named: they have no engine in the module to be without.
 */
export declare function whyNot(): Readonly<Record<string, string>> | undefined;
