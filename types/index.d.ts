import * as session from './packages/ts/session/src/index.ts';
import * as token from './packages/ts/token/src/index.ts';
import * as webauthn from './packages/ts/webauthn/src/index.ts';
import * as webhook from './packages/ts/webhook/src/index.ts';
export { ModuleRequired } from './packages/ts/handoff/src/index.ts';
export { session, token, webauthn, webhook };
export * as bytes from './packages/ts/bytes/src/index.ts';
export * as clock from './packages/ts/clock/src/index.ts';
export * as crypto from './packages/ts/crypto/src/index.ts';
export * as secret from './packages/ts/secret/src/index.ts';
export * as signing from './signing.ts';
/** The engines of sign-in, each of which the module carries in a build with `auth`. */
export declare const ENGINES: readonly string[];
/**
 * Requires the module of every package of sign-in, `started` its exports once started: from then on
 * no package answers with its own code, for as long as it is loaded. Rejects with a
 * {@link ModuleRequired} where one of them refuses the module.
 */
export declare function requireExports(started: unknown): Promise<void>;
/** Why each package answers with its own code and no module, or nothing where every one has one. */
export declare function whyNot(): Readonly<Record<string, string>> | undefined;
