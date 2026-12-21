import { type Random } from '../../bytes/src/index.ts';
import type { Clock } from '../../clock/src/index.ts';
import type { Secret } from '../../secret/src/index.ts';
import { type PrivateKey, PublicKey, SharedKey } from '../../crypto/src/index.ts';
import { Hash } from './hash.ts';
import { Token } from './token.ts';
/**
 * The version of this package. A module is used only where it carries the tokens at this version,
 * since one of another version may answer otherwise.
 */
export declare const VERSION = "0.0.0";
/** An answer of the module: at once, as the module gives it, or awaited all the same. */
type Answer = string | Promise<string>;
/**
 * What this package asks of the module. Each request and each answer is JSON, and every key, token
 * and code is handed beside the request in `secrets`. A signature is made and checked by the
 * module's own code, which answers at once, and is awaited all the same.
 */
export interface Module {
    readonly versions: () => string;
    readonly tokenMint: (request: string, random: Uint8Array, secrets: string[]) => Answer;
    readonly tokenRead: (request: string, secrets: string[]) => Answer;
    readonly tokenRandom: (random: Uint8Array) => string;
    readonly codeMint: (request: string, random: Uint8Array, secrets: string[]) => Answer;
    readonly codeKept: (request: string, secrets: string[]) => Answer;
    readonly codeHolds: (request: string, secrets: string[]) => Answer;
    readonly totpCode: (request: string, secrets: string[]) => Answer;
    readonly totpCheck: (request: string, secrets: string[]) => Answer;
}
/**
 * Makes every token and code be minted and read through the wasm module from now on, where it
 * carries the tokens at this package's version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them. A module that is
 * missing, not started, built without `token` or of another version is refused, and the package's
 * own code is used, which answers the same: {@link whyNot} says which of those it was. The call made
 * last decides, whichever settles first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}: a module that is refused rejects with a
 * `ModuleRequired`, and the package's own code never answers from then on.
 */
export declare function useWasm(given: unknown, options?: {
    readonly required?: boolean;
}): Promise<boolean>;
/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a `ModuleRequired`, and so does every later call that finds none in use, so
 * that the package's own code never answers in the module's place. The requirement stays for as
 * long as the package is loaded, whatever is given after.
 */
export declare function requireWasm(given: unknown): Promise<void>;
/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export declare function whyNot(): string | undefined;
/**
 * The module tokens and codes are handed to, or nothing where the package's own code answers.
 * @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use.
 */
export declare function handed(): Module | undefined;
/** Mints a token through the module, as `Signing.mint` says. @internal */
export declare function minted(asked: Module, id: string, key: SharedKey | PrivateKey, clock: Clock, mint: {
    readonly purpose: string;
    readonly lasts: number;
    readonly subject?: string | undefined;
}, random?: Random): Promise<{
    token: Token;
    hash: Hash;
    issued: Date;
    expires: Date;
}>;
/** What a token read through the module says. @internal */
export interface Read {
    readonly key_id: string;
    readonly purpose: string;
    readonly issued: number;
    readonly expires: number;
    readonly subject: string | null;
    readonly hash: string;
    readonly until: number;
}
/** Reads a token through the module, as `Keys.read` says. @internal */
export declare function read(asked: Module, keys: readonly (readonly [string, SharedKey | PublicKey])[], clock: Clock, presented: string, purpose: string, leeway: number): Promise<Read>;
/** A token of random bytes alone, through the module, as `Token.random` says. @internal */
export declare function randomToken(asked: Module, random?: Random): Token;
/** A code minted through the module, as `Codes.mint` says: the code and its kept form. @internal */
export declare function codeMinted(asked: Module, key: SharedKey, digits: number, purpose: string, subject: string, random?: Random): Promise<{
    readonly code: string;
    readonly kept: string;
}>;
/** What is kept of a code, through the module, as `Codes.kept` says. @internal */
export declare function codeKept(asked: Module, key: SharedKey, digits: number, purpose: string, subject: string, code: string): Promise<string>;
/** Whether a code holds, through the module, as `Codes.holds` says. @internal */
export declare function codeHolds(asked: Module, key: SharedKey, digits: number, kept: string, purpose: string, subject: string, presented: string): Promise<boolean>;
/** The TOTP code of `step`, through the module, as `Totp.code` says. @internal */
export declare function totpCoded(asked: Module, secret: Secret, digits: number, step: number): Promise<string>;
/** The step a presented TOTP code holds at, through the module, as `Totp.check` says. @internal */
export declare function totpChecked(asked: Module, secret: Secret, digits: number, clock: Clock, presented: string, after: number | undefined): Promise<number | undefined>;
export {};
