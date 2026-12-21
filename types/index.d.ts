import * as bytes from "@nightworksio/lunarlight-bytes";
import * as clock from "@nightworksio/lunarlight-clock";
import * as crypto from "@nightworksio/lunarlight-crypto";
import { ModuleRequired } from "@nightworksio/lunarlight-handoff";
import * as secret from "@nightworksio/lunarlight-secret";
import * as session from "@nightworksio/lunarlight-session";
import * as token from "@nightworksio/lunarlight-token";
import * as webauthn from "@nightworksio/lunarlight-webauthn";
import * as webhook from "@nightworksio/lunarlight-webhook";
export { ModuleRequired, session, token, webauthn, webhook };
export { bytes, clock, crypto, secret };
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
